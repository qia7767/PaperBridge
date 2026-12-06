"""Validated HTTP range downloads with independent, resumable segment files."""
import concurrent.futures as futures,contextlib,json,os,re,threading,time,urllib.request,uuid
from pathlib import Path
from task_control import InstallCancelled

def fetch_parallel(url,path,expected,progress,timeout,retries,control):
 from downloads import response_stream,sha256
 headers={'User-Agent':'PaperBridge/0.1','Accept-Encoding':'identity','Range':'bytes=0-0'}
 try:
  with contextlib.closing(response_stream(urllib.request.Request(url,headers=headers),timeout,control)) as stream:
   status,info=next(stream)
   match=re.fullmatch(r'bytes 0-0/(\d+)',info.get('content-range',''))
   etag=info.get('etag','')
   if status!=206 or not match or not etag or etag.startswith('W/'):return None
   total=int(match[1])
   if total<2*1024*1024:return None
 except InstallCancelled:raise
 except Exception:return None # Range support is optional; keep the single-stream path.
 part=path.with_name(path.name+'.part');meta=part.with_name(part.name+'.json');folder=path.with_name(path.name+'.segments')
 try:old=json.loads(meta.read_text(encoding='utf8'))
 except (OSError,ValueError):old={}
 prefix=part.stat().st_size if part.exists() and old.get('url')==url and old.get('etag')==etag else 0
 if prefix>total:prefix=0
 manifest={'url':url,'etag':etag,'total':total,'prefix':prefix}
 if folder.exists():
  try:saved=json.loads((folder/'manifest.json').read_text(encoding='utf8'))
  except (OSError,ValueError):saved={}
  if saved!=manifest:folder.rename(folder.with_name(folder.name+'.stale-'+uuid.uuid4().hex))
 folder.mkdir(parents=True,exist_ok=True);(folder/'manifest.json').write_text(json.dumps(manifest),encoding='utf8')
 size=2*1024*1024;pieces=[(start,min(start+size,total)-1) for start in range(prefix,total,size)]
 stop=threading.Event();sizes={};lock=threading.Lock()
 class QuietControl:
  def checkpoint(self):
   if not control.worker_checkpoint(stop):raise InstallCancelled('安装已取消，已保留下载进度')
  def worker_checkpoint(self,event):return control.worker_checkpoint(event)
 quiet=QuietControl()
 def name(a,b):return folder/f'{a}-{b}.part'
 def worker(a,b):
  target=name(a,b);length=b-a+1
  for attempt in range(retries+1):
   quiet.checkpoint();offset=target.stat().st_size if target.exists() else 0
   if offset>length:target.unlink();offset=0
   with lock:sizes[a]=offset
   if offset==length:return
   request=urllib.request.Request(url,headers={**headers,'Range':f'bytes={a+offset}-{b}','If-Range':etag})
   try:
    with contextlib.closing(response_stream(request,timeout,quiet)) as stream:
     status,info=next(stream)
     if status!=206 or info.get('content-range')!=f'bytes {a+offset}-{b}/{total}' or info.get('etag')!=etag:raise RuntimeError('下载源不支持稳定分段')
     with target.open('ab' if offset else 'wb') as out:
      for chunk in stream:
       quiet.checkpoint()
       if offset+len(chunk)>length:raise RuntimeError('分段数据范围无效')
       out.write(chunk);out.flush();offset+=len(chunk)
       with lock:sizes[a]=offset
    if offset!=length:raise RuntimeError('分段下载中断')
    return
   except InstallCancelled:raise
   except Exception:
    if attempt==retries:raise
    quiet.checkpoint()
 pool=futures.ThreadPoolExecutor(max_workers=control.threads);jobs=[];completed=False
 try:
  for a,b in pieces:sizes[a]=min(name(a,b).stat().st_size,b-a+1) if name(a,b).exists() else 0
  jobs=[pool.submit(worker,a,b) for a,b in pieces];last=0
  while True:
   control.checkpoint()
   with lock:count=prefix+sum(sizes.values())
   if progress and time.monotonic()-last>.4:
    progress({'phase':'download','downloaded':count,'total':total,'file':path.name,'threads':min(control.threads,len(pieces)),'transport':'range','message':f'正在下载 {count/1048576:.1f} MB / {total/1048576:.1f} MB · {control.threads} 线程'});last=time.monotonic()
   for job in jobs:
    if job.done() and job.exception():raise job.exception()
   if all(job.done() for job in jobs):break
   time.sleep(.1)
  if progress:progress({'phase':'verify','message':'正在合并并校验下载文件','downloaded':total,'total':total})
  assembled=path.with_name(path.name+'.assembled')
  with assembled.open('wb') as out:
   sources=([(part,prefix)] if prefix else [])+[(name(a,b),b-a+1) for a,b in pieces]
   for source,length in sources:
    with source.open('rb') as inp:
     while length:
      control.checkpoint();chunk=inp.read(min(1024*1024,length))
      if not chunk:raise RuntimeError('分段缓存不完整')
      out.write(chunk);length-=len(chunk)
   out.flush();os.fsync(out.fileno())
  if expected and sha256(assembled)!=expected:
   assembled.unlink(missing_ok=True);folder.rename(folder.with_name(folder.name+'.invalid-'+uuid.uuid4().hex));raise RuntimeError('下载文件 SHA256 校验失败')
  with control.applying('正在保存已校验的下载文件'):os.replace(assembled,path)
  for a,b in pieces:name(a,b).unlink(missing_ok=True)
  (folder/'manifest.json').unlink(missing_ok=True)
  try:folder.rmdir()
  except OSError:pass
  part.unlink(missing_ok=True);meta.unlink(missing_ok=True)
  completed=True
  if progress:progress({'phase':'download','downloaded':total,'total':total,'file':path.name})
  return path
 except InstallCancelled:raise
 except Exception as error:
  if progress:progress({'phase':'retry','message':'分段连接不可用，改用单线程续传…'})
  return None
 finally:
  stop.set();pool.shutdown(wait=True,cancel_futures=True)

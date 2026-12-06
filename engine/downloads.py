"""Streaming, resumable downloads used only by PaperBridge's model runtime."""
import contextlib,hashlib,json,os,time,urllib.request,urllib.error,urllib.parse,http.client,queue,threading
from pathlib import Path
from task_control import current

def sha256(path):
 digest=hashlib.sha256()
 with Path(path).open('rb') as f:
  while block:=f.read(1024*1024):current().checkpoint();digest.update(block)
 return digest.hexdigest()

def response_stream(request,timeout,control):
 """Keep blocking DNS/TLS/socket reads away from the control loop."""
 output=queue.Queue(maxsize=2);stop=threading.Event()
 def send(item):
  while control.worker_checkpoint(stop):
   try:output.put(item,timeout=.1);return
   except queue.Full:pass
 def read():
  try:
   if not control.worker_checkpoint(stop):return
   with urllib.request.urlopen(request,timeout=timeout) as response:
    send((getattr(response,'status',200),{k.lower():v for k,v in response.headers.items()}))
    while control.worker_checkpoint(stop):
     chunk=response.read1(32*1024)
     if not chunk:break
     send(chunk)
   send(None)
  except Exception as e:
   if not stop.is_set():
    try:send(e)
    except Exception:pass
 threading.Thread(target=read,daemon=True).start()
 try:
  while True:
   control.checkpoint()
   try:item=output.get(timeout=.1)
   except queue.Empty:continue
   if isinstance(item,Exception):raise item
   if item is None:return
   yield item
 finally:stop.set()

def fetch(url,path,expected=None,progress=None,timeout=45,retries=2):
 control=current();control.checkpoint()
 path=Path(path);path.parent.mkdir(parents=True,exist_ok=True)
 parsed=urllib.parse.urlsplit(url)
 if parsed.scheme!='https' and not(parsed.scheme=='http' and parsed.hostname in ('localhost','127.0.0.1','::1')):raise RuntimeError('模型下载需要 HTTPS 地址')
 if path.is_file() and expected and sha256(path)==expected:return path
 if control.threads>1:
  from parallel_download import fetch_parallel
  result=fetch_parallel(url,path,expected,progress,timeout,retries,control)
  if result:return result
 part=path.with_name(path.name+'.part');meta=part.with_name(part.name+'.json')
 for attempt in range(retries+1):
  try:
   control.checkpoint()
   old=json.loads(meta.read_text(encoding='utf8')) if meta.exists() else {}
   offset=part.stat().st_size if part.exists() and old.get('url')==url else 0
   headers={'User-Agent':'PaperBridge/0.1','Accept-Encoding':'identity'}
   if offset:
    headers['Range']=f'bytes={offset}-'
    if old.get('etag'):headers['If-Range']=old['etag']
   stream=response_stream(urllib.request.Request(url,headers=headers),timeout,control)
   try:status,response_headers=next(stream)
   except urllib.error.HTTPError as e:
    if e.code==416 and offset and expected and sha256(part)==expected:
     os.replace(part,path);meta.unlink(missing_ok=True);return path
    if e.code==416:part.unlink(missing_ok=True);meta.unlink(missing_ok=True)
    raise
   with contextlib.closing(stream):
    content_range=response_headers.get('content-range','')
    if status==206:
     if not content_range.startswith(f'bytes {offset}-'):raise RuntimeError('下载续传范围无效')
    else:offset=0
    length=response_headers.get('content-length');total=offset+int(length) if length else None
    meta.write_text(json.dumps({'url':url,'etag':response_headers.get('etag')}),encoding='utf8')
    count=offset;last=0
    if progress:progress({'phase':'download','file':path.name,'downloaded':count,'total':total,'threads':1,'transport':'stream','message':f'正在下载 {count/1048576:.1f} MB'+(f' / {total/1048576:.1f} MB' if total else '')})
    with part.open('ab' if offset else 'wb') as out:
     for chunk in stream:
      out.write(chunk);out.flush();count+=len(chunk)
      if progress and time.monotonic()-last>.4:progress({'phase':'download','file':path.name,'downloaded':count,'total':total});last=time.monotonic()
     out.flush();os.fsync(out.fileno())
    if total is not None and count!=total:raise RuntimeError('下载中断，已保留进度，可重试续传')
    if count==0:raise RuntimeError('下载文件为空')
   if expected and sha256(part)!=expected:
    part.unlink(missing_ok=True);meta.unlink(missing_ok=True);raise RuntimeError('下载文件 SHA256 校验失败')
   with control.applying('正在保存已校验的下载文件'):os.replace(part,path);meta.unlink(missing_ok=True)
   if progress:progress({'file':path.name,'downloaded':count,'total':count})
   return path
  except (OSError,urllib.error.URLError,RuntimeError,http.client.HTTPException) as e:
   if attempt==retries:
    if isinstance(e,urllib.error.HTTPError):raise RuntimeError(f'模型下载返回 HTTP {e.code}，请检查网络或下载源') from None
    if isinstance(e,RuntimeError):raise
    raise RuntimeError('模型下载连接失败或中断，已保留进度，可重试') from None
   if progress:progress({'phase':'retry','message':'网络连接中断，正在重试／续传…'})
   deadline=time.monotonic()+min(2,attempt+1)
   while time.monotonic()<deadline:control.checkpoint();time.sleep(.1)

def extract_checked(archive,destination,max_size=8*1024**3):
 import zipfile,shutil
 destination=Path(destination).resolve();destination.mkdir(parents=True,exist_ok=True)
 with zipfile.ZipFile(archive) as z:
  if sum(i.file_size for i in z.infolist())>max_size:raise RuntimeError('模型压缩包展开后过大')
  for i in z.infolist():
   current().checkpoint()
   target=(destination/i.filename).resolve()
   if '\\' in i.filename or destination not in target.parents or ((i.external_attr>>16)&0o170000)==0o120000:raise RuntimeError('模型压缩包含无效路径')
   if i.is_dir():target.mkdir(parents=True,exist_ok=True);continue
   target.parent.mkdir(parents=True,exist_ok=True)
   with z.open(i) as source,target.open('wb') as out:
    while chunk:=source.read(1024*1024):current().checkpoint();out.write(chunk)
 return destination

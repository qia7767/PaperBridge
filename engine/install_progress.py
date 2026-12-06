"""Turn pip's machine-readable output into safe installer progress events."""
import os,queue,re,subprocess,threading,time,urllib.parse
from task_control import current

class PipProgress:
 def __init__(self):self.file='CPU 依赖';self.last=None
 def parse(self,line):
  text=line.strip();event=None
  raw=re.fullmatch(r'Progress (\d+) of (\d+)',text)
  if raw:
   count,total=map(int,raw.groups());detail=f'{count/1048576:.1f} MB'+(f' / {total/1048576:.1f} MB（{min(100,count/total*100):.0f}%）' if total else '')
   event={'phase':'download','file':self.file,'downloaded':count,'total':total or None,'message':f'正在下载 {self.file} · {detail}'}
  elif text.startswith(('Downloading ','Using cached ','Resuming download ')):
   value=re.sub(r'^(Downloading|Using cached|Resuming download)\s+','',text).split(' ')[0]
   self.file=urllib.parse.unquote(urllib.parse.urlsplit(value).path.rsplit('/',1)[-1])[:160]
   metadata=self.file.endswith('.metadata')
   phase='resolve' if metadata else 'cache' if text.startswith('Using cached') else 'download'
   prefix='正在读取依赖信息' if metadata else '使用下载缓存' if phase=='cache' else '正在下载'
   event={'phase':phase,'file':self.file,'message':f'{prefix}：{self.file}'}
  elif text.startswith('Collecting '):
   match=re.match(r'Collecting ([A-Za-z0-9_.-]+)',text)
   if match:event={'phase':'resolve','message':'正在解析依赖：'+match[1]}
  elif 'looking at multiple versions' in text or 'taking longer than usual' in text:event={'phase':'resolve','message':'正在匹配与 Python 3.12 兼容的依赖版本'}
  elif text.startswith('Installing collected packages:'):event={'phase':'install','message':'正在安装 CPU 依赖到程序目录'}
  elif text.startswith('Successfully installed'):event={'phase':'verify','message':'CPU 依赖已安装，准备校验引擎'}
  elif text.startswith('WARNING:') and any(word in text.lower() for word in ('retry','resum','timed out','connection')):event={'phase':'retry','message':'下载连接中断，正在自动重试／续传'}
  if event:
   # pip downloads each wheel over one connection, regardless of our range limit.
   if event['phase']=='download':event.update(threads=1,transport='pip')
   self.last=event
  return event

def run_pip(command,env,log,progress,timeout=1800):
 env=dict(env);env['PYTHONUNBUFFERED']='1'
 control=current();active_elapsed=0
 with log.open('w',encoding='utf8') as file:
  while True:
   control.checkpoint();process=subprocess.Popen(command,stdin=subprocess.DEVNULL,stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True,encoding='utf8',errors='replace',env=env,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
   output=queue.Queue()
   def read(proc=process,out=output):
    try:
     for line in proc.stdout:out.put(line)
    finally:out.put(None)
   def stop():
    if process.poll() is None:
     process.terminate()
     try:process.wait(timeout=3)
     except subprocess.TimeoutExpired:process.kill();process.wait()
   reader=threading.Thread(target=read,daemon=True);reader.start();parser=PipProgress();started=time.monotonic();last=started;restart=False
   try:
    while True:
     if control.action()=='pause':
      stop();active_elapsed+=time.monotonic()-started;control.checkpoint();restart=True;break
     control.checkpoint()
     if active_elapsed+time.monotonic()-started>timeout:raise RuntimeError('EasyOCR 安装超时，已保留下载缓存，可重试')
     try:line=output.get(timeout=.1)
     except queue.Empty:
      if parser.last and time.monotonic()-last>=5:
       event=dict(parser.last);event['message']+=f' · 已用时 {int(active_elapsed+time.monotonic()-started)} 秒';progress(event);last=time.monotonic()
      continue
     if line is None:break
     file.write(line);file.flush();event=parser.parse(line)
     if event:progress(event);last=time.monotonic()
    if not restart:return process.wait()
   finally:stop();reader.join(timeout=1);process.stdout.close()

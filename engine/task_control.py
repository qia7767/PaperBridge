"""Cooperative, portable controls for background installation tasks."""
import contextlib,json,threading,time
from pathlib import Path

class InstallCancelled(Exception):
 pass

class TaskControl:
 def __init__(self,path=None,progress=None,threads=4):
  self.path=Path(path) if path else None;self.progress=progress or (lambda value:None);self.paused=False;self.atomic_depth=0
  self.threads=max(1,min(8,int(threads or 4)))
  self._lock=threading.Lock();self._last=0;self._action='run'
 def action(self):
  if not self.path:return 'run'
  with self._lock:
   if time.monotonic()-self._last<.04:return self._action
   try:self._action=json.loads(self.path.read_text(encoding='utf-8-sig')).get('action','run')
   except FileNotFoundError:self._action='cancel'
   except (OSError,ValueError):pass
   self._last=time.monotonic();return self._action
 def worker_checkpoint(self,stop):
  while not stop.is_set():
   action=self.action()
   if action=='cancel':raise InstallCancelled('安装已取消，已保留下载进度')
   if action!='pause':return True
   stop.wait(.1)
  return False
 def checkpoint(self,on_pause=None):
  if self.atomic_depth:return
  while True:
   action=self.action()
   if action=='cancel':raise InstallCancelled('安装已取消，已保留下载进度')
   if action!='pause':
    if self.paused:self.progress({'control_state':'running','pausable':True,'cancellable':True,'message':'继续安装…'});self.paused=False
    return
   if not self.paused:
    if on_pause:on_pause()
    self.paused=True;self.progress({'control_state':'paused','pausable':True,'cancellable':True,'message':'已暂停，下载进度已保留'})
   time.sleep(.1)
 @contextlib.contextmanager
 def applying(self,message='正在启用已安装的文件'):
  self.checkpoint();self.atomic_depth+=1
  self.progress({'phase':'apply','pausable':False,'cancellable':False,'message':message})
  try:yield
  finally:
   self.atomic_depth-=1
   self.progress({'pausable':True,'cancellable':True})

_current=TaskControl()
def current():return _current
def run_process(command,**kwargs):
 import subprocess
 timeout=kwargs.pop('timeout',None)
 if kwargs.pop('capture_output',False):kwargs['stdout']=subprocess.PIPE;kwargs['stderr']=subprocess.PIPE
 control=current()
 while True:
  control.checkpoint();process=subprocess.Popen(command,**kwargs);started=time.monotonic();restart=False
  def stop():
   if process.poll() is None:
    process.terminate()
    try:process.wait(timeout=3)
    except subprocess.TimeoutExpired:process.kill();process.wait()
  try:
   while True:
    if control.action()=='pause':stop();control.checkpoint();restart=True;break
    control.checkpoint()
    if timeout and time.monotonic()-started>timeout:raise subprocess.TimeoutExpired(command,timeout)
    try:
     stdout,stderr=process.communicate(timeout=.1);return subprocess.CompletedProcess(command,process.returncode,stdout,stderr)
    except subprocess.TimeoutExpired:pass
  finally:
   stop();process.communicate()
  if not restart:break
@contextlib.contextmanager
def scope(path=None,progress=None,threads=4):
 global _current
 previous=_current;_current=TaskControl(path,progress,threads)
 try:
  _current.checkpoint();yield _current
 finally:_current=previous

import hashlib,http.server,json,os,queue,subprocess,sys,tempfile,threading,time,unittest
from pathlib import Path

ENGINE=Path(__file__).resolve().parents[1]
DATA=bytes(range(251))*36000
class Handler(http.server.BaseHTTPRequestHandler):
 protocol_version='HTTP/1.1'
 active=0;peak=0;lock=threading.Lock()
 def log_message(self,*args):pass
 def do_GET(self):
  if self.path=='/stall':time.sleep(8)
  start,end=0,len(DATA)-1;partial=False
  if self.headers.get('Range') and self.path!='/no-range':
   start_text,end_text=self.headers['Range'].split('=')[1].split('-');start=int(start_text);end=min(int(end_text) if end_text else end,len(DATA)-1);partial=True
  self.send_response(206 if partial else 200);self.send_header('Content-Length',str(end-start+1));self.send_header('ETag','"fixture-v1"')
  if partial:self.send_header('Content-Range',f'bytes {start}-{end}/{len(DATA)}')
  self.end_headers()
  with self.lock:Handler.active+=1;Handler.peak=max(Handler.peak,Handler.active)
  try:
   for pos in range(start,end+1,8192):self.wfile.write(DATA[pos:min(pos+8192,end+1)]);self.wfile.flush();time.sleep(.004)
  except (OSError,ConnectionError):pass
  finally:
   with self.lock:Handler.active-=1

class DownloadControls(unittest.TestCase):
 @classmethod
 def setUpClass(cls):
  cls.server=http.server.ThreadingHTTPServer(('127.0.0.1',0),Handler);cls.server.daemon_threads=True
  threading.Thread(target=cls.server.serve_forever,daemon=True).start()
 @classmethod
 def tearDownClass(cls):cls.server.shutdown();cls.server.server_close()
 def setUp(self):
  self.folder=tempfile.TemporaryDirectory(prefix='paperbridge-install-');self.root=Path(self.folder.name)
  self.control=self.root/'data/install-control/test.json';self.control.parent.mkdir(parents=True);self.set_action('run')
  runtime=os.environ.get('PAPERBRIDGE_TEST_RUNTIME')
  command=[runtime] if runtime else [sys.executable,str(ENGINE/'runtime.py')]
  self.proc=subprocess.Popen(command+['--root',str(self.root),'--kind','installer'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True,encoding='utf8',creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0));self.events=queue.Queue()
  def read():
   for line in self.proc.stdout:self.events.put(json.loads(line))
  threading.Thread(target=read,daemon=True).start()
 def tearDown(self):
  self.proc.stdin.close()
  try:self.proc.wait(timeout=5)
  except subprocess.TimeoutExpired:self.proc.kill();self.proc.wait()
  self.proc.stdout.close();self.proc.stderr.close()
  self.folder.cleanup()
 def set_action(self,action):
  tmp=self.control.with_suffix('.tmp');tmp.write_text(json.dumps({'action':action}),encoding='utf8')
  for attempt in range(40):
   try:os.replace(tmp,self.control);return
   except PermissionError:
    if attempt==39:raise
    time.sleep(.005)
 def request(self,threads=1,path='/file'):
  self.dest=self.root/'data/downloads/test.bin'
  self.proc.stdin.write(json.dumps({'action':'download_file','url':f'http://127.0.0.1:{self.server.server_port}{path}','path':str(self.dest),'sha256':hashlib.sha256(DATA).hexdigest(),'control_path':str(self.control),'download_threads':threads})+'\n');self.proc.stdin.flush()
 def wait(self,predicate,timeout=15):
  end=time.monotonic()+timeout
  while time.monotonic()<end:
   try:value=self.events.get(timeout=max(.01,end-time.monotonic()))
   except queue.Empty:break
   if predicate(value):return value
  self.fail('Timed out waiting for installer event')
 def pause(self):
  began=time.monotonic();self.set_action('pause');self.wait(lambda e:e.get('data',{}).get('control_state')=='paused',2);self.assertLess(time.monotonic()-began,1.5)
 def test_pause_and_cancel_during_stalled_headers(self):
  self.request(path='/stall');time.sleep(.15);self.pause();began=time.monotonic();self.set_action('cancel');result=self.wait(lambda e:'ok' in e,2);self.assertFalse(result['ok']);self.assertTrue(result['cancelled']);self.assertLess(time.monotonic()-began,1.5)
 def test_pause_resume_and_cancel_keeps_single_stream_prefix(self):
  self.request();self.wait(lambda e:e.get('data',{}).get('downloaded',0)>100000);self.pause();part=self.dest.with_name('test.bin.part');time.sleep(.2);size=part.stat().st_size;time.sleep(.2);self.assertEqual(part.stat().st_size,size)
  self.set_action('run');self.wait(lambda e:e.get('data',{}).get('control_state')=='running');self.set_action('cancel');self.assertTrue(self.wait(lambda e:'ok' in e)['cancelled']);self.assertGreater(part.stat().st_size,0)
  self.set_action('run');self.request();self.assertTrue(self.wait(lambda e:'ok' in e,20)['ok']);self.assertEqual(self.dest.read_bytes(),DATA)
 def test_parallel_segments_resume_and_server_fallback(self):
  Handler.peak=0;self.request(4);self.wait(lambda e:e.get('data',{}).get('threads')==4);self.pause();self.set_action('cancel');self.assertTrue(self.wait(lambda e:'ok' in e)['cancelled']);self.assertTrue(self.dest.with_name('test.bin.segments').is_dir())
  self.set_action('run');self.request(4);self.assertTrue(self.wait(lambda e:'ok' in e,20)['ok']);self.assertEqual(self.dest.read_bytes(),DATA);self.assertGreater(Handler.peak,1)
  self.dest.unlink();self.request(4,'/no-range');event=self.wait(lambda e:e.get('data',{}).get('transport')=='stream');self.assertEqual(event['data']['threads'],1);self.assertTrue(self.wait(lambda e:'ok' in e,20)['ok']);self.assertEqual(self.dest.read_bytes(),DATA)
 def test_pip_pause_restarts_safely_and_cancel_reaps_child(self):
  sys.path.insert(0,str(ENGINE));import install_progress,task_control
  from unittest.mock import patch
  events=queue.Queue();outcome=[];children=[];original=subprocess.Popen
  def record(*a,**kw):
   child=original(*a,**kw);children.append(child);return child
  def work():
   try:
    with task_control.scope(self.control,events.put,threads=8):install_progress.run_pip([sys.executable,'-u','-c','import time;print("Progress 1 of 100",flush=True);time.sleep(30)'],os.environ,self.root/'pip.log',events.put)
   except Exception as error:outcome.append(error)
  with patch.object(install_progress.subprocess,'Popen',record):
   thread=threading.Thread(target=work);thread.start();event=events.get(timeout=5);self.assertEqual(event['threads'],1);self.assertEqual(event['transport'],'pip');self.set_action('pause')
   while events.get(timeout=5).get('control_state')!='paused':pass
   self.assertTrue(all(child.poll() is not None for child in children));self.set_action('run')
   deadline=time.monotonic()+5
   while len(children)<2 and time.monotonic()<deadline:time.sleep(.05)
   self.assertEqual(len(children),2);self.set_action('cancel');thread.join(timeout=5);self.assertFalse(thread.is_alive());self.assertIsInstance(outcome[0],task_control.InstallCancelled);self.assertTrue(all(child.poll() is not None for child in children))

if __name__=='__main__':unittest.main()

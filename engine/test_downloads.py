import hashlib,json,tempfile,threading,unittest,zipfile
from http.server import ThreadingHTTPServer,BaseHTTPRequestHandler
from pathlib import Path
from downloads import fetch,extract_checked

class DownloadTests(unittest.TestCase):
 def setUp(self):self.temp=tempfile.TemporaryDirectory();self.root=Path(self.temp.name)
 def tearDown(self):self.temp.cleanup()
 def server(self,data,interrupt=False,ignore_range=False):
  state={'requests':[]}
  class Handler(BaseHTTPRequestHandler):
   def do_GET(self):
    header=self.headers.get('Range');state['requests'].append(header)
    offset,end=0,len(data)-1
    if header and not ignore_range:
     first,last=header.removeprefix('bytes=').split('-',1);offset=int(first);end=min(int(last) if last else end,end)
    partial=bool(header and not ignore_range)
    self.send_response(206 if partial else 200);self.send_header('Content-Length',str(end-offset+1))
    self.send_header('ETag','"fixture-v1"')
    if partial:self.send_header('Content-Range',f'bytes {offset}-{end}/{len(data)}')
    self.end_headers()
    actual=header!='bytes=0-0'
    interrupted=interrupt and actual and not state.get('interrupted')
    if interrupted:state['interrupted']=True
    self.wfile.write(data[offset:(offset+end+1)//2] if interrupted else data[offset:end+1]);self.close_connection=True
   def log_message(self,*args):pass
  server=ThreadingHTTPServer(('127.0.0.1',0),Handler);thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start();self.addCleanup(server.server_close);self.addCleanup(server.shutdown);return f'http://127.0.0.1:{server.server_port}/model',state
 def test_interrupted_download_resumes_without_data_loss(self):
  data=b'PaperBridge'*65536;url,state=self.server(data,True);path=self.root/'model.bin';fetch(url,path,hashlib.sha256(data).hexdigest(),retries=2);self.assertEqual(path.read_bytes(),data);self.assertTrue(any(h and h!='bytes=0-0' for h in state['requests'][1:]));self.assertFalse(path.with_name('model.bin.part').exists())
 def test_server_ignoring_range_restarts_cleanly(self):
  data=b'correct-content'*1000;url,state=self.server(data,ignore_range=True);path=self.root/'model.bin';part=path.with_name(path.name+'.part');part.write_bytes(b'bad-prefix');part.with_name(part.name+'.json').write_text(json.dumps({'url':url}));fetch(url,path,hashlib.sha256(data).hexdigest());self.assertEqual(path.read_bytes(),data)
 def test_bad_hash_keeps_previous_install(self):
  url,state=self.server(b'corrupt');path=self.root/'model.bin';path.write_bytes(b'previous-good-model')
  with self.assertRaisesRegex(RuntimeError,'SHA256'):fetch(url,path,'0'*64,retries=0)
  self.assertEqual(path.read_bytes(),b'previous-good-model')
 def test_parallel_ranges_reassemble_and_verify(self):
  data=b'parallel-range-content'*250000;url,state=self.server(data);path=self.root/'parallel.bin'
  fetch(url,path,hashlib.sha256(data).hexdigest())
  self.assertEqual(path.read_bytes(),data)
  self.assertGreaterEqual(len([h for h in state['requests'] if h and h!='bytes=0-0']),3)
  self.assertFalse(path.with_name(path.name+'.part').exists())
 def test_zip_traversal_is_rejected(self):
  path=self.root/'bad.zip'
  with zipfile.ZipFile(path,'w')as z:z.writestr('../escape.txt','bad')
  with self.assertRaises(RuntimeError):extract_checked(path,self.root/'stage')
  self.assertFalse((self.root/'escape.txt').exists())

if __name__=='__main__':unittest.main()

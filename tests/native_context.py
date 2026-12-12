import os,json,subprocess,tempfile,threading,argparse
from pathlib import Path
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
parser=argparse.ArgumentParser();parser.add_argument('--binary',required=True,type=Path);args=parser.parse_args()
base=Path(tempfile.mkdtemp(prefix='paperbridge-context-'))
data=base/'isolated';data.mkdir();exe=args.binary.resolve()
env={**os.environ,'PAPERBRIDGE_DATA_ROOT':str(data),'TEMP':str(base),'TMP':str(base)}
counter=0
def run(value,ok=True):
 global counter
 counter+=1;req=base/f'request-{counter}.json';out=base/f'output-{counter}.json';req.write_text(json.dumps(value,ensure_ascii=False),encoding='utf8')
 subprocess.run([str(exe),'--core-request',str(req),str(out)],env=env,check=True,timeout=60)
 result=json.loads(out.read_text(encoding='utf8'))
 if ok:assert result['ok'],result;return result['result']
 assert not result['ok'],result;return result
def g(action,value=None):return run({'action':'glossary_action','operation':action,'value':value})
cache=run({'action':'config_cache_fixture'});assert cache['physical_reads']==0,cache;assert cache['external_change_detected'],cache;print('Settings cache:',json.dumps(cache))
run({'action':'prepare_terms_folder'});info=g('directory_info');default=Path(info['path']);assert default.is_relative_to(data);assert info['is_default'];assert not info['path'].startswith('\\\\?\\')
initial=g('state');assert initial['terms']==[];assert initial['groups']==[];assert list(default.iterdir())==[]
owned=default/'保留词库.csv';owned.write_text('source,target,source_language,target_language\nfission,裂变,en,zh\nneutron,中子,en,zh',encoding='utf8')
original=next(t for t in g('state')['terms'] if t['source']=='fission');g('save_term',{**original,'target':'手动保留的译法'})
custom=base/'自选 词库';custom.mkdir();file=custom/'测试库.csv';file.write_text('source,target,source_language,target_language\nalpha,阿尔法,en,zh\nbeta,贝塔,en,zh',encoding='utf8')
selected=run({'action':'set_terms_directory','path':str(custom)});assert not selected['is_default'];assert Path(selected['path'])==custom;assert owned.is_file();state=g('state');assert any(t['target']=='手动保留的译法' for t in state['terms']);assert len([t for t in state['terms'] if t['group']=='测试库'])==2
assert Path(g('directory_info')['path'])==custom
file.write_text('alpha,阿尔法新版,en,zh',encoding='utf8');assert any(t['target']=='阿尔法新版' for t in g('state')['terms'])
invalid=base/'not-a-folder';invalid.write_text('x',encoding='utf8');run({'action':'set_terms_directory','path':str(invalid)},ok=False);assert Path(g('directory_info')['path'])==custom
assert run({'action':'set_terms_directory'})['is_default'];assert len(g('state')['terms'])>=2;assert file.is_file()

# Pagination and language intersections happen before IPC results are produced.
rows=[{'original':f'neutron {i}','translated':f'中子 {i}','source_language':'de' if i%3==0 else 'en','target_language':'ja' if i%5==0 else 'zh'} for i in range(712)]
(data/'data'/'translation_history.json').write_text(json.dumps(rows),encoding='utf8')
page=run({'action':'history_page','kind':'translation','page':3,'page_size':5,'source':'en','target':'zh','query':'neutron 1'})
expected=[r for r in rows[::-1] if r['source_language']=='en' and r['target_language']=='zh' and 'neutron 1' in r['original']]
assert page['items']==expected[10:15];assert page['total']==len(expected);assert len(page['items'])==5
assert run({'action':'history_page','kind':'translation','page':9999,'page_size':10})['page']==72

calls=[]
restored=run({'action':'popup_options_fixture'})
for kind,library in [('translation','text'),('ocr_only','ocr_only'),('dynamic','dynamic')]:
 assert restored[kind]['library']==library
 assert restored[kind]['pinned'] is False and restored[kind]['scale']==1.3 and restored[kind]['collapsed'] is True
assert restored['dynamic']['dynamic_auto'] is True and restored['dynamic']['region_visible'] is True
assert restored['translation']['dynamic_auto'] is False and restored['ocr_only']['region_visible'] is False
class Handler(BaseHTTPRequestHandler):
 def do_POST(self):
  doc=json.loads(self.rfile.read(int(self.headers['Content-Length'])));calls.append(doc);image=any(isinstance(m.get('content'),list) for m in doc.get('messages',[]));content=json.dumps({'source':f'Image {len(calls)}','translated':f'fresh-{len(calls)}'}) if image else f'fresh-{len(calls)}';body=json.dumps({'choices':[{'message':{'content':content},'finish_reason':'stop'}]}).encode();self.send_response(200);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
 def log_message(self,*_):pass
server=ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start()
run({'action':'save_settings','values':{'translator_engine':'openai-compatible','api_providers':{'openai-compatible':{'url':f'http://127.0.0.1:{server.server_port}/v1','model':'synthetic','vision':False,'direct':False}},'result_context_enabled':True,'history':True}})
def turn(text,label='result-window-a',library='A',source='en',target='zh'):return {'text':text,'label':label,'library':library,'source':source,'target':target,'engine':'openai-compatible'}
steps=[turn('Alpha is a nucleus.'),turn('It is stable.'),{'remember':{'source':'Alpha is a nucleus.','translated':'Alpha 是原子核（用户修订）','source_language':'en','target_language':'zh','group':'A'}},turn('It then decays.'),turn('A different window.','result-window-b'),{'label':'result-window-a','close':True},turn('Reopened window.'),turn('Different bank.',library='B'),turn('换方向',library='B',source='zh',target='en'),{**turn('换方向',library='B',source='zh',target='en'),'force':True}]
result=run({'action':'translation_context_fixture','steps':steps});assert len(result['outputs'])==8
prompts=[json.dumps(c,ensure_ascii=False) for c in calls]
assert 'translation_context' not in prompts[0]
assert 'Alpha is a nucleus.' in prompts[1] and 'fresh-1' in prompts[1]
assert '用户修订' in prompts[2]
for i in [3,4,5,6,7]:assert 'translation_context' not in prompts[i],(i,prompts[i])
start=len(calls)
run({'action':'translation_context_fixture','steps':[turn('Old context one.','result-reset'),turn('Old context two.','result-reset'),{**turn('Fresh after refresh.','result-reset'),'force':True},turn('Continue after refresh.','result-reset')]})
reset_prompts=[json.dumps(c,ensure_ascii=False) for c in calls[start:]]
assert 'Old context one.' in reset_prompts[1]
assert 'translation_context' not in reset_prompts[2]
assert 'Fresh after refresh.' in reset_prompts[3] and 'Old context one.' not in reset_prompts[3] and 'Old context two.' not in reset_prompts[3]
start=len(calls);run({'action':'translation_context_fixture','steps':[turn(f'Stress {i}: '+'scientific context '*45,'result-stress','B') for i in range(30)]})
assert len(calls)-start==30 # No extra model calls to compress context.
assert max(len(json.dumps(c,ensure_ascii=False)) for c in calls[start:])<4500
assert run({'action':'history_page','kind':'translation','page':1,'page_size':5})['total']>712 # No implicit 500-entry deletion.
run({'action':'save_settings','values':{'api_providers':{'openai-compatible':{'url':f'http://127.0.0.1:{server.server_port}/v1','model':'synthetic','vision':True,'direct':True}}}})
start=len(calls)
run({'action':'translation_context_fixture','steps':[{**turn('','result-image'),'image':'c3ludGhldGlj'},{**turn('','result-image'),'image':'c3ludGhldGlj'}]})
assert f'Image {start+1}' in json.dumps(calls[-1]) and 'translation_context' in json.dumps(calls[-1])
run({'action':'save_settings','values':{'result_context_enabled':False}});start=len(calls);run({'action':'translation_context_fixture','steps':[turn('One.','result-off'),turn('Two.','result-off')]});assert all('translation_context' not in json.dumps(c) for c in calls[start:])
server.shutdown()
receipt={'passed':True,'checks':['default/custom directory path persistence','Chinese paths with spaces','invalid directory leaves preference intact','old files and manual edits preserved','default reset and rescan','history backend pagination and AND filtering','context isolation by window/library/direction','manual corrections in next context','close clears context','refresh clears window context and normal translation keeps new context','bounded rolling context with no compression model calls','direct image translation retains popup context','context off bypasses references','history retains more than 500 entries'],'network':'loopback only','models_loaded':False,'desktop_operated':False,'requests':len(calls)}
(base/'receipt.json').write_text(json.dumps(receipt,ensure_ascii=False,indent=2),encoding='utf8');print('PASS: '+str(base))

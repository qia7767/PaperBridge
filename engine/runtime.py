"""PaperBridge standalone inference/document runtime. No Qt or legacy app imports."""
import contextlib, json, os, re, sys, types, uuid, shutil
from pathlib import Path
ROOT=Path(sys.argv[sys.argv.index('--root')+1]).resolve()
KIND=sys.argv[sys.argv.index('--kind')+1] if '--kind' in sys.argv else 'default'
PROTOCOL=sys.stdout
sys.path.insert(0,str(Path(__file__).resolve().parent))
from downloads import fetch,extract_checked
import task_control
def progress(value):
 PROTOCOL.write(json.dumps({'event':'model-progress','data':value},ensure_ascii=False)+'\n');PROTOCOL.flush()
def download(url,path,expected=None):return fetch(url,path,expected,progress)
def move_ready(source,destination):
 import time
 for attempt in range(40):
  try:return Path(source).rename(destination)
  except PermissionError:
   if attempt==39:raise
   time.sleep(.05)

for name,part in [('XDG_DATA_HOME','data'),('XDG_CACHE_HOME','cache'),('XDG_CONFIG_HOME','config')]:os.environ[name]=str(ROOT/'argos'/part)
os.environ['ARGOS_CHUNK_TYPE']='MINISBD'
os.environ['ARGOS_PACKAGES_DIR']=str(ROOT/'argos/data/argos-translate/packages')
os.environ['HF_HOME']=str(ROOT/'models/cache');os.environ['TORCH_HOME']=str(ROOT/'models/torch')
# EasyOCR runs in its own Python environment (bundled or user-selected).
# Its interpreter supplies the matching packages; models still live under ROOT.
_argos=None;_rapid=None;_easy={}
def argos():
 global _argos
 if _argos:return _argos
 def unavailable(*a,**kw):raise RuntimeError('Unavailable sentence splitter')
 for name,attrs in [('stanza',{'Pipeline':unavailable}),('minisbd.models',{'cache_dir':'','list_models':lambda:[],'get_model_file':lambda *a,**kw:''}),('minisbd',{'SBDetect':unavailable})]:
  m=types.ModuleType(name);m.__dict__.update(attrs);sys.modules[name]=m
 sys.modules['minisbd'].models=sys.modules['minisbd.models'];sys.modules['spacy']=None;sys.modules['torch']=None
 import argostranslate.package as package
 import argostranslate.translate as translate
 class Splitter:
  def __init__(self,*a,**kw):pass
  def split_sentences(self,text):
   parts=re.split(r'(?<=[.!?。！？])\s+',text);out=[]
   for part in parts:
    while len(part)>250:
     cut=part.rfind(' ',0,250);cut=cut if cut>0 else 250;out.append(part[:cut]);part=part[cut:].strip()
    if part:out.append(part)
   return out
 for name in ('MiniSBDSentencizer','StanzaSentencizer','SpacySentencizerSmall'):setattr(translate,name,Splitter)
 sys.modules.pop('torch',None);_argos=(package,translate);return _argos

def available_argos(package):
 # Upstream recursively downloads when this file is absent. Catalog browsing
 # must remain offline; explicit refresh/install uses our bounded downloader.
 from argostranslate import settings
 if not Path(settings.local_package_index).is_file():return []
 return package.get_available_packages()

def ocr(path,engine='RapidOCR',language='en',allow_download=False,executable=None):
 global _rapid
 from PIL import Image
 import numpy as np
 if engine=='RapidOCR':
  if _rapid is None:
   from rapidocr_onnxruntime import RapidOCR
   _rapid=RapidOCR(text_score=.35,print_verbose=False)
  rows,_=_rapid(str(path));rows=rows or []
 elif engine=='EasyOCR':
  import easyocr
  if allow_download:
   import easyocr.easyocr as reader
   reader.download_and_unzip=download_easyocr_model
  code={'zh':'ch_sim','zht':'ch_tra','nb':'no'}.get(language,language);codes=[code]+([] if code=='en' else ['en'])
  key=tuple(codes)
  if key not in _easy:
   _easy[key]=easyocr.Reader(codes,gpu=False,model_storage_directory=str(ROOT/'models/easyocr/models'),user_network_directory=str(ROOT/'models/easyocr/user_network'),download_enabled=allow_download,verbose=False)
   from easyocr.config import detection_models,recognition_models
   active=_easy[key];files=[detection_models[active.detect_network]['filename']]
   model=next((m for gen in ('gen2','gen1') for m in recognition_models[gen].values() if m.get('characters')==active.character and (ROOT/'models/easyocr/models'/m['filename']).is_file()),None)
   if model:
    files.append(model['filename']);manifest=ROOT/'models/easyocr/languages.json'
    saved=json.loads(manifest.read_text(encoding='utf8')) if manifest.exists() else {}
    saved[language]={'files':files};incoming=manifest.with_suffix('.tmp');incoming.write_text(json.dumps(saved),encoding='utf8');os.replace(incoming,manifest)
  rows=_easy[key].readtext(np.array(Image.open(path).convert('RGB')),detail=1)
 elif engine=='Tesseract':
  import subprocess
  executable=Path(executable) if executable else ROOT/'engines/tesseract'/('tesseract.exe' if sys.platform=='win32' else 'tesseract')
  if not executable.is_file():raise RuntimeError('请先安装 Tesseract 运行时')
  code={'en':'eng','zh':'chi_sim','zht':'chi_tra','ja':'jpn','ko':'kor','de':'deu','fr':'fra','ru':'rus','es':'spa','it':'ita','pt':'por','ar':'ara'}.get(language,language)
  p=task_control.run_process([str(executable),str(path),'stdout','--tessdata-dir',str(ROOT/'models/tesseract'),'-l',code,'-c','tessedit_create_tsv=1'],capture_output=True,encoding='utf8',creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0),timeout=120)
  if p.returncode:raise RuntimeError('Tesseract 识别失败，请检查语言包')
  import csv,io
  grouped={}
  for r in csv.DictReader(io.StringIO(p.stdout),delimiter='\t'):
   if not r.get('text','').strip():continue
   x,y,w,h=[int(r[k]) for k in ('left','top','width','height')];key=(r['block_num'],r['par_num'],r['line_num']);grouped.setdefault(key,[]).append((x,y,w,h,r['text']))
  rows=[]
  for words in grouped.values():
   x=min(w[0] for w in words);y=min(w[1] for w in words);right=max(w[0]+w[2] for w in words);bottom=max(w[1]+w[3] for w in words);rows.append(([[x,y],[right,y],[right,bottom],[x,bottom]],' '.join(w[4] for w in words),1.0))
 else:raise RuntimeError('未知 OCR 引擎')
 items=[]
 for box,text,confidence in rows:
  if not text.strip():continue
  b=np.asarray(box).tolist();items.append({'box':b,'text':text.strip(),'confidence':float(confidence)})
 items.sort(key=lambda r:(round(min(p[1] for p in r['box'])/12),min(p[0] for p in r['box'])))
 return {'text':'\n'.join(r['text'] for r in items),'items':items}

def document_read(path):
 path=Path(path);ext=path.suffix.lower();blocks=[]
 if ext=='.pdf':
  import pymupdf
  doc=pymupdf.open(path)
  for page in doc:
   text=page.get_text('text').strip()
   if not text:
    tmp=ROOT/'data/temp'/('pdf-ocr-'+str(page.number)+'.png');page.get_pixmap(matrix=pymupdf.Matrix(2,2)).save(tmp);text=ocr(tmp)['text'];tmp.unlink(missing_ok=True)
   for part in re.split(r'\n\s*\n',text):
    if part.strip():blocks.append({'text':part.strip(),'page':page.number+1})
 elif ext=='.docx':
  from docx import Document
  doc=Document(path)
  for i,p in enumerate(doc.paragraphs):
   if p.text.strip():blocks.append({'text':p.text,'paragraph':i})
  for ti,t in enumerate(doc.tables):
   for ri,row in enumerate(t.rows):
    for ci,c in enumerate(row.cells):
     if c.text.strip():blocks.append({'text':c.text,'cell':[ti,ri,ci]})
 else:
  text=path.read_text(encoding='utf-8-sig')
  blocks=[{'text':s.strip()} for s in re.split(r'\n\s*\n',text) if s.strip()]
 return {'name':path.name,'path':str(path),'blocks':blocks}

def document_export(request):
 path=Path(request['path']);blocks=request['blocks'];paired=request.get('bilingual',True);ext=path.suffix.lower()
 def contents(b):return b['text']+'\n'+b.get('translated','') if paired else b.get('translated','')
 if ext=='.docx':
  from docx import Document
  source=Path(request.get('source_path',''))
  if source.suffix.lower()=='.docx' and source.is_file():
   doc=Document(source)
   original_paragraphs=list(doc.paragraphs)
   for b in blocks:
    if 'paragraph' in b:
     paragraph=original_paragraphs[b['paragraph']]
     if paired:
      from docx.oxml import OxmlElement
      from docx.text.paragraph import Paragraph
      node=OxmlElement('w:p');paragraph._p.addnext(node);Paragraph(node,paragraph._parent).add_run(b.get('translated',''))
     else:paragraph.text=b.get('translated','')
    elif 'cell' in b:
     t,r,c=b['cell'];cell=doc.tables[t].cell(r,c)
     if paired:cell.add_paragraph(b.get('translated',''))
     else:cell.text=b.get('translated','')
  else:
   doc=Document()
   for b in blocks:doc.add_paragraph(contents(b))
  doc.save(path)
 elif ext=='.pdf':
  from reportlab.pdfgen import canvas
  from reportlab.pdfbase import pdfmetrics
  from reportlab.pdfbase.cidfonts import UnicodeCIDFont
  pdfmetrics.registerFont(UnicodeCIDFont('STSong-Light'));c=canvas.Canvas(str(path));y=800;c.setFont('STSong-Light',11)
  for b in blocks:
   for line in contents(b).splitlines():
    while line:
     width=0;end=0
     for i,char in enumerate(line):
      width+=pdfmetrics.stringWidth(char,'STSong-Light',11)
      if width>500:break
      end=i+1
     end=max(1,end);chunk,line=line[:end],line[end:]
     if y<55:c.showPage();c.setFont('STSong-Light',11);y=800
     c.drawString(44,y,chunk);y-=17
   y-=12
  c.save()
 elif ext=='.json':path.write_text(json.dumps(blocks,ensure_ascii=False,indent=2),encoding='utf8')
 elif ext in ('.html','.htm'):
  import html
  rows=''.join('<article>'+('<p>'+html.escape(b['text'])+'</p>' if paired else '')+'<p>'+html.escape(b.get('translated',''))+'</p></article>' for b in blocks);path.write_text('<meta charset="utf-8"><style>body{max-width:900px;margin:40px auto;font:16px/1.8 sans-serif}article{border-bottom:1px solid #ddd}</style>'+rows,encoding='utf8')
 else:path.write_text('\n\n'.join(contents(b) for b in blocks),encoding='utf8')
 return {'path':str(path)}

def run(r):
 action=r['action']
 if action=='warmup':
  engine=r['engine']
  if engine=='argos':
   pkg,tr=argos();tr.translate('Hello.',r['source'],r['target'])
  elif engine in ('ocr','easyocr'):
   from PIL import Image
   tmp=ROOT/'data/temp'/('warm-'+uuid.uuid4().hex+'.png');tmp.parent.mkdir(parents=True,exist_ok=True);Image.new('RGB',(64,64),'white').save(tmp)
   try:ocr(tmp,'EasyOCR' if engine=='easyocr' else 'RapidOCR',r['source'],False)
   finally:tmp.unlink(missing_ok=True)
  else:raise RuntimeError('此引擎无需常驻模型')
  return {'loaded':True}
 if action.startswith('argos_'):
  pkg,tr=argos()
  if action=='argos_translate':return {'text':tr.translate(r['text'],r['source'],r['target'])}
  if action=='argos_catalog':
   if r.get('refresh'):refresh_argos_index(pkg)
   installed={(p.from_code,p.to_code):p for p in pkg.get_installed_packages()};available={(p.from_code,p.to_code):p for p in available_argos(pkg)};rows=[]
   for pair in sorted(set(installed)|set(available)):
    p=available.get(pair) or installed[pair];rows.append({'source_code':pair[0],'target_code':pair[1],'installed':pair in installed,'available':pair in available,'version':str(p.package_version)})
   return {'packages':rows}
  pair=tuple(r['pair'])
  if action=='argos_install':
   matches=[p for p in available_argos(pkg) if (p.from_code,p.to_code)==pair]
   if not matches:refresh_argos_index(pkg);matches=[p for p in available_argos(pkg) if (p.from_code,p.to_code)==pair]
   if not matches:raise RuntimeError('未找到所选方向的模型')
   install_argos(pkg,matches[0],pair)
  elif action=='argos_remove':
   for p in pkg.get_installed_packages():
    if (p.from_code,p.to_code)==pair:
     location=Path(p.package_path).resolve();allowed=(ROOT/'argos/data/argos-translate/packages').resolve()
     if allowed not in location.parents or Path(p.package_path).is_symlink():raise RuntimeError('模型路径不在程序目录，已取消卸载')
     pkg.uninstall(p)
  return {'ok':True}
 if action=='ocr':return ocr(r['path'],r.get('engine','RapidOCR'),r.get('language','en'),r.get('allow_download',False),r.get('executable'))
 if action=='easyocr_prepare':
  from PIL import Image
  tmp=ROOT/'data/temp/easyocr-prepare.png';tmp.parent.mkdir(parents=True,exist_ok=True);Image.new('RGB',(64,64),'white').save(tmp)
  try:ocr(tmp,'EasyOCR',r['language'],True)
  finally:tmp.unlink(missing_ok=True)
  return {'ok':True}
 if action=='download_file':return {'path':str(download(r['url'],r['path'],r.get('sha256')))}
 if action=='install_easyocr':return install_easyocr()
 if action=='install_tesseract':return install_tesseract()
 if action=='check_tesseract':return check_tesseract(r['executable'])
 if action=='check_easyocr':return check_easyocr(r['executable'])
 if action=='easyocr_catalog':
  from easyocr.config import all_lang_list
  return {'languages':[{'ch_sim':'zh','ch_tra':'zht','no':'nb'}.get(code,code) for code in all_lang_list]}
 if action=='easyocr_remove':
  manifest=ROOT/'models/easyocr/languages.json';saved=json.loads(manifest.read_text(encoding='utf8')) if manifest.exists() else {}
  record=saved.pop(r['language'],{});keep={name for entry in saved.values() for name in entry.get('files',[])}
  folder=(ROOT/'models/easyocr/models').resolve()
  if not folder.is_relative_to(ROOT):raise RuntimeError('模型路径不在程序目录，已取消删除')
  for name in record.get('files',[]):
   if name not in keep:
    p=folder/name
    if p.parent!=folder or p.suffix!='.pth' or p.is_symlink():raise RuntimeError('模型文件路径无效')
    p.unlink(missing_ok=True)
  manifest.write_text(json.dumps(saved),encoding='utf8');return {'ok':True}
 if action=='extract_runtime':return extract_runtime(r['archive'],r['destination'])
 if action=='document_read':return document_read(r['path'])
 if action=='document_export':return document_export(r)
 raise RuntimeError('未知运行时操作')

def refresh_argos_index(pkg):
 from argostranslate import settings
 incoming=Path(settings.local_package_index).with_suffix('.incoming.json')
 download(settings.remote_package_index,incoming)
 value=json.loads(incoming.read_text(encoding='utf-8-sig'))
 if not isinstance(value,list) or not value:raise RuntimeError('模型目录内容无效，已保留原目录')
 os.replace(incoming,settings.local_package_index)

def download_easyocr_model(url,filename,model_storage_directory,verbose=True):
 import hashlib
 from easyocr.config import detection_models,recognition_models
 def entries(value):
  if isinstance(value,dict):
   if 'filename' in value:yield value
   else:
    for child in value.values():yield from entries(child)
 model=next((m for group in (detection_models,recognition_models) for m in entries(group) if m.get('filename')==filename and m.get('url')==url),None)
 if not model:raise RuntimeError('EasyOCR 模型下载配置无效')
 archive=ROOT/'data/downloads'/('easyocr-'+hashlib.sha256(url.encode()).hexdigest()[:16]+'.zip')
 download(url,archive)
 stage=ROOT/'data/model-staging'/uuid.uuid4().hex
 extract_checked(archive,stage)
 matches=list(stage.rglob(filename))
 if len(matches)!=1:raise RuntimeError('EasyOCR 压缩包缺少指定模型')
 with matches[0].open('rb') as f:actual=hashlib.file_digest(f,'md5').hexdigest()
 if actual!=model['md5sum']:raise RuntimeError('EasyOCR 模型校验失败，未替换已有模型')
 destination=Path(model_storage_directory);destination.mkdir(parents=True,exist_ok=True)
 os.replace(matches[0],destination/filename)

def install_argos(pkg,package,pair):
 from argostranslate import settings
 folder=Path(settings.package_data_dir).resolve();folder.mkdir(parents=True,exist_ok=True)
 filename=re.sub(r'[^a-zA-Z0-9_.-]','_',f'{pair[0]}-{pair[1]}-{package.package_version}')+'.argosmodel'
 archive=ROOT/'data/downloads/argos'/filename
 error=None
 if not package.links:raise RuntimeError('所选模型没有可用的下载地址')
 for link in package.links[:3]:
  try:download(link,archive);error=None;break
  except Exception as e:error=e
 if error:raise error
 stage=ROOT/'data/model-staging'/uuid.uuid4().hex
 extract_checked(archive,stage)
 metadata=list(stage.rglob('metadata.json'))
 if len(metadata)!=1:raise RuntimeError('Argos 模型包缺少唯一的元数据')
 meta=json.loads(metadata[0].read_text(encoding='utf8'))
 if (meta.get('from_code'),meta.get('to_code'))!=pair:raise RuntimeError('下载的模型语言方向不匹配')
 source=metadata[0].parent
 if not (source/'model/model.bin').is_file():raise RuntimeError('Argos 模型包缺少推理文件')
 final=folder/source.name;backup=ROOT/'data/model-backups'/uuid.uuid4().hex;backup.parent.mkdir(parents=True,exist_ok=True)
 with task_control.current().applying('正在启用 Argos 模型'):
  if final.exists():move_ready(final,backup)
  try:move_ready(source,final)
  except Exception:
   if backup.exists():move_ready(backup,final)
   raise
 from argostranslate.translate import get_installed_languages
 get_installed_languages.cache_clear()
 progress({'message':'Argos 模型安装完成','downloaded':archive.stat().st_size,'total':archive.stat().st_size})

def extract_runtime(archive,destination):
 import zipfile
 destination=Path(destination).resolve();stage=destination/('.runtime-'+uuid.uuid4().hex)
 extract_checked(archive,stage)
 files=[p for p in stage.rglob('*') if p.is_file() and p.suffix.lower() in ('.dll','.exe','.txt','.md')]
 if not any(p.name=='llama-cli.exe' for p in files) or not any(p.name=='llama-server.exe' for p in files):raise RuntimeError('推理运行包缺少 llama-cli 或 llama-server')
 with task_control.current().applying('正在启用 CPU 推理引擎'):
  for path in files:os.replace(path,destination/path.name)
 return {'ok':True}

def check_tesseract(executable):
 import subprocess
 executable=Path(executable)
 if not executable.is_file():raise RuntimeError('找不到 Tesseract 引擎，请先安装或选择已有程序')
 try:
  result=task_control.run_process([str(executable),'--version'],stdin=subprocess.DEVNULL,capture_output=True,encoding='utf8',errors='replace',timeout=30,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
 except (OSError,subprocess.TimeoutExpired) as e:raise RuntimeError('Tesseract 无法运行，请检查程序及其依赖文件') from e
 version=(result.stdout+'\n'+result.stderr).strip().splitlines()[0] if (result.stdout+result.stderr).strip() else ''
 if result.returncode or not re.match(r'^tesseract\s+v?\d',version,re.I):raise RuntimeError('Tesseract 引擎校验失败，请选择可用的 Tesseract 程序')
 return {'ok':True,'path':str(executable),'version':version}

def install_tesseract():
 import platform
 if sys.platform!='win32' or platform.machine().lower() not in ('amd64','x86_64'):raise RuntimeError('自动安装当前支持 Windows x64；此平台请安装 Tesseract 并选择已有程序')
 final=ROOT/'engines/tesseract'
 if not final.resolve().is_relative_to(ROOT):raise RuntimeError('引擎路径不在程序目录，已取消安装')
 executable=final/'tesseract.exe'
 if executable.is_file():
  try:return check_tesseract(executable)
  except RuntimeError:pass
 archive=ROOT/'data/downloads/tesseract-win64-v1.3.2.zip'
 download('https://github.com/jabrailkhalil/clickntranslate/releases/download/v1.3.2/ClicknTranslate-tesseract-win64.zip?download=1',archive,'b4414878875a3ee10afca0ba2c9d47342becb970045b3db4da8e01fd86258da4')
 progress({'phase':'extract','message':'正在展开 Tesseract 便携引擎'})
 stage=ROOT/'data/model-staging'/uuid.uuid4().hex
 extract_checked(archive,stage/'unpacked')
 matches=list((stage/'unpacked').rglob('tesseract.exe'))
 if len(matches)!=1:raise RuntimeError('Tesseract 运行包缺少唯一的可执行程序')
 candidate=stage/'engine'
 shutil.copytree(matches[0].parent,candidate,ignore=shutil.ignore_patterns('*.traineddata'))
 check_tesseract(candidate/'tesseract.exe')
 final.parent.mkdir(parents=True,exist_ok=True)
 backup=ROOT/'data/model-backups'/uuid.uuid4().hex
 backup.parent.mkdir(parents=True,exist_ok=True)
 with task_control.current().applying('正在启用 Tesseract 引擎'):
  if final.exists():move_ready(final,backup)
  try:move_ready(candidate,final)
  except Exception:
   if backup.exists():move_ready(backup,final)
   raise
 progress({'message':'Tesseract 引擎已安装，可在列表中安装语言模型'})
 return check_tesseract(executable)

def check_easyocr(executable):
 import subprocess
 executable=Path(executable)
 if not executable.is_file():raise RuntimeError('请选择已有 EasyOCR 环境中的 Python 程序')
 script='import easyocr,torch,json;assert hasattr(easyocr,"Reader");assert torch.ones(1,device="cpu").item()==1;print(json.dumps({"version":easyocr.__version__,"torch":torch.__version__}))'
 try:
  checked=task_control.run_process([str(executable),'-I','-c',script],stdin=subprocess.DEVNULL,capture_output=True,encoding='utf8',errors='replace',timeout=120,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0))
 except (OSError,subprocess.TimeoutExpired) as e:raise RuntimeError('所选 Python 环境无法运行 EasyOCR，请检查程序和依赖') from e
 if checked.returncode:raise RuntimeError('所选环境缺少可用的 EasyOCR 或 PyTorch；请选择安装了 EasyOCR 的 Python 程序')
 try:result=json.loads(checked.stdout.strip().splitlines()[-1])
 except (ValueError,IndexError):raise RuntimeError('EasyOCR 环境没有返回有效的校验结果') from None
 return {'ok':True,'path':str(executable),**result}

def install_easyocr():
 if sys.platform!='win32':raise RuntimeError('此平台请为 models/easyocr/python 创建独立 Python 环境并安装 CPU 版 easyocr；自动安装包当前仅支持 Windows x64')
 import zipfile,subprocess,urllib.request
 folder=ROOT/'models/easyocr';folder.mkdir(parents=True,exist_ok=True)
 if (folder/'.ready.json').exists() and (folder/'python/python.exe').exists() and (folder/'site-packages/easyocr').is_dir():
  try:
   check=task_control.run_process([str(folder/'python/python.exe'),'-c','import easyocr,torch;assert torch.version.cuda is None'],stdin=subprocess.DEVNULL,capture_output=True,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0),timeout=120)
   if not check.returncode:return {'ok':True,'already_installed':True}
  except (OSError,subprocess.TimeoutExpired):pass
  progress({'message':'EasyOCR 环境校验未通过，正在修复 CPU 引擎'})
 stage=ROOT/'data/model-staging'/uuid.uuid4().hex;python=stage/'python';python.mkdir(parents=True)
 archive=ROOT/'data/downloads/python-3.12.10-embed-amd64.zip'
 download('https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip',archive,'4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3')
 extract_checked(archive,python)
 site=python/'Lib/site-packages';site.mkdir(parents=True,exist_ok=True)
 pip=ROOT/'data/downloads/pip-25.2-py3-none-any.whl'
 download('https://files.pythonhosted.org/packages/b7/3f/945ef7ab14dc4f9d7f40288d2df998d1837ee0888ec3659c813487572faa/pip-25.2-py3-none-any.whl',pip,'6d67a2b4e7f14d8b31b8b52648866fa717f45a1eb70e83002f4331d07e953717')
 extract_checked(pip,site)
 target=stage/'site-packages';target.mkdir()
 (python/'python312._pth').write_text('python312.zip\n.\nLib/site-packages\n../site-packages\nimport site\n',encoding='utf8')
 env=os.environ.copy()
 for protocol,address in urllib.request.getproxies().items():
  if protocol in ('http','https') and address:env.setdefault(protocol.upper()+'_PROXY',address)
 env['PIP_CACHE_DIR']=str(ROOT/'data/downloads/pip-cache');env['TEMP']=str(ROOT/'data/temp');env['TMP']=env['TEMP']
 Path(env['TEMP']).mkdir(parents=True,exist_ok=True)
 command=[str(python/'python.exe'),'-m','pip','install','--upgrade','--disable-pip-version-check','--no-warn-script-location','--progress-bar','raw','--target',str(target),'--cache-dir',env['PIP_CACHE_DIR'],'--index-url','https://pypi.org/simple','--extra-index-url','https://download.pytorch.org/whl/cpu','torch==2.6.0+cpu','torchvision==0.21.0+cpu','easyocr==1.7.2','numpy<2','opencv-python-headless<4.12','tifffile==2026.3.3']
 progress({'message':'正在安装 EasyOCR 和 CPU 依赖，请保持程序运行'})
 log=ROOT/'data/downloads/easyocr-install.log'
 from install_progress import run_pip
 if run_pip(command,env,log,progress):raise RuntimeError('EasyOCR 依赖安装失败，已保留现有引擎；可检查 data/downloads/easyocr-install.log 后重试')
 progress({'phase':'verify','message':'正在校验 EasyOCR CPU 引擎'})
 checked=task_control.run_process([str(python/'python.exe'),'-c','import easyocr,torch;assert not torch.cuda.is_available();print(torch.__version__)'],stdin=subprocess.DEVNULL,capture_output=True,env=env,creationflags=getattr(subprocess,'CREATE_NO_WINDOW',0),timeout=120)
 if checked.returncode:raise RuntimeError('EasyOCR CPU 环境校验失败，未启用新引擎')
 activated=[];backups=[]
 with task_control.current().applying('正在启用 EasyOCR CPU 引擎'):
  try:
   for name in ('python','site-packages'):
    final=folder/name
    if final.exists():
     backup=folder/(name+'.previous-'+uuid.uuid4().hex);move_ready(final,backup);backups.append((backup,final))
    move_ready(stage/name,final);activated.append(final)
   (folder/'.ready.json').write_text(json.dumps({'version':'1.7.2','torch':checked.stdout.decode('utf8').strip(),'cpu':True}),encoding='utf8')
  except Exception:
   for final in reversed(activated):move_ready(final,stage/final.name)
   for backup,final in reversed(backups):move_ready(backup,final)
   raise
 progress({'message':'EasyOCR CPU 引擎已安装并完成导入校验'})
 return {'ok':True}

if __name__=='__main__':
 if hasattr(sys.stdout,'reconfigure'):sys.stdout.reconfigure(encoding='utf8')
 if hasattr(sys.stdin,'reconfigure'):sys.stdin.reconfigure(encoding='utf8')
 protocol=sys.stdout
 for line in sys.stdin:
  try:
   request=json.loads(line)
   control=request.get('control_path')
   if control and not Path(control).resolve().is_relative_to((ROOT/'data/install-control').resolve()):raise RuntimeError('安装控制路径无效')
   with contextlib.redirect_stdout(sys.stderr),task_control.scope(control,progress,request.get('download_threads',4)):result=run(request)
   response={'ok':True,'result':result}
  except task_control.InstallCancelled as e:response={'ok':False,'cancelled':True,'error':str(e)}
  except Exception as e:response={'ok':False,'error':str(e)}
  protocol.write(json.dumps(response,ensure_ascii=False)+'\n');protocol.flush()

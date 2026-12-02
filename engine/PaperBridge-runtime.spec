from PyInstaller.utils.hooks import collect_all
from pathlib import Path
import fnmatch,json
root=Path(SPECPATH)
datas=[];binaries=[];hidden=[]
for package in ['ctranslate2','sentencepiece','rapidocr_onnxruntime','onnxruntime','argostranslate']:
 d,b,h=collect_all(package);datas+=d;binaries+=b;hidden+=h
hidden+=['argostranslate.package','argostranslate.translate','pymupdf','docx','reportlab.pdfgen.canvas','reportlab.pdfbase.cidfonts']
a=Analysis([str(root/'runtime.py')],pathex=[str(root)],binaries=binaries,datas=datas,hiddenimports=hidden,excludes=['PyQt5','PySide6','torch','torchvision','stanza','minisbd','spacy','tkinter','matplotlib','pandas','scipy','sklearn','pytest','IPython'],noarchive=False)
policy=json.loads((root/'runtime-policy.json').read_text(encoding='utf8'))
a.binaries=[entry for entry in a.binaries if not any(fnmatch.fnmatch(entry[0].replace('\\','/').lower(),pattern) for pattern in policy['excluded_optional_binaries'])]
pyz=PYZ(a.pure)
exe=EXE(pyz,a.scripts,[],exclude_binaries=True,name='PaperBridge-runtime',console=True)
coll=COLLECT(exe,a.binaries,a.datas,name='PaperBridge-runtime')

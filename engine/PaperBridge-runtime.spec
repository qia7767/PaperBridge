from PyInstaller.utils.hooks import collect_all
from pathlib import Path
root=Path(SPECPATH)
datas=[];binaries=[];hidden=[]
for package in ['ctranslate2','sentencepiece','rapidocr_onnxruntime','onnxruntime','argostranslate']:
 d,b,h=collect_all(package);datas+=d;binaries+=b;hidden+=h
hidden+=['argostranslate.package','argostranslate.translate','pymupdf','docx','reportlab.pdfgen.canvas','reportlab.pdfbase.cidfonts']
a=Analysis([str(root/'runtime.py')],pathex=[str(root)],binaries=binaries,datas=datas,hiddenimports=hidden,excludes=['PyQt5','PySide6','torch','torchvision','stanza','minisbd','spacy','tkinter','matplotlib','pandas','scipy','sklearn','pytest','IPython'],noarchive=False)
pyz=PYZ(a.pure)
exe=EXE(pyz,a.scripts,[],exclude_binaries=True,name='PaperBridge-runtime',console=True)
coll=COLLECT(exe,a.binaries,a.datas,name='PaperBridge-runtime')

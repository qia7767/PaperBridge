"""Headless release-runtime checks using owned fixtures; no desktop or large models."""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--runtime', required=True, type=Path)
    p.add_argument('--out', required=True, type=Path)
    a = p.parse_args()
    from PIL import Image, ImageDraw, ImageFont
    from docx import Document
    from reportlab.pdfgen import canvas
    with tempfile.TemporaryDirectory(prefix='paperbridge-runtime-smoke-') as temp:
        root = Path(temp)
        (root / 'data/temp').mkdir(parents=True)
        pdf = root / 'input.pdf'
        c = canvas.Canvas(str(pdf)); c.drawString(50, 750, 'PaperBridge PDF research fixture.'); c.save()
        docx = root / 'input.docx'
        doc = Document(); doc.add_paragraph('PaperBridge DOCX research fixture.'); doc.save(docx)
        image = Image.new('RGB', (640, 110), 'white')
        ImageDraw.Draw(image).text((18, 30), 'PaperBridge OCR 2026', fill='black', font=ImageFont.truetype('C:/Windows/Fonts/arial.ttf', 36))
        png = root / 'ocr.png'; image.save(png)
        blocks = [{'text': 'Source fixture.', 'translated': 'Translated fixture.'}]
        requests = [
            {'action': 'document_read', 'path': str(pdf)},
            {'action': 'document_read', 'path': str(docx)},
            {'action': 'document_export', 'path': str(root / 'out.docx'), 'blocks': blocks},
            {'action': 'document_export', 'path': str(root / 'out.pdf'), 'blocks': blocks},
            {'action': 'document_read', 'path': str(root / 'out.docx')},
            {'action': 'document_read', 'path': str(root / 'out.pdf')},
            {'action': 'ocr', 'path': str(png), 'engine': 'RapidOCR', 'language': 'en'},
            {'action': 'argos_catalog', 'refresh': False},
        ]
        # No package/model download is requested; block accidental HTTP from the fixture.
        env = {**os.environ, 'HTTP_PROXY': 'http://127.0.0.1:9', 'HTTPS_PROXY': 'http://127.0.0.1:9', 'NO_PROXY': '',
               'OMP_NUM_THREADS': '1', 'OPENBLAS_NUM_THREADS': '1'}
        run = subprocess.run([str((a.runtime / 'PaperBridge-runtime.exe').resolve()), '--root', str(root), '--kind', 'release-smoke'],
                             input=''.join(json.dumps(r) + '\n' for r in requests).encode('utf8'),
                             capture_output=True, check=True, timeout=180, env=env,
                             creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
        results = [json.loads(line) for line in run.stdout.decode('utf8').splitlines() if line.strip()]
        assert len(results) == len(requests), run.stdout[:1000]
        for req, result in zip(requests, results):
            assert result.get('ok'), (req['action'], result)
        assert 'PDF research' in str(results[0])
        assert 'DOCX research' in str(results[1])
        assert 'Translated fixture.' in str(results[4])
        assert 'Translated fixture.' in str(results[5])
        text = results[6]['result']['text'].lower()
        assert 'paperbridge' in text.replace(' ', '') and '2026' in text, text
        assert (root / 'out.docx').stat().st_size > 0 and (root / 'out.pdf').stat().st_size > 0
        receipt = {'passed': True, 'checks': [r['action'] for r in requests], 'ocr_text': results[6]['result']['text'],
                   'desktop_operated': False, 'large_translation_models_loaded': False, 'downloads_requested': False}
        a.out.write_text(json.dumps(receipt, ensure_ascii=False, indent=2), encoding='utf8')
        print('PASS: clean frozen runtime PDF/DOCX read/write, RapidOCR image recognition and Argos CPU-library imports.')


if __name__ == '__main__':
    main()

"""Collect metadata/notices for modules in the exact PyInstaller build (review required)."""
import argparse
import ast
import importlib.metadata as metadata
import json
import shutil
from pathlib import Path


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--toc', type=Path, required=True)
    p.add_argument('--out', type=Path, required=True)
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=False)
    modules = {row[0].split('.')[0] for row in ast.literal_eval(a.toc.read_text(encoding='utf8'))[1]
               if 'site-packages' in str(row[1])}
    owners = metadata.packages_distributions()
    packages = sorted({d for name in modules for d in owners.get(name, [])})
    unresolved = sorted(name for name in modules if not owners.get(name))
    rows = []
    for name in packages:
        d = metadata.distribution(name)
        notices = []
        for f in d.files or []:
            # Use recorded package files rather than traversing the developer's environment.
            if any(x in f.name.lower() for x in ['license', 'licence', 'copying', 'notice']):
                src = Path(d.locate_file(f))
                if src.is_file() and '..' not in f.parts:
                    dest = a.out / name / Path(*f.parts)
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(src, dest)
                    notices.append(dest.relative_to(a.out).as_posix())
        rows.append({'name': name, 'version': d.version,
                     'license': d.metadata.get('License-Expression') or d.metadata.get('License'),
                     'project_urls': d.metadata.get_all('Project-URL') or [], 'notices': notices})
    report = {'packages': rows, 'unresolved_modules': unresolved,
              'missing_notice_files': [r['name'] for r in rows if not r['notices']],
              'review_required': True,
              'extra_review': ['Python/stdlib and native DLL notices', 'RapidOCR model provenance',
                               'PyMuPDF/MuPDF AGPL and corresponding source',
                               'Native libraries in PyInstaller binaries/data TOCs']}
    (a.out / 'inventory.json').write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding='utf8')
    print(json.dumps({'packages': len(rows), 'unresolved': unresolved,
                      'missing_notices': report['missing_notice_files']}, ensure_ascii=False))


if __name__ == '__main__':
    main()

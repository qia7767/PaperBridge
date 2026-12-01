"""Collect cached Rust crate notices for exact registry packages in Cargo.lock."""
import argparse
import json
import os
import shutil
import re
import tomllib
import zipfile
from pathlib import Path


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--cargo-home', type=Path, default=Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo')))
    p.add_argument('--out', type=Path, required=True)
    p.add_argument('--target-tree', type=Path, help='cargo tree --edges normal,build --prefix none for the release target')
    p.add_argument('--supplemental-notices', type=Path, help='Versioned upstream notices missing from crate archives')
    p.add_argument('--sources-out', type=Path, help='Optional ZIP of exact cached registry sources for this graph')
    a = p.parse_args()
    a.out.mkdir(parents=True, exist_ok=False)
    root = Path(__file__).resolve().parents[1]
    packages = tomllib.loads((root / 'src-tauri/Cargo.lock').read_text(encoding='utf8'))['package']
    selected = None
    if a.target_tree:
        selected = set(re.findall(r'^([\w-]+) v([^\s]+)', a.target_tree.read_text(encoding='utf-8-sig'), re.M))
        if not selected:
            raise ValueError('The target dependency tree is empty')
    rows = []
    source_folders = []
    for pkg in packages:
        if not pkg.get('source', '').startswith('registry+'):
            continue
        if selected is not None and (pkg['name'], pkg['version']) not in selected:
            continue
        key = pkg['name'] + '-' + pkg['version']
        folders = list((a.cargo_home / 'registry/src').glob('*/' + key))
        row = {'name': pkg['name'], 'version': pkg['version'], 'checksum': pkg.get('checksum'), 'notices': []}
        if folders:
            folder = folders[0]
            source_folders.append((key, folder))
            info = tomllib.loads((folder / 'Cargo.toml').read_text(encoding='utf8'))['package']
            row.update({k: info.get(k) for k in ['license', 'repository', 'homepage']})
            for file in folder.rglob('*'):
                rel = file.relative_to(folder)
                if file.is_file() and (any(n in file.name.lower() for n in ['license', 'licence', 'copying', 'notice'])
                                       or info.get('license-file') == rel.as_posix()):
                    dest = a.out / key / rel
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(file, dest)
                    row['notices'].append((Path(key) / rel).as_posix())
        if a.supplemental_notices and (a.supplemental_notices / key).is_dir():
            for file in sorted((a.supplemental_notices / key).rglob('*')):
                if file.is_file():
                    rel = file.relative_to(a.supplemental_notices)
                    dest = a.out / rel
                    dest.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copy2(file, dest)
                    if file.name != 'PROVENANCE.json':
                        row['notices'].append(rel.as_posix())
        rows.append(row)
    missing = [r['name'] + '-' + r['version'] for r in rows if not r['notices']]
    (a.out / 'inventory.json').write_text(json.dumps({'packages': rows, 'missing_notices': missing,
        'scope': ('Release target normal/build graph; see target-tree.txt' if selected is not None
                  else 'Cargo.lock registry dependency superset; includes platform/build-only packages'),
        'review_required': True}, indent=2), encoding='utf8')
    if a.target_tree:
        tree = a.target_tree.read_text(encoding='utf-8-sig')
        tree = re.sub(r'(?m)^(paperbridge-ui v\S+) \([^\r\n]+\)', r'\1', tree)
        (a.out / 'target-tree.txt').write_text(tree, encoding='utf8')
    if a.sources_out:
        if len(source_folders) != len(rows):
            raise ValueError('Some exact source packages are not cached')
        with zipfile.ZipFile(a.sources_out, 'x', zipfile.ZIP_DEFLATED, compresslevel=6, strict_timestamps=False) as z:
            for key, folder in source_folders:
                for file in sorted(folder.rglob('*')):
                    if file.is_file():
                        if file.is_symlink() or not file.resolve().is_relative_to(folder):
                            raise ValueError('Linked crate source is not allowed')
                        z.write(file, Path('registry-sources') / key / file.relative_to(folder))
            z.write(a.out / 'inventory.json', 'registry-sources/inventory.json')
            if a.target_tree:
                z.write(a.out / 'target-tree.txt', 'registry-sources/target-tree.txt')
            if a.supplemental_notices:
                for file in sorted(a.supplemental_notices.rglob('*')):
                    if file.is_file():
                        z.write(file, Path('registry-sources/supplemental-notices') / file.relative_to(a.supplemental_notices))
        print(f'Wrote exact registry sources: {a.sources_out.name}')
    print(json.dumps({'packages': len(rows), 'missing_notices': missing}))


if __name__ == '__main__':
    main()

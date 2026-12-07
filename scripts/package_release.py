"""Create reviewable source/Core archives without copying a personal installation."""
import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ROOT_FILES = {'.gitignore', '.gitattributes', 'LICENSE', 'NOTICE.md', 'README.md',
              'BUILD.md', 'PORTABILITY.md', 'HYMT-MODELS.md', 'TERMINOLOGY.md',
              'package.json', 'package-lock.json'}
EXTENSIONS = {
    'web': {'.js', '.json', '.html', '.css', '.svg', '.png', '.ico'},
    'locales': {'.tsv', '.md'}, 'docs': {'.md', '.svg', '.png'}, 'scripts': {'.py', '.ps1'},
    'tests': {'.js', '.cjs', '.py', '.md'},
    'engine': {'.py', '.ps1', '.txt', '.spec', '.md', '.json'},
    'src-tauri': {'.rs', '.toml', '.lock', '.json', '.png', '.ico'},
}
SECRET = re.compile(rb'(?:sk-(?:proj-)?[A-Za-z0-9_-]{24,}|hf_[A-Za-z0-9]{30,}|AKIA[A-Z0-9]{16}|-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----)')
PRIVATE = {'settings.json', 'config.json', 'terminology.json', '.env'}
EXCLUDE = {'build', 'dist', 'target', 'node_modules', '.venv', '__pycache__',
           'data', 'webview-data', 'test-results', 'playwright-report'}


def sha(path):
    with path.open('rb') as stream:
        return hashlib.file_digest(stream, 'sha256').hexdigest()


def source_files():
    candidates = []
    for current, directories, filenames in os.walk(ROOT, followlinks=False):
        folder = Path(current)
        directories[:] = sorted(d for d in directories if d not in EXCLUDE and (
            folder != ROOT or d in EXTENSIONS))
        for name in directories:
            path = folder / name
            if path.is_symlink() or not path.resolve().is_relative_to(ROOT):
                raise ValueError(f'Source directory link is not allowed: {path.relative_to(ROOT)}')
        candidates.extend(folder / name for name in filenames)
    for path in sorted(candidates):
        rel = path.relative_to(ROOT)
        if any(p in EXCLUDE for p in rel.parts) or rel.parts[0] not in {*EXTENSIONS, *ROOT_FILES}:
            continue
        if path.is_symlink() or not path.resolve().is_relative_to(ROOT):
            raise ValueError(f'Source links are not allowed: {rel}')
        if not path.is_file():
            continue
        allowed = rel.as_posix() in ROOT_FILES or (
            rel.parts[0] in EXTENSIONS and path.suffix in EXTENSIONS[rel.parts[0]])
        allowed |= rel.as_posix() == 'web/flags/LICENSE'
        if not allowed:
            continue
        if path.name in PRIVATE or path.name.startswith('.env.') or 'history.json' in path.name:
            raise ValueError(f'Private file in source allowlist: {rel}')
        if path.stat().st_size > 5 * 1024 * 1024:
            raise ValueError(f'Unexpectedly large source file: {rel}')
        if path.suffix not in {'.ico', '.png'} and SECRET.search(path.read_bytes()):
            raise ValueError(f'Possible credential in {rel}; inspect locally before exporting')
        yield path, rel


def archive(folder, destination):
    if destination.exists():
        raise FileExistsError(destination)
    staged = destination.with_suffix(destination.suffix + '.partial')
    try:
        # Crates often use a reproducible 1970 timestamp; ZIP dates begin in 1980.
        with zipfile.ZipFile(staged, 'x', zipfile.ZIP_DEFLATED, compresslevel=6, strict_timestamps=False) as z:
            for path in sorted(folder.rglob('*')):
                if path.is_file():
                    z.write(path, Path(folder.name) / path.relative_to(folder))
        if staged.stat().st_size >= 2 * 1024**3:
            raise ValueError('Release asset reaches GitHub\'s 2 GiB limit')
        staged.rename(destination)
    except Exception:
        staged.unlink(missing_ok=True)
        raise


def verify_public_binary(binary):
    if not binary.is_file():
        raise ValueError('A Windows release executable is required')
    with binary.open('rb') as stream:
        if stream.read(2) != b'MZ':
            raise ValueError('Not a Windows executable')
    if os.name != 'nt':
        raise ValueError('Validate the Windows release executable on Windows')
    with tempfile.TemporaryDirectory(prefix='paperbridge-release-check-') as temp:
        root = Path(temp)
        request, result = root / 'request.json', root / 'result.json'
        request.write_text('{"action":"settings"}', encoding='utf8')
        subprocess.run([str(binary.resolve()), '--core-request', str(request), str(result)],
                       env={**os.environ, 'PAPERBRIDGE_DATA_ROOT': str(root / 'isolated')},
                       check=True, timeout=20, creationflags=subprocess.CREATE_NO_WINDOW)
        response = json.loads(result.read_text(encoding='utf8'))
        if response.get('ok') is not False or response.get('error') != '此构建未启用开发测试接口':
            raise ValueError('Refusing to package an executable with the development interface enabled')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--version', required=True)
    parser.add_argument('--binary', type=Path)
    parser.add_argument('--native-notices', type=Path)
    parser.add_argument('--runtime', type=Path)
    parser.add_argument('--runtime-notices', type=Path)
    parser.add_argument('--runtime-sources', type=Path)
    parser.add_argument('--candidate', action='store_true', help='Prepare a Core release candidate with notices and exact dependency sources')
    parser.add_argument('--stable', action='store_true', help='Use stable release labels with the same --candidate redistribution checks')
    parser.add_argument('--dependency-sources', type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    if args.stable and not args.candidate:
        parser.error('--stable requires the --candidate redistribution checks')
    if not re.fullmatch(r'[0-9A-Za-z][0-9A-Za-z.+-]{0,50}', args.version):
        parser.error('Use a filename-safe version')
    out = args.out.resolve()
    if out == ROOT or ROOT in out.parents:
        parser.error('Export outside the source tree')
    if out.exists():
        parser.error('Output must be a new directory; existing artifacts are never overwritten')
    files = list(source_files())  # Complete preflight before creating output.
    if args.candidate:
        if not args.binary or not args.native_notices or not args.dependency_sources:
            parser.error('A candidate requires a binary, native notices and exact dependency sources')
        inventory = json.loads((args.native_notices / 'inventory.json').read_text(encoding='utf8'))
        if inventory.get('missing_notices') or not inventory.get('packages'):
            parser.error('Complete the native dependency notices before preparing a candidate')
        if not args.dependency_sources.is_file() or not zipfile.is_zipfile(args.dependency_sources):
            parser.error('A dependency source ZIP is required')
        if args.runtime:
            if not args.runtime_notices or not args.runtime_sources or not zipfile.is_zipfile(args.runtime_sources):
                parser.error('A Standard candidate requires runtime notices and corresponding source ZIP')
            report = json.loads((args.runtime_notices / 'inventory.json').read_text(encoding='utf8'))
            review = json.loads((args.runtime_notices / 'release-review.json').read_text(encoding='utf8'))
            if report.get('missing_notice_files') or report.get('unresolved_modules') or not report.get('packages') or not review.get('redistribution_ready'):
                parser.error('Complete the runtime inventory and source/provenance review before packaging')
    if args.binary:
        verify_public_binary(args.binary)
    out.mkdir(parents=True)
    source = out / 'PaperBridge-source'
    manifest = []
    for path, rel in files:
        target = source / rel
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, target)
        manifest.append({'path': rel.as_posix(), 'size': target.stat().st_size, 'sha256': sha(target)})
    (out / 'source-manifest.json').write_text(json.dumps(manifest, indent=2), encoding='utf8')
    archive(source, out / f'PaperBridge-{args.version}-source.zip')
    catalog = json.loads((ROOT / 'src-tauri/src/hymt_catalog.json').read_text(encoding='utf8'))
    for model in catalog:
        model['url'] = f"https://huggingface.co/{model['repo']}/resolve/{model['revision']}/{model['file']}"
        model['license_url'] = f"https://huggingface.co/{model['repo']}/blob/{model['revision']}/{model.get('license_file', 'License.txt')}"
    (out / 'models.json').write_text(json.dumps(catalog, ensure_ascii=False, indent=2), encoding='utf8')
    paddle = {'engine': 'PaddleOCR-VL-1.8',
              'safetensors': json.loads((ROOT / 'engine/paddleocr-vl-model.json').read_text(encoding='utf8')),
              'gguf': json.loads((ROOT / 'engine/paddleocr-vl-gguf.json').read_text(encoding='utf8'))}
    (out / 'paddleocr-models.json').write_text(json.dumps(paddle, ensure_ascii=False, indent=2), encoding='utf8')
    shutil.copy2(ROOT / 'docs/RELEASE_NOTES.md', out / 'RELEASE_NOTES.md')
    if args.dependency_sources:
        shutil.copy2(args.dependency_sources, out / args.dependency_sources.name)
    if args.runtime_sources:
        shutil.copy2(args.runtime_sources, out / args.runtime_sources.name)
    if args.binary:
        core = out / 'PaperBridge-Core'
        core.mkdir()
        shutil.copy2(args.binary, core / 'PaperBridge.exe')
        for file in ['LICENSE', 'NOTICE.md', 'README.md', 'BUILD.md', 'PORTABILITY.md', 'HYMT-MODELS.md', 'TERMINOLOGY.md']:
            shutil.copy2(ROOT / file, core / file)
        shutil.copytree(ROOT / 'docs', core / 'docs')
        (core / 'licenses').mkdir()
        shutil.copy2(ROOT / 'web/flags/LICENSE', core / 'licenses/flag-icons-MIT.txt')
        if args.native_notices:
            shutil.copytree(args.native_notices, core / 'licenses/rust')
        (core / 'PACKAGE.txt').write_text(
            ('CORE RELEASE' if args.stable else 'CORE RELEASE CANDIDATE' if args.candidate else 'CORE REVIEW BUILD') + ': no OCR/document runtime or translation weights.\n'
            'Build WITHOUT --features test-harness. Keep matching source and notices.\n'
            'This archive has not been digitally signed. See docs/RELEASING.md.\n', encoding='utf8')
        (core / 'SOURCES.txt').write_text(
            f'Application source: PaperBridge-{args.version}-source.zip in the same release.\n'
            + (f'Exact Windows dependency/build sources: {args.dependency_sources.name}\n' if args.dependency_sources else '')
            + 'Keep these source archives available with this binary. Cargo.lock, build scripts, and instructions are included.\n'
            + 'Individual notices and upstream repositories are recorded in licenses/rust/inventory.json.\n', encoding='utf8')
        (out / 'build-info.json').write_text(json.dumps({
            'version': args.version, 'target': 'x86_64-pc-windows-msvc',
            'binary_sha256': sha(args.binary), 'development_interface_enabled': False,
            'runtime_included': bool(args.runtime), 'translation_weights_included': False,
            'digitally_signed': False, 'published': False,
        }, indent=2), encoding='utf8')
        archive(core, out / f'PaperBridge-{args.version}-windows-x64-Core{ "" if args.candidate else "-DRAFT"}.zip')
        if args.runtime:
            if not args.runtime_notices or not (args.runtime / 'PaperBridge-runtime.exe').is_file():
                parser.error('A clean runtime directory and its reviewed notices are required')
            # Never copy user data or translation weights from a runtime-shaped folder.
            runtime_root = args.runtime.resolve()
            for path in args.runtime.rglob('*'):
                rel = path.relative_to(args.runtime)
                # cv2/data and sacremoses/data are immutable package resources.
                if path.is_symlink() or not path.resolve().is_relative_to(runtime_root) or rel.parts[0].lower() in {'data', 'webview-data'} or path.suffix.lower() in {'.gguf', '.part', '.log'}:
                    raise ValueError(f'Unexpected runtime file: {path.name}')
            standard = out / 'PaperBridge-Standard'
            shutil.copytree(core, standard)
            shutil.copytree(args.runtime, standard / 'runtime', ignore=shutil.ignore_patterns('__pycache__', '*.pyc'))
            shutil.copytree(args.runtime_notices, standard / 'licenses/runtime')
            # Optional embedded EasyOCR interpreter imports these modules beside the EXE.
            for name in ['runtime.py', 'downloads.py', 'install_progress.py', 'task_control.py', 'parallel_download.py']:
                shutil.copy2(ROOT / 'engine' / name, standard / 'runtime' / name)
            (standard / 'licenses/runtime/runtime-files.json').write_text(json.dumps([
                {'path': p.relative_to(standard / 'runtime').as_posix(), 'size': p.stat().st_size, 'sha256': sha(p)}
                for p in sorted((standard / 'runtime').rglob('*')) if p.is_file()
            ], indent=2), encoding='utf8')
            shutil.copy2(ROOT / 'engine/LICENSE-AGPL-3.0.txt', standard / 'licenses/AGPL-3.0.txt')
            shutil.copy2(ROOT / 'engine/NOTICE.md', standard / 'licenses/RUNTIME-NOTICE.md')
            (standard / 'PACKAGE.txt').write_text(
                ('STANDARD RELEASE' if args.stable else 'STANDARD RELEASE CANDIDATE' if args.candidate else 'STANDARD REVIEW BUILD') + ': RapidOCR and PDF/DOCX runtime included; no large translation weights.\n'
                'Individual component licenses apply. PyMuPDF/MuPDF portions use AGPL-3.0.\n'
                'Matching source archives are provided in the same Release; see SOURCES.txt.\n'
                'Windows x64 and WebView2 required. This archive is not digitally signed.\n', encoding='utf8')
            with (standard / 'SOURCES.txt').open('a', encoding='utf8') as stream:
                stream.write(f'Runtime corresponding sources: {args.runtime_sources.name if args.runtime_sources else "not yet supplied"}\n'
                             'See docs/RUNTIME_BUILD.md and licenses/runtime/source-manifest.json.\n'
                             'Original licenses and native/model provenance: licenses/runtime/.\n')
            archive(standard, out / f'PaperBridge-{args.version}-windows-x64-Standard{"" if args.candidate else "-DRAFT"}.zip')
    checks = [f'{sha(p)}  {p.name}' for p in sorted(out.iterdir()) if p.is_file()]
    (out / 'SHA256SUMS.txt').write_text('\n'.join(checks) + '\n', encoding='utf8')
    print(json.dumps({'output': str(out), 'source_files': len(files), 'private_data_copied': False,
                      'translation_weights_copied': False, 'published': False}, ensure_ascii=False))


if __name__ == '__main__':
    main()

"""Optional, isolated PaddleOCR-VL worker. Inference never downloads files."""
import contextlib
import json
import os
from pathlib import Path
import subprocess
import sys
import uuid

PROTOCOL = sys.stdout
ROOT = None
_model = _processor = None
_device = None
_prepared = False


def progress(value):
    PROTOCOL.write(json.dumps({'event': 'model-progress', 'data': value}, ensure_ascii=False) + '\n')
    PROTOCOL.flush()


def model_dir():
    return ROOT / 'models/paddleocr-vl/PaddleOCR-VL-1.8'


def manifest():
    return json.loads(Path(__file__).with_name('paddleocr-vl-model.json').read_text(encoding='utf8'))


def environment_python(folder):
    return folder / 'python/python.exe'


def check_environment(executable, device):
    import task_control
    script = ('import json,torch,transformers;'
              'from transformers import AutoModelForImageTextToText,AutoProcessor;'
              'assert transformers.__version__=="5.25.0";'
              + ('assert torch.cuda.is_available(),"CUDA unavailable";' if device == 'cuda' else '')
              + 'print(json.dumps({"transformers":transformers.__version__,"torch":torch.__version__,"cuda":torch.cuda.is_available()}))')
    result = task_control.run_process([str(executable), '-I', '-c', script], capture_output=True,
                                     encoding='utf8', errors='replace', timeout=120,
                                     creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
    if result.returncode:
        raise RuntimeError('PaddleOCR-VL 环境校验失败，请检查 PyTorch、Transformers 5.25.0 和所选设备')
    return json.loads(result.stdout.strip().splitlines()[-1])


def install_environment(device):
    if sys.platform != 'win32':
        raise RuntimeError('此平台请安装 Transformers 5.25.0 和 PyTorch，然后选择已有 Python 程序')
    import urllib.request
    import task_control
    from downloads import fetch, extract_checked
    from install_progress import run_pip
    # This interpreter is only used to bootstrap a separate, portable environment.
    # Neither system Python nor the existing OCR runtime is modified.
    stage = ROOT / ('data/model-staging/paddleocr-vl-' + device)
    stage.mkdir(parents=True, exist_ok=True)
    python = stage / 'python'
    archive = ROOT / 'data/downloads/python-3.12.10-embed-amd64.zip'
    fetch('https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip', archive,
          '4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3', progress)
    bootstrap = ROOT / 'engines/paddleocr-vl/bootstrap/python'
    if not (bootstrap / 'python.exe').is_file():
        extract_checked(archive, bootstrap)
    extract_checked(archive, python)
    pip = ROOT / 'data/downloads/pip-25.2-py3-none-any.whl'
    fetch('https://files.pythonhosted.org/packages/b7/3f/945ef7ab14dc4f9d7f40288d2df998d1837ee0888ec3659c813487572faa/pip-25.2-py3-none-any.whl', pip,
          '6d67a2b4e7f14d8b31b8b52648866fa717f45a1eb70e83002f4331d07e953717', progress)
    extract_checked(pip, python / 'Lib/site-packages')
    target = stage / 'site-packages'
    target.mkdir(exist_ok=True)
    (python / 'python312._pth').write_text('python312.zip\n.\nLib/site-packages\n../site-packages\nimport site\n', encoding='utf8')
    env = os.environ.copy()
    for protocol, address in urllib.request.getproxies().items():
        if protocol in ('http', 'https') and address:
            env.setdefault(protocol.upper() + '_PROXY', address)
    env['PIP_CACHE_DIR'] = str(ROOT / 'data/downloads/pip-cache')
    env['TEMP'] = env['TMP'] = str(ROOT / 'data/temp')
    Path(env['TEMP']).mkdir(parents=True, exist_ok=True)
    backend = 'cu128' if device == 'cuda' else 'cpu'
    def report(value):
        value = dict(value)
        if 'message' in value:
            value['message'] = value['message'].replace('CPU 依赖', 'PaddleOCR-VL 依赖')
        progress(value)
    common = [str(environment_python(stage)), '-m', 'pip', 'install', '--upgrade',
              '--disable-pip-version-check', '--no-warn-script-location', '--progress-bar', 'raw',
              '--target', str(target), '--cache-dir', env['PIP_CACHE_DIR']]
    log = ROOT / 'data/downloads/paddleocr-vl-install.log'
    # Pin the wheel variant too, so a CPU install cannot silently pull CUDA wheels.
    if run_pip(common + ['--index-url', 'https://pypi.org/simple', '--extra-index-url',
                         'https://download.pytorch.org/whl/' + backend,
                         'torch==2.10.0+' + backend, 'torchvision==0.25.0+' + backend,
                         'transformers[vision]==5.25.0'], env, log, report):
        raise RuntimeError('PaddleOCR-VL 依赖安装失败，请检查 data/downloads/paddleocr-vl-install.log')
    info = check_environment(environment_python(stage), device)
    (stage / '.ready.json').write_text(json.dumps(info), encoding='utf8')
    final = ROOT / ('engines/paddleocr-vl/' + device)
    final.parent.mkdir(parents=True, exist_ok=True)
    backup = ROOT / ('data/model-backups/paddleocr-vl-' + uuid.uuid4().hex)
    backup.parent.mkdir(parents=True, exist_ok=True)
    with task_control.current().applying('正在启用 PaddleOCR-VL 引擎'):
        if final.exists():
            final.rename(backup)
        try:
            stage.rename(final)
        except Exception:
            if backup.exists():
                backup.rename(final)
            raise
    return info


def install_model():
    from downloads import fetch
    import task_control
    data = manifest()
    folder = model_dir()
    folder.mkdir(parents=True, exist_ok=True)
    for entry in data['files']:
        fetch('https://huggingface.co/' + data['repository'] + '/resolve/' + data['revision'] + '/' + entry['name'],
              folder / entry['name'], entry['sha256'], progress)
    with task_control.current().applying('正在启用 PaddleOCR-VL 模型'):
        temp = folder / '.ready.tmp'
        temp.write_text(json.dumps({'revision': data['revision']}), encoding='utf8')
        os.replace(temp, folder / '.ready.json')
    return {'ok': True}


def load(device):
    global _model, _processor, _device, _prepared
    if _model is not None:
        if device != _device:
            raise RuntimeError('请先释放当前模型，再加载所选设备')
        return
    folder = model_dir()
    if not (folder / '.ready.json').is_file():
        raise RuntimeError('请先在模型管理中安装 PaddleOCR-VL-1.8 模型')
    import torch
    from transformers import AutoModelForImageTextToText, AutoProcessor
    if device == 'cuda' and not torch.cuda.is_available():
        raise RuntimeError('NVIDIA GPU 不可用，请检查驱动或选择 CPU')
    # A single resident model and one image per request. All inputs are local.
    threads=int(os.environ.get("PAPERBRIDGE_PADDLE_THREADS", "0"))
    torch.set_num_threads(threads if 1<=threads<=256 else max(1, min(4, (os.cpu_count() or 4) // 2)))
    dtype = (torch.bfloat16 if torch.cuda.is_bf16_supported() else torch.float16) if device == 'cuda' else torch.float32
    _processor = AutoProcessor.from_pretrained(folder, local_files_only=True, trust_remote_code=False)
    try:
        _model = AutoModelForImageTextToText.from_pretrained(folder, dtype=dtype, local_files_only=True,
                                                           trust_remote_code=False).to(device).eval()
    except torch.cuda.OutOfMemoryError as error:
        raise RuntimeError('显存不足，请释放其他 GPU 模型、缩小识别区域或将 PaddleOCR-VL 切换到 CPU') from error
    _device = device
    _prepared = False


def infer(image, max_tokens):
    import torch
    # Screenshot OCR only: no heavyweight page-layout model or batching server.
    messages = [{'role': 'user', 'content': [{'type': 'image', 'image': image}, {'type': 'text', 'text': 'OCR:'}]}]
    try:
        with torch.inference_mode():
            inputs = _processor.apply_chat_template(messages, add_generation_prompt=True, tokenize=True,
                return_dict=True, return_tensors='pt', processor_kwargs={'images_kwargs': {'size': {
                    'shortest_edge': _processor.image_processor.size['shortest_edge'],
                    'longest_edge': 512 * 28 * 28}}}).to(_model.device)
            output = _model.generate(**inputs, max_new_tokens=max_tokens, do_sample=False, use_cache=True)
            ids = output[0, inputs['input_ids'].shape[-1]:].tolist()
            text = _processor.decode(ids, skip_special_tokens=True).strip()
        return text
    except torch.cuda.OutOfMemoryError as error:
        raise RuntimeError('显存不足，请释放其他 GPU 模型、缩小识别区域或将 PaddleOCR-VL 切换到 CPU') from error

def warmup(device):
    global _prepared
    load(device)
    if _prepared:
        return {'ok': True}
    from PIL import Image, ImageDraw
    with Image.new('RGB', (224, 112), 'white') as image:
        ImageDraw.Draw(image).text((100, 40), 'A', fill='black')
        infer(image, 2)
    if device == 'cuda':
        import torch
        torch.cuda.synchronize()
    _prepared = True
    return {'ok': True}


def recognize(path, device):
    global _prepared
    from PIL import Image
    load(device)
    with Image.open(path) as original:
        image = original.convert('RGB')
    try:
        text = infer(image, 2048)
        _prepared = True
        return {'text': text, 'items': []}
    finally:
        image.close()


def run(request):
    # Weight downloads have no execution device. The selected GGUF backend may
    # be Vulkan while the user downloads the independent Safetensors variant.
    action = request.get('action')
    if action == 'install_model':
        return install_model()
    device = request.get('device', os.environ.get('PAPERBRIDGE_PADDLE_DEVICE', 'cpu'))
    if device not in ('cpu', 'cuda'):
        raise ValueError('PaddleOCR-VL 设备无效')
    if action == 'install_environment':
        return install_environment(device)
    if action == 'check':
        return check_environment(request['executable'], device)
    if action == 'warmup':
        return warmup(device)
    if action == 'ocr':
        return recognize(request['path'], _device or device)
    raise ValueError('PaddleOCR-VL 操作无效')


def main():
    global ROOT, PROTOCOL
    ROOT = Path(sys.argv[sys.argv.index('--root') + 1]).resolve()
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import task_control
    os.environ['HF_HUB_OFFLINE'] = '1'
    os.environ['TRANSFORMERS_OFFLINE'] = '1'
    os.environ['HF_HOME'] = str(ROOT / 'models/cache')
    os.environ['TOKENIZERS_PARALLELISM'] = 'false'
    if hasattr(sys.stdout, 'reconfigure'):
        sys.stdout.reconfigure(encoding='utf8')
        sys.stdin.reconfigure(encoding='utf8')
    PROTOCOL = sys.stdout
    for line in sys.stdin:
        try:
            request = json.loads(line)
            control = request.get('control_path')
            if control and not Path(control).resolve().is_relative_to((ROOT / 'data/install-control').resolve()):
                raise ValueError('安装控制路径无效')
            with contextlib.redirect_stdout(sys.stderr), task_control.scope(control, progress, request.get('download_threads', 4)):
                result = run(request)
            response = {'ok': True, 'result': result}
        except task_control.InstallCancelled as error:
            response = {'ok': False, 'cancelled': True, 'error': str(error)}
        except Exception as error:
            response = {'ok': False, 'error': str(error)}
        PROTOCOL.write(json.dumps(response, ensure_ascii=False) + '\n')
        PROTOCOL.flush()


if __name__ == '__main__':
    main()

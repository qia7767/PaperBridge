"""Adapter contracts without downloading weights or importing PyTorch."""
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import types
import unittest
from unittest.mock import patch
import contextlib

SOURCE = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location('paddleocr_adapter', SOURCE / 'paddleocr_vl.py')
worker = importlib.util.module_from_spec(spec)
spec.loader.exec_module(worker)
sys.path.insert(0, str(SOURCE))


class PaddleContracts(unittest.TestCase):
    def tearDown(self):
        worker._model = worker._processor = worker._device = None
        worker._prepared = False

    def test_preload_runs_bounded_vision_inference_once_without_returning_sample_text(self):
        seen = []
        def infer(image, limit):
            seen.append((image.size, limit))
            return 'synthetic text must not reach the user'
        with patch.object(worker, 'load'), patch.object(worker, 'infer', side_effect=infer):
            self.assertEqual(worker.run({'action': 'warmup', 'device': 'cpu'}), {'ok': True})
            self.assertEqual(worker.run({'action': 'warmup', 'device': 'cpu'}), {'ok': True})
        self.assertEqual(seen, [((224, 112), 2)])

    def test_failed_preheat_is_not_reported_ready_and_can_be_retried(self):
        with patch.object(worker, 'load'), patch.object(worker, 'infer', side_effect=RuntimeError('failed')):
            with self.assertRaisesRegex(RuntimeError, 'failed'):
                worker.warmup('cpu')
            self.assertFalse(worker._prepared)
        with patch.object(worker, 'load'), patch.object(worker, 'infer', return_value='A') as infer:
            self.assertEqual(worker.warmup('cpu'), {'ok': True})
            infer.assert_called_once()

    def test_cuda_preheat_waits_for_gpu_completion(self):
        events = []
        torch = types.SimpleNamespace(cuda=types.SimpleNamespace(synchronize=lambda: events.append('synchronize')))
        with patch.object(worker, 'load'), patch.object(worker, 'infer', side_effect=lambda *args: events.append('infer')), patch.dict(sys.modules, {'torch': torch}):
            self.assertEqual(worker.warmup('cuda'), {'ok': True})
        self.assertEqual(events, ['infer', 'synchronize'])

    def test_weight_download_is_independent_of_selected_gguf_device(self):
        for device in ('cpu', 'cuda', 'Vulkan0', 'Vulkan1'):
            with self.subTest(device=device), patch.dict('os.environ', {'PAPERBRIDGE_PADDLE_DEVICE': device}), \
                    patch.object(worker, 'install_model', return_value={'ok': True}) as install, \
                    patch.dict(sys.modules, {'torch': None}):
                self.assertEqual(worker.run({'action': 'install_model'}), {'ok': True})
                install.assert_called_once_with()
        with self.assertRaisesRegex(ValueError, '设备无效'):
            worker.run({'action': 'warmup', 'device': 'Vulkan0'})

    def test_missing_model_never_downloads_or_imports_torch(self):
        with tempfile.TemporaryDirectory() as folder, patch.dict(sys.modules, {'torch': None}):
            worker.ROOT = Path(folder)
            with self.assertRaisesRegex(RuntimeError, 'PaddleOCR-VL-1.8'):
                worker.load('cpu')
            self.assertEqual(list(Path(folder).iterdir()), [])

    def test_install_is_revision_pinned_and_marker_is_last(self):
        import downloads
        files = [{'name': 'config.json', 'size': 2, 'sha256': 'a' * 64},
                 {'name': 'model.safetensors', 'size': 2, 'sha256': 'b' * 64}]
        manifest = {'repository': 'PaddlePaddle/PaddleOCR-VL-1.8', 'revision': 'c' * 40, 'files': files}
        calls = []
        with tempfile.TemporaryDirectory() as folder:
            worker.ROOT = Path(folder)
            def fetch(url, target, sha, progress):
                self.assertFalse((worker.model_dir() / '.ready.json').exists())
                calls.append((url, sha))
                target.write_bytes(b'{}')
            with patch.object(worker, 'manifest', return_value=manifest), patch.object(downloads, 'fetch', side_effect=fetch):
                worker.install_model()
            marker = json.loads((worker.model_dir() / '.ready.json').read_text())
            self.assertEqual(marker['revision'], 'c' * 40)
            self.assertEqual(len(calls), 2)
            self.assertTrue(all('/resolve/' + 'c' * 40 + '/' in u for u, _ in calls))

    def test_failed_download_does_not_enable_partial_model(self):
        import downloads
        with tempfile.TemporaryDirectory() as folder:
            worker.ROOT = Path(folder)
            with patch.object(downloads, 'fetch', side_effect=RuntimeError('interrupted')):
                with self.assertRaisesRegex(RuntimeError, 'interrupted'):
                    worker.install_model()
            self.assertFalse((worker.model_dir() / '.ready.json').exists())

    def test_decode_uses_only_generated_tokens_and_bounds_image_and_generation(self):
        from PIL import Image
        class Input(dict):
            def to(self, device): return self
        class Tokens:
            shape = (1, 9)
        class Output:
            def __getitem__(self, key):
                self_key = key
                self.assertion = self_key
                return self
            def tolist(self): return [123, 456]
        output = Output()
        processor = types.SimpleNamespace(image_processor=types.SimpleNamespace(size={'shortest_edge': 3136}))
        seen = {}
        def apply(messages, **kwargs):
            seen.update(kwargs)
            self.assertEqual(messages[0]['content'][1]['text'], 'OCR:')
            return Input(input_ids=Tokens())
        processor.apply_chat_template = apply
        processor.decode = lambda ids, **kwargs: '  核物理 research  '
        def generate(**kwargs):
            self.assertEqual(kwargs['max_new_tokens'], 2048)
            self.assertTrue(kwargs['use_cache'])
            return output
        worker._model = types.SimpleNamespace(device='cuda', generate=generate)
        worker._processor = processor
        worker._device = 'cuda'
        torch = types.SimpleNamespace(inference_mode=contextlib.nullcontext,
                                     cuda=types.SimpleNamespace(OutOfMemoryError=type('OOM', (Exception,), {})))
        with tempfile.TemporaryDirectory() as folder, patch.dict(sys.modules, {'torch': torch}):
            path = Path(folder) / 'fixture.png'
            Image.new('RGB', (120, 40)).save(path)
            result = worker.run({'action': 'ocr', 'path': str(path), 'device': 'cpu'})
        self.assertEqual(result, {'text': '核物理 research', 'items': []})
        self.assertEqual(output.assertion, (0, slice(9, None)))
        self.assertEqual(seen['processor_kwargs']['images_kwargs']['size']['longest_edge'], 401408)
        self.assertEqual(worker._device, 'cuda')  # Pending configuration cannot change a resident model.


if __name__ == '__main__':
    unittest.main()

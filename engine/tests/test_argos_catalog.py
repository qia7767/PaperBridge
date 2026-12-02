"""Catalog browsing must not trigger upstream's recursive network fallback."""
import importlib.util
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch


class ArgosCatalogTests(unittest.TestCase):
    def test_missing_index_stays_offline_and_existing_index_is_read(self):
        with tempfile.TemporaryDirectory() as temp:
            path = Path(__file__).resolve().parents[1] / 'runtime.py'
            spec = importlib.util.spec_from_file_location('runtime_catalog_fixture', path)
            runtime = importlib.util.module_from_spec(spec)
            with patch.object(sys, 'argv', ['runtime.py', '--root', temp]), patch.dict('os.environ'):
                spec.loader.exec_module(runtime)
            index = Path(temp) / 'index.json'
            settings = SimpleNamespace(local_package_index=index)
            package = Mock()
            package.get_available_packages.return_value = ['cached package']
            with patch.dict(sys.modules, {'argostranslate': SimpleNamespace(settings=settings)}):
                self.assertEqual(runtime.available_argos(package), [])
                package.get_available_packages.assert_not_called()
                index.write_text('[]', encoding='utf8')
                self.assertEqual(runtime.available_argos(package), ['cached package'])
                package.get_available_packages.assert_called_once_with()


if __name__ == '__main__':
    unittest.main()

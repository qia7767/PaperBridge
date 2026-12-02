# Public runtime: licenses and corresponding sources

The Standard ZIP includes RapidOCR and PDF/DOCX processing, but no HY-MT weights,
llama.cpp backend, personal settings, history, API credentials or download cache.
The Core ZIP omits this Python runtime. Both require Windows x64 and WebView2.

PaperBridge's original GPLv3 license is preserved. PyMuPDF/MuPDF, Layout and
PyMuPDF4LLM portions use AGPLv3; GPLv3 section 13 permits their combination.
Their full license is in `engine/LICENSE-AGPL-3.0.txt`. Other components retain
their own terms; a directory or ZIP does not relicense every component as AGPL.

## Materials supplied with the release

- Application source ZIP and the public Git tag, including runtime scripts,
  pinned environment, build recipe and tests.
- Exact Rust normal/build dependency sources and original notices.
- Runtime source ZIP: upstream source archives, their URLs and SHA-256 values,
  the exact MuPDF/Layout/4LLM revisions, CTranslate2 CPU backend sources and
  submodules, CPython, GEOS, OpenSSL, and Python package source distributions.
- `licenses/runtime/`: package inventory, original copyright/license files,
  native-library provenance, source manifest, file hashes and runtime test receipt.
- `SOURCES.txt` in each binary ZIP names its matching source assets. Keep the
  sources and notices available when redistributing the matching binaries.

The release uses CPython 3.12.2, PyInstaller 6.22.3, PyMuPDF 2.2 / MuPDF 1.28.6,
GEOS 3.14.1, and OpenSSL 3.0.13. Exact Python versions are pinned in
`engine/runtime-lock.txt`; the distributed notice inventory is authoritative for
files actually included. PyMuPDF Layout revision is
`6f009fbf65901119893c25c45632d067d0eb9a89`; PyMuPDF4LLM revision is
`5f481eb8c89919ed83c23de0989cca0661a8055d`.

RapidOCR 1.4.4's detection, recognition and orientation models were compared
byte-for-byte with the original upstream wheel. Layout resources were compared
with their exact upstream source revision. Their provenance and licenses are
retained. Optional later model/engine downloads have their own licenses.

## Rebuild on Windows x64

Install CPython 3.12.2, Visual Studio 2022 C++ build tools, Windows SDK and CMake
3.24 or newer. Create a clean virtual environment. Install the pinned packages
with `--no-deps` to avoid optional training, sentence-splitting or GPU packages:

```powershell
python -m venv engine/.venv
engine/.venv/Scripts/python.exe -m pip install --no-deps -r engine/runtime-lock.txt
engine/.venv/Scripts/python.exe -m pip install --no-deps pybind11==3.0.1 wheel==0.45.1
```

For the public runtime, replace the upstream CTranslate2 wheel with the CPU
build below. This avoids its Intel proprietary OpenMP redistributable and unused
CUDA/cuDNN dependencies. HY-MT's optional GPU backends remain separate downloads.
Extract CTranslate2 4.9.1 and its exact `spdlog`, `cpu_features`, `ruy` and Ruy's
`cpuinfo` submodules from the source ZIP to their recorded directories. All
revision IDs and archive hashes are in `source-manifest.json`.

```powershell
./engine/build_ct2_cpu.ps1 -Source path/to/CTranslate2-4.9.1 -BuildRoot path/to/ct2-build -Python (Resolve-Path engine/.venv/Scripts/python.exe)
engine/.venv/Scripts/python.exe -m pip install --no-deps --force-reinstall path/to/ct2-build/wheels/ctranslate2-4.9.1-cp312-cp312-win_amd64.whl
engine/.venv/Scripts/python.exe -m PyInstaller --noconfirm engine/PaperBridge-runtime.spec --distpath engine/dist --workpath engine/build
engine/.venv/Scripts/python.exe tests/runtime_smoke.py --runtime engine/dist/PaperBridge-runtime --out runtime-smoke.json
```

The CPU build uses Ruy and disables MKL, DNNL, OpenMP and CUDA; UTF-8 compiler
encoding preserves tokenizer markers. `engine/runtime-policy.json` also removes
unused CUDA/cuDNN and OpenCV's optional FFmpeg video plugin from the collected
runtime. Preserve notices for native dependencies included by package wheels.

For PyMuPDF source rebuilds, use the supplied 2.2 source archive and its upstream
build instructions, MuPDF 1.28.6 source including bundled third-party libraries,
SWIG 4.5.1, and the Layout/4LLM revisions above. The original upstream build
scripts are included; prebuilt wheel checksums are retained in the manifest.
ONNX Runtime's permissively licensed native CPU library uses the upstream wheel;
its original notices, Python sources and upstream source/build reference are
provided. Runtime source archives are not a claim of bit-for-bit reproducibility.

The smoke test uses owned synthetic documents/images in a temporary directory,
blocks HTTP, and loads only the small OCR models. It never operates the desktop
or loads a large translation model. The public app disables the development
command interface. These unsigned candidates still need hardware acceptance
for GPU, screen capture, multi-monitor/DPI and games.

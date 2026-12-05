# Third-party components and models

Source code, application binaries, inference runtimes and model weights are
separate distribution units. Keep the notices for everything actually shipped.

| Component | License / source |
| --- | --- |
| ClicknTranslate reference and adaptations | GPL-3.0; https://github.com/jabrailkhalil/clickntranslate |
| flag-icons artwork | MIT; `web/flags/LICENSE` |
| Tauri, XCap, arboard, Enigo, reqwest and other Rust dependencies | Individual licenses recorded by the exact versions in `src-tauri/Cargo.lock`; generate and retain a dependency report before public binary distribution |
| PaddleOCR-VL-1.8 GGUF quantizations (optional) | Apache-2.0 declared by the converter; third-party provenance, pinned files and shared projector: https://huggingface.co/prithivMLmods/PaddleOCR-VL-1.8-GGUF |
| PaddleOCR-VL-1.8 weights (optional download) | Apache-2.0, official declaration: https://huggingface.co/PaddlePaddle/PaddleOCR-VL-1.8; separate Transformers / PyTorch environment, see [integration notes](PADDLEOCR-VL.md) |
| Transformers / PyTorch (optional downloads) | Apache-2.0 / BSD-style plus bundled component notices; retain installed licenses. CUDA distributions have additional NVIDIA terms. |
| RapidOCR | Apache-2.0; https://github.com/RapidAI/RapidOCR |
| RapidOCR model files | Keep model provenance and notices: https://github.com/RapidAI/RapidOCR/blob/main/python/MODEL_LICENSES.md |
| ONNX Runtime | MIT; https://github.com/microsoft/onnxruntime |
| Argos Translate | MIT / CC0 options in upstream; retain the license shipped with the installed version: https://github.com/argosopentech/argos-translate |
| CTranslate2 | MIT; https://github.com/OpenNMT/CTranslate2 |
| SentencePiece | Apache-2.0; https://github.com/google/sentencepiece |
| NumPy | BSD-3-Clause and bundled component notices; retain the complete installed license directory |
| Pillow | MIT-CMU plus bundled component notices |
| python-docx | MIT |
| ReportLab | BSD-style; retain its LICENSE |
| PyMuPDF / MuPDF | AGPL-3.0 or a separately purchased commercial license; https://pymupdf.readthedocs.io/en/latest/about.html#license-and-copyright |
| Python | PSF license plus included component notices; https://docs.python.org/3/license.html |
| PyInstaller | GPL with bootloader exception; https://pyinstaller.org/en/stable/license.html |
| llama.cpp CPU / Vulkan backends (optional downloads) | MIT plus backend / bundled library notices; https://github.com/ggml-org/llama.cpp |
| HY-MT1.5 weights (optional downloads) | Tencent HY Community License; https://huggingface.co/tencent/HY-MT1.5-7B-GGUF/blob/main/License.txt |

## Runtime packaging

The current PDF implementation imports PyMuPDF. Do not describe the standard
runtime as entirely MIT, BSD or Apache licensed. If distributing it under AGPL,
retain its license and provide the applicable corresponding source and build
information for the precise distributed versions. A commercial license is a
separate option, not an entitlement granted by PaperBridge.

`scripts/runtime_inventory.py` reads a PyInstaller build's module list and the
build environment's package metadata, copies available license files, and reports
unresolved modules / notices. Its result is an inventory for review, not a legal
clearance. The Standard release includes the reviewed inventory, original notices, native
library provenance and source manifest. Its corresponding source archives are
provided in the same Release; see [runtime build instructions](RUNTIME_BUILD.md).
The Core archive avoids redistributing these Python components.

## Model packaging

HY-MT1.5 weights are not covered by PaperBridge's GPL license. Their community
license includes territorial and use restrictions; in particular, the linked
license excludes the European Union, United Kingdom and South Korea. Keep links
to the official terms at the model download entry point. Do not put weights into
Git, silently relicense them, or assume a public model download permits unrestricted
redistribution. FP8 / GPTQ variants remain incompatible with the current GGUF
backend and are labelled accordingly in the UI.

Optional Tesseract, EasyOCR, Windows components, GPU driver libraries, Argos
packages and other installed models have additional notices. Personal engines,
drivers and downloaded packages must not be copied into a default public ZIP.

The local Hy-MT3 catalogue (not in v0.1.0-rc.1) uses the official Apache-2.0
model repositories and preserves their `LICENSE.txt` filenames. These weights
remain separate downloads. Do not apply the HY-MT1.5 community terms to Hy-MT3.

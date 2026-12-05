# PaddleOCR-VL-1.8 (optional)

PaperBridge supports the official **PaddleOCR-VL-1.8 / 0.9B** recognition model as
an optional local OCR engine. It reads a screenshot or image with the model's
`OCR:` task. It does **not** include the PP-DocLayoutV4 page-layout pipeline and
does not claim that pipeline's document-parsing benchmark scores.

## Installation

1. Open **Settings → Model management → OCR → PaddleOCR-VL-1.8**.
2. Install **CPU inference engine** or **GPU inference engine**, then the
   **PaddleOCR-VL-1.8 · 0.9B** model. The model download is about 1.93 GB including
   tokenization files. PyTorch and its optional CUDA libraries require additional
   disk space and are installed separately from the Standard runtime.
3. Choose CPU or NVIDIA GPU in the same panel, then select **PaddleOCR-VL-1.8**
   under **Translation & OCR** or in a popup's OCR selector.

The Windows x64 installer uses an available Python 3.11+ interpreter (system
Python or the existing EasyOCR interpreter) only to bootstrap its own portable
Python 3.12.10 environment. If no interpreter is available, install Python first.
Existing system Python and RapidOCR/EasyOCR environments are not modified.
An existing environment with Transformers 5.25.0 and a matching PyTorch can also
be selected with **Select existing Python executable** and checked in the panel.
Automatic environment installation is currently Windows x64 only. Other systems
can select an existing compatible Python environment.

CPU and CUDA environments are independent. CUDA uses PyTorch 2.10.0 / CUDA 12.8
and requires a compatible NVIDIA driver. Merely browsing the panel or selecting
an engine does not download or load a model. Files are pinned to an upstream
revision and SHA-256 checked. Inference uses local files with remote code disabled.

## Consumer hardware

The official A100 80 GB specification describes its Docker test environment and
throughput benchmark, not a stated minimum for all inference paths. The official
Transformers example includes CPU and CUDA execution. BF16 weights occupy about
1.92 GB on disk; total runtime memory also includes image activations, caches and
framework allocations. CPU uses FP32 and needs more system RAM.

An RTX 4060 Laptop 8 GB is a reasonable candidate for single-image recognition,
but this integration has no measured guarantee of GPU memory or speed on that
hardware. Concurrent HY-MT 7B inference can consume the remaining VRAM. Use a
smaller translation model, CPU for one engine, or release the other GPU model.
This worker serializes requests, limits input image area to 401,408 pixels and
generates at most 2,048 tokens. Prefer RapidOCR for low-latency live text; use this
engine for more difficult screenshots. Full-page documents may require a larger
input budget and the official layout pipeline.

The selected OCR release policy applies to this engine, including automatic idle
timeouts and release after related popups close. Explicit manual loads and startup
preloads remain pinned until released. A device change applies after releasing
the resident model.

## Provenance

- [Official model and usage](https://huggingface.co/PaddlePaddle/PaddleOCR-VL-1.8)
- [Official inference and hardware support](https://www.paddleocr.ai/latest/en/version3.x/pipeline_usage/PaddleOCR-VL.html)
- Revision: `ca6cbfe01cd8f7a226fdc4d0fcfed35f81695e0f`
- Model license: Apache-2.0, as declared by the official model card.
- Optional PyTorch: BSD-style and bundled component notices; Transformers:
  Apache-2.0; NVIDIA CUDA components have their own distribution terms.

Weights, optional Python environments and CUDA libraries are not bundled in the
base application. Retain their installed notices if redistributing an environment.

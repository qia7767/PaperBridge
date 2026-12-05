# PaddleOCR-VL-1.8 (optional)

PaperBridge supports the official **PaddleOCR-VL-1.8 / 0.9B** recognition model as
an optional local OCR engine. It reads a screenshot or image with the model's
`OCR:` task. It does **not** include the PP-DocLayoutV4 page-layout pipeline and
does not claim that pipeline's document-parsing benchmark scores.

## Quantized GGUF models

The model panel now uses the same model / device / CPU-thread layout as HY-MT.
It includes the original BF16 Transformers model and 18 pinned GGUF variants
from [prithivMLmods](https://huggingface.co/prithivMLmods/PaddleOCR-VL-1.8-GGUF),
including IQ3, IQ4, Q3, Q4, Q5, Q6 and Q8 formats. These are third-party conversions;
the official base model remains PaddlePaddle/PaddleOCR-VL-1.8.

GGUF models use their own llama.cpp b9048 CPU / Vulkan engines, without PyTorch
or CUDA dependencies. Each download also installs the pinned official chat template and a matching shared vision
projector (about 882 MB) if needed. Listed sizes include this shared component;
installing another quantization reuses it. BF16 / GGUF model and device choices
are saved independently from the HY-MT engines. Pending choices apply after
releasing the resident OCR model.

## Installation

1. Open **Settings → Model management → OCR → PaddleOCR-VL-1.8**.
2. For GGUF, install its CPU or Vulkan inference engine and the desired model.
   For the original BF16 model, install its CPU or CUDA environment, then the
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

## Verified local paths

On 2026-12-06, the pinned Q4_K_M GGUF and shared projector passed actual
synthetic screenshot OCR with both the CPU backend and Vulkan on an RTX 4060
Laptop GPU (8 GB). The fixture also verified repeat recognition, preservation
of the resident model while a different model was selected, and automatic
release after its last popup closed. This is a smoke test, not a document
accuracy or throughput benchmark. The original BF16 Transformers model has
separate environment / processor validation; its full GPU inference is unmeasured.

## Consumer hardware

The official A100 80 GB specification describes its Docker test environment and
throughput benchmark, not a stated minimum for all inference paths. The official
Transformers example includes CPU and CUDA execution. BF16 weights occupy about
1.92 GB on disk; total runtime memory also includes image activations, caches and
framework allocations. CPU uses FP32 and needs more system RAM.

An RTX 4060 Laptop 8 GB is a reasonable candidate for single-image recognition,
and the Q4_K_M path passed the local smoke test above. Other precisions and
larger images still need their own memory and speed measurements. Concurrent HY-MT 7B inference can consume the remaining VRAM. Use a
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

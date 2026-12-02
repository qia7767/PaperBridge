# HY-MT local models and compute devices

Model Management lists engines first, followed by models or OCR languages.
Select engine and model rows and use **Install selected**. Engine installation
and language/model downloads are separate operations, executed in that order.
RapidOCR is bundled with the application; its engine and components are shown
as bundled, read-only rows. Tesseract and EasyOCR retain their existing-program
selection and verification actions. They cannot delete external engine files.

HY-MT uses the official Tencent GGUF releases:

| Model | Quantization | Download size |
| --- | --- | --- |
| HY-MT1.5-1.8B | Q4_K_M | 1.06 GiB |
| HY-MT1.5-1.8B | Q6_K | 1.37 GiB |
| HY-MT1.5-1.8B | Q8_0 | 1.78 GiB |
| HY-MT1.5-7B | Q4_K_M | 4.31 GiB |
| HY-MT1.5-7B | Q6_K | 5.74 GiB |
| HY-MT1.5-7B | Q8_0 | 7.43 GiB |

Sources: [official 1.8B GGUF](https://huggingface.co/tencent/HY-MT1.5-1.8B-GGUF),
[official 7B GGUF](https://huggingface.co/tencent/HY-MT1.5-7B-GGUF).
Repository revisions, filenames, exact sizes and SHA256 values are pinned in
`src-tauri/src/hymt_catalog.json`; the installer verifies SHA256 before activation.
FP8 and GPTQ-Int4 use different backends. Their catalogue rows are marked
unsupported and cannot be selected for installation in this version.

The existing CPU backend and default 1.8B Q4_K_M file remain in
`translators/hymt/`. Other GGUF files use their official filenames in that folder.
The optional Vulkan engine installs separately into
`translators/hymt/engines/vulkan/`, using the official llama.cpp b9048 Windows x64
archive and its published SHA256. It does not replace the CPU binaries.

Select an installed model, compute device and CPU thread count in either
Settings → Translation & OCR or Model Management → Translation → HY-MT1.5.
CPU is the default and uses system scheduling across available processors.
There is no per-socket CPU affinity selector. A thread count of 0 leaves thread
selection to llama.cpp. GPU devices come from the installed engine's
`--list-devices` output, rather than from a generic Windows graphics inventory.
Selecting one GPU passes its exact device ID and disables multi-GPU splitting.
CPU mode explicitly uses `--device none -ngl 0`.

The model cache key includes the selected quantization and device settings.
Browsing model/device settings only changes the pending selection. The resident
model is preserved until the user explicitly releases it; loading a different
model requires an explicit load action. A missing model, engine or
GPU produces an error instead of silently using another model or CPU.
Installing an unused backend does not stop the currently loaded backend.

Model weights are shared between CPU and GPU execution. GPU memory also needs
space for context and working buffers; the download size alone does not establish
whether a model fits. Other translation/OCR engines keep their current CPU
runtime packages in this version. Automatic engine installation supports Windows
x64; other systems require matching native llama.cpp binaries and native testing.

Validation on this workstation used isolated data directories and synthetic
text: CPU-only execution, NVIDIA RTX 4060 Vulkan execution, resident GPU
translation in both directions, and the frozen runtime's GPU archive extraction.
Both NVIDIA and Intel Vulkan devices were enumerated. Intel inference and every
7B/quantization combination have not been tested. The main application was not
restarted or changed during these checks.


2026-11-30 loading update: load/cancel/release and heavy filesystem commands run
on the blocking worker pool. Health readiness no longer sends a dummy translation.
Inference children run below normal process priority on Windows. Automatic CPU
threading uses up to four threads in CPU mode and two auxiliary threads in GPU
mode, including prompt processing; an explicit thread setting is preserved.
State polling never waits for a busy child-process lock. Main-window geometry
writes are debounced in a background worker. Real 7B GPU loading was not repeated
in this update; progress, cancellation and navigation were exercised with held
background requests and native process-handle contention tests.

## Local Hy-MT3 integration (not part of v0.1.0-rc.1)

The local development catalogue also includes the official Hy-MT3 GGUF files:

| Model | Quantization | Size |
| --- | --- | --- |
| Hy-MT3-1.8B | Q4_K_M / Q8_0 | 1.26 / 1.78 GiB |
| Hy-MT3-7B | IQ2 / Q4_K_M / Q8_0 | 3.60 / 4.79 / 8.13 GiB |
| Hy-MT3-30B-A3B | IQ2 / Q4_K_M / Q8_0 | 12.19 / 18.16 / 30.54 GiB |

The 1.8B and 7B GGUF headers use `hunyuan-dense`, present in the pinned b9048
backend. Their install entries reuse the existing background download,
pause/resume and SHA-256 verification. The 30B-A3B headers use `hy_v3`, absent
from b9048; these rows are disabled before download or loading. FP8 remains a
different backend format and is labelled incompatible. Activating only 3B MoE
parameters does not reduce 30B weight storage to a 3B model's footprint.

Hy-MT3 uses its own instruction and sampling settings: full language names,
only a user message, temperature 0.7, top-p 0.6, top-k 20, repeat penalty 1.05,
and the model's Jinja template. Context and preferred terms remain reference
material. The existing 1.5 defaults and selected/resident model are preserved.
Browsing the catalogue still does not load anything.

Hy-MT3 model repositories carry Apache-2.0, distinct from the HY-MT1.5 community
license. Exact revisions, original filename case and SHA-256 values are pinned
in `src-tauri/src/hymt_catalog.json`. Only metadata/header reads and backend
capability checks were performed for this local integration, not full model
inference or large-model downloads.

Sources: [official collection](https://huggingface.co/collections/tencent/hy-mt3),
[1.8B GGUF](https://huggingface.co/tencent/Hy-MT3-1.8B-GGUF),
[7B GGUF](https://huggingface.co/tencent/Hy-MT3-7B-GGUF),
[30B-A3B GGUF](https://huggingface.co/tencent/Hy-MT3-30B-A3B-GGUF).


### Independent generation profiles

Model Management presents **HY-MT1.5**, **HY-MT3**, then **Argos** as separate
engine tabs. The same names appear in text, OCR translation, live translation
and document engine selectors. Existing `hymt` settings and files are preserved.
HY-MT3 has its own `hymt3_model_id`, `hymt3_device`, `hymt3_cpu_threads` and
`hymt3_preload` settings. Its GGUF files and CPU engine go in `translators/hymt3/`;
its Vulkan engine goes in `translators/hymt3/engines/vulkan/`.

Each generation owns its process, load/cancel state and active selection.
Changing a pending selection never loads or releases a model. Installing or
removing a HY-MT3 backend cannot cancel a HY-MT1.5 process. Both currently use
the pinned b9048 release, installed separately; newer MoE architecture support
will be enabled only after a compatible backend is integrated and validated.
The local HY-MT3 changes have not been tested with full-weight inference yet.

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
Settings → Translation & OCR or Model Management → Translation → HY-MT.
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

<p align="center">
  <img src="images/logo.png" width="112" height="112" alt="PaperBridge 研译 Logo">
</p>
<h1 align="center">研译 · PaperBridge</h1>

<p align="center"><strong>Research beyond language barriers.</strong><br>让研究跨越语言。</p>
<p align="center">
  <a href="https://github.com/qia7767/PaperBridge/releases/latest"><img src="https://img.shields.io/github/v/release/qia7767/PaperBridge?label=release&amp;color=2563eb" alt="Latest stable release"></a>
  <img src="https://img.shields.io/badge/Windows-x64-2563eb" alt="Windows x64">
  <a href="../LICENSE"><img src="https://img.shields.io/badge/Source-GPL--3.0-5267b8" alt="Source license: GPL-3.0"></a>
</p>
<p align="center"><a href="../README.md">简体中文</a> · <a href="README.en.md"><strong>English</strong></a> · <a href="README.zh-Hant.md">繁體中文</a> · <a href="README.ja.md">日本語</a></p>
<p align="center">
  <a href="https://github.com/qia7767/PaperBridge/releases/latest"><strong>Download</strong></a> ·
  <a href="RELEASE_NOTES.md">Release notes</a> ·
  <a href="https://github.com/qia7767/PaperBridge/issues">Feedback</a>
</p>

PaperBridge brings text translation, screenshot OCR, live screen regions and specialist terminology into one desktop reading workflow. The interface is available in Simplified Chinese, Traditional Chinese, English and Japanese.

Local translation powered primarily by **HY-MT**.

![PaperBridge translating English into Chinese with HY-MT3 on GPU; capture, OCR, full-screen and live-translation shortcuts below](images/app-main.png)

## Contents

- [Download and install](#download-and-install)
- [Getting started](#getting-started)
- [Features](#features)
- [Supported platforms](#supported-platforms)
- [Build from source](#build-from-source)
- [FAQ](#faq)
- [License and acknowledgements](#license-and-acknowledgements)

## Download and install

**Start with the [Standard portable archive](https://github.com/qia7767/PaperBridge/releases/download/v0.3.2/PaperBridge-0.3.2-windows-x64-Standard.zip)**, or browse the [latest release](https://github.com/qia7767/PaperBridge/releases/latest) and [release notes](RELEASE_NOTES.md).

| Package | Contents | Intended use |
| --- | --- | --- |
| **Standard · Windows x64** | Desktop app, RapidOCR and PDF/DOCX runtime | Most users, including screenshot OCR and document processing |
| **Core · Windows x64** | Desktop app without that Python runtime | Online/API text translation, or an existing matching runtime |

1. Extract the entire ZIP into a writable folder and run `PaperBridge.exe`.
2. Microsoft Edge **WebView2 Runtime** is required.
3. For local translation, install a model and its inference engine in **Settings → Model management**, then select the model and device in **Translation & OCR**.

Neither archive includes large translation weights, optional HY-MT/PaddleOCR inference engines, personal settings or termbases. Core is not a complete offline bundle; a matching runtime belongs in `runtime/` beside the executable. See [release and installation details](RELEASING.md).

## Getting started

Type or paste text, choose a language pair and translate. The main screen also opens screenshot translation, OCR, full-screen translation and live regions. PDF/DOCX translation uses the document workspace.

| Action | Default shortcut |
| --- | --- |
| Screenshot translation | `Ctrl+Alt+T` |
| Translate selected text | `Ctrl+Alt+Q` |
| Select a live translation region | `Ctrl+Alt+G` |
| Run the focused popup's current task | `Ctrl+Enter` |
| Capture, recognize and translate a live region globally | `Ctrl+Alt+Enter` |
| Change text scale in the focused popup | `Ctrl+Mouse wheel` |

Global shortcuts are configurable. Live capture can target the last-used popup or all live popups. With position memory enabled, each popup type restores the size, position and options of the last closed window of that type.

Portable data stays beside the application. Installed local engines can work offline; online services receive the content you send to them. API keys use the operating system credential store. See [Privacy](PRIVACY.md).

## Features

### Read and translate in a compact popup

Translate text, selections, screenshots and pasted images. Termbases keep specialist vocabulary consistent; confirmed translations can become translation memory. Optional recent context stays within each popup and resets on retranslation or closure.

Immersive mode hides the regular toolbar to give the original and translation more reading space.

![A real immersive popup with English source and Chinese translation side by side](images/popup-immersive.png)

### Monitor multiple screen regions

Select a region and run OCR and translation on demand, or at a chosen interval. Reuse one popup when selecting another region, or keep several independent regions. Recognition outlines can be shown, moved and resized.

![Live translation with the selected screen region above the source and translation popup](images/live-translation.png)

For game dialogue, select the dialogue region and read the translation in a separate immersive popup.

![Live game-dialogue translation with the dialogue region selected below and an immersive translation popup in the upper-right corner](images/live-translation-game.png)

Transparent popup styles keep the game visible behind the source and translation, with sentence highlighting for comparison.

![A transparent translation popup over a game, showing Chinese and Japanese text, sentence highlights and the selected dialogue region below](images/live-translation-transparent.png)

### Install local models as needed

HY-MT1.5 and HY-MT3 have separate model management, with CPU/GPU selection and CPU threads. Lists support search, installation-status filters, pause/resume and SHA-256 verification. Browsing does not load large models.

OCR options include RapidOCR, Tesseract, EasyOCR, Windows OCR and optional PaddleOCR-VL-1.8. Its GGUF and original BF16/Safetensors variants use different backends; see [PaddleOCR setup](PADDLEOCR-VL.md). Argos, online translation services and custom API presets are also supported.

![HY-MT3 model management with quantizations, device selection, CPU threads and component status](images/model-manager-hymt3.png)

See [Models and devices](../HYMT-MODELS.md). Model compatibility and engine requirements follow the actual catalogue; GPU inference also needs sufficient free VRAM.

### Style each popup independently

Translation, OCR and live popups have independent toolbar and style presets. Customize immersive mode, fonts, text/background/border colors and opacity, scrollbars, window shadows and per-style sentence highlighting. Preview width changes only the settings preview.

![Popup styling with a live preview, named presets, sentence highlighting and font and color controls](images/popup-style-settings.png)

See [Termbases and translation memory](../TERMINOLOGY.md) for the terminology workflow.

## Supported platforms

The released and validated platform is **Windows x64**. The desktop app uses Tauri and Rust, with a separate OCR/document runtime. Optional model backends have their own hardware requirements. See [portability status](../PORTABILITY.md) for other systems.

## Build from source

Prepare Rust, Visual Studio C++ build tools, the Windows SDK, WebView2 and Python 3.11+. From the repository root:

```powershell
python scripts/build_locales.py
python scripts/build_toolbar_defaults.py
python scripts/build_settings_windows.py
cargo build --release --locked --manifest-path src-tauri/Cargo.toml
```

See [Build and checks](../BUILD.md) for the independent OCR/document runtime, dependencies and validation, and [runtime build instructions](RUNTIME_BUILD.md) for corresponding sources. Do not enable `test-harness` in public builds.

## FAQ

**Why are model selectors empty on a new computer?**

They show installed models. Install the desired model and engine in Model management first. A fresh installation also starts with an empty termbase folder.

**Can model downloads use a proxy?**

Yes. The downloader reads Windows system proxy settings and launch-time `HTTP_PROXY`/`HTTPS_PROXY` variables. Fully exit PaperBridge from the tray and restart after enabling a proxy. Use the proxy's HTTP/mixed port; there is currently no separate in-app proxy editor.

**Does every translation reload the model?**

Choose a policy under **Translation & OCR → Automatically release model**. On-demand models follow this policy. Manually loaded and startup-preloaded models remain resident until explicitly released or the app exits.

## License and acknowledgements

Some features were inspired by [ClicknTranslate](https://github.com/jabrailkhalil/clickntranslate). PaperBridge source is provided under [GPL-3.0](../LICENSE). Model weights and third-party components retain their own licenses.

The Standard runtime includes PyMuPDF/MuPDF portions under AGPL-3.0. Releases provide corresponding sources, notices and SHA-256 checksums. See [NOTICE](../NOTICE.md), [third-party notices](THIRD_PARTY_NOTICES.md) and [runtime licensing and build instructions](RUNTIME_BUILD.md).

Maintainer: [qia7767](https://github.com/qia7767/). Share problems and suggestions in [Issues](https://github.com/qia7767/PaperBridge/issues).

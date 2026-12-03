<p align="center"><img src="images/logo.png" width="104" height="104" alt="PaperBridge Logo"></p>
<h1 align="center">PaperBridge · Research beyond language barriers</h1>
<p align="center"><strong>让研究跨越语言。</strong><br>A desktop translation workspace for reading, screen capture and specialist terminology.</p>
<p align="center">Local translation powered primarily by <strong>HY-MT1.5</strong>.<br>Official 1.8B / 7B GGUF models are downloaded separately.</p>
<p align="center"><a href="../README.md">简体中文</a> · <a href="README.en.md"><strong>English</strong></a> · <a href="README.zh-Hant.md">繁體中文</a> · <a href="README.ja.md">日本語</a></p>
<p align="center"><a href="https://github.com/qia7767/PaperBridge/releases"><strong>Download · 下载 · 下載 · ダウンロード</strong></a> · <a href="RELEASE_NOTES.md">Release notes</a> · <a href="https://github.com/qia7767/PaperBridge/issues">Feedback</a></p>

![PaperBridge feature overview: translation, OCR, live regions, terminology and memory](images/overview.svg)

## Features

- Translate text, screenshots, selected text and pasted images; extract text with OCR.
- Live translation of a selected screen region, on demand or at a configurable interval.
- Local HY-MT GGUF and Argos engines, online services and custom API presets.
- Termbases, saved translation memory and optional recent context isolated to each translation popup.
- Three independently configurable popup types, with draggable toolbar controls, immersive mode, named style presets and dark mode.
- Font, text, background and border styling; an application color picker and screen eyedropper; undo and redo for settings edits.
- Paged terminology and history, resumable downloads and model checksums.

## What is new in 0.2.0-rc.1

Separate **HY-MT1.5 / HY-MT3** profiles and 1.8B / 7B HY-MT3 GGUF installation entries are available. Full-weight HY-MT3 inference remains under validation; incompatible 30B-A3B and FP8 entries are disabled. This release also improves stop/resume selection motion, keeps readable translations while replacements are pending, and refines popup styles and save choices. See [release notes](RELEASE_NOTES.md).

## Getting started

Only Windows x64 has been validated. Extract the portable ZIP into a writable folder and run `PaperBridge.exe`. Microsoft Edge WebView2 Runtime is required.

The **Core archive** contains the desktop app. Online/API text translation does not require the separate Python runtime. RapidOCR and document processing require the matching runtime in `runtime/` beside the executable. Core is not a complete offline bundle.

The **Standard archive** includes RapidOCR and PDF/DOCX processing and is recommended for most users. Large translation weights are downloaded separately. Original notices and model provenance are included; matching runtime sources and build instructions accompany the same [GitHub Release](https://github.com/qia7767/PaperBridge/releases). PyMuPDF/MuPDF portions use AGPL-3.0. See [runtime licensing and build instructions](RUNTIME_BUILD.md).

Large model weights are separate downloads. In Settings → Model management, install the desired model and backend, then choose a device in Translation & OCR and load the model explicitly. Browsing model or device lists does not load a model. GPU loading requires a matching backend and sufficient free VRAM.

Choose the interface language in Settings → General. It is independent of the translation direction. Use the direction lock to keep a popup's language pair when reusing it. “Translate now” uses the current settings, context and eligible saved translations; “Retranslate” bypasses cached translations and translation memory and clears this popup’s recent context, while retaining the selected termbase.

![PaperBridge reading workflow](images/workflow.svg)

## Privacy and development

Local engines work offline after installation. Online services receive the text or images you send for translation; prompt-capable APIs can also receive matched terms and enabled recent context. Personal settings, history and terminology belong in the portable data directory and must not be published. API keys use the operating system credential store.

See [Build and checks](../BUILD.md), [Termbases and translation memory](../TERMINOLOGY.md), [Privacy](PRIVACY.md) and [Release preparation](RELEASING.md).

Maintainer: [qia7767](https://github.com/qia7767/). PaperBridge references and adapts [ClicknTranslate](https://github.com/jabrailkhalil/clickntranslate). Source code is provided under [GPL-3.0](../LICENSE). Dependencies and model weights retain their own licenses; see [notices](THIRD_PARTY_NOTICES.md).

Ctrl+Enter runs the current task in the focused popup. The separate global live-capture shortcut defaults to Ctrl+Alt+Enter and can target the last-used live popup or all live popups. Live translation can reuse a popup for a newly selected region or keep multiple independent regions. Each popup type restores the position and options of its last closed window when the corresponding settings are enabled. Preview width affects only the settings preview.

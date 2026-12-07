<p align="center">
  <img src="docs/images/logo.png" width="104" height="104" alt="PaperBridge 研译 Logo">
</p>
<h1 align="center">研译 · PaperBridge</h1>
<p align="center"><strong>让研究跨越语言。</strong><br>Research beyond language barriers.</p>
<p align="center">面向阅读、截图与专业术语的桌面翻译工具。<br>A desktop translation workspace for reading, screen capture and specialist terminology.</p>
<p align="center">主要本地翻译模型基于 <strong>HY-MT</strong>。<br>Local translation powered primarily by <strong>HY-MT</strong>.</p>
<p align="center">
  <a href="README.md"><strong>简体中文</strong></a> ·
  <a href="docs/README.en.md">English</a> ·
  <a href="docs/README.zh-Hant.md">繁體中文</a> ·
  <a href="docs/README.ja.md">日本語</a>
</p>
<p align="center">
  <a href="https://github.com/qia7767/PaperBridge/releases"><img src="https://img.shields.io/github/v/release/qia7767/PaperBridge?include_prereleases&amp;label=release&amp;color=2563eb" alt="GitHub release"></a>
  <img src="https://img.shields.io/badge/Windows-x64-2563eb" alt="Windows x64">
  <img src="https://img.shields.io/badge/UI-4_languages-5267b8" alt="Four interface languages">
  <a href="LICENSE"><img src="https://img.shields.io/badge/Source-GPL--3.0-5a6c83" alt="Source license: GPL-3.0"></a>
</p>
<p align="center">
  <a href="https://github.com/qia7767/PaperBridge/releases"><strong>下载 / Download</strong></a> ·
  <a href="docs/RELEASE_NOTES.md">更新说明 / Release notes</a> ·
  <a href="https://github.com/qia7767/PaperBridge/issues">反馈 / Feedback</a>
</p>

![功能概览：文本与截图翻译、多区域实时翻译、词库与翻译记忆](docs/images/overview.svg)

支持简体中文、繁體中文、English、日本語界面。当前发布目标为 **Windows x64**。

## 阅读、截图、实时翻译

| 能力 / Capability | 已支持的功能 |
| --- | --- |
| 阅读翻译 · Read & translate | 文本、选中文字、粘贴图片；PDF／DOCX 文档翻译。 |
| 截图识字 · Capture & OCR | 截图翻译、截图识字，以及可切换的 OCR 引擎。 |
| 实时翻译 · Live translation | 多个独立屏幕区域；手动截图翻译或按间隔识别；可复用原小窗重新框选。 |
| 专业表达 · Terms & memory | 术语库、已确认译文的翻译记忆，以及按小窗隔离的可选近期上下文。 |
| 自选引擎 · Choose your engine | HY-MT GGUF、Argos 本地引擎、在线服务与 API 预设；按需选择 CPU／GPU。 |
| 自定义小窗 · Make it yours | 三类独立小窗、工具栏排序、沉浸模式、命名样式预设与深色模式。 |

词库与历史记录按页显示；模型下载可暂停、续传和校验。查看模型下拉框不会自动加载大型模型。

![阅读工作流：选择内容、选择引擎、使用词库、修订并记住译文](docs/images/workflow.svg)

## 主要翻译模型 / Translation model

主要本地翻译模型基于 **HY-MT**，提供 **HY-MT1.5／HY-MT3** 的独立管理与官方 GGUF 模型安装；同时保留 Argos、在线服务和自定义 API 的选择。

**0.3.0 新增：**PaddleOCR-VL-1.8（Safetensors／GGUF）模型管理、翻译与 OCR 常驻和自动释放策略、完整的小窗外框与页面阴影，以及随各小窗样式预设独立保存的句子高亮。字体、滚动条、独立设置页和多显示器位置恢复也已改进。详见[本版更新](docs/RELEASE_NOTES.md)。

模型权重按需单独下载，不随默认便携包分发，并适用官方独立许可证。参见[模型与设备说明](HYMT-MODELS.md)、[HY-MT1.5 官方 1.8B GGUF](https://huggingface.co/tencent/HY-MT1.5-1.8B-GGUF) 与[HY-MT1.5 官方 7B GGUF](https://huggingface.co/tencent/HY-MT1.5-7B-GGUF)。

## 获取与使用

在 [Releases 页面](https://github.com/qia7767/PaperBridge/releases) 下载与你的系统对应的便携包，解压到可写目录后运行 `PaperBridge.exe`。Windows 需要 WebView2 Runtime。

进入「设置 → 模型管理」按需安装模型与推理引擎，然后在「翻译与 OCR」中选择设备并手动加载。查看下拉框不会自动加载模型。GPU 需要对应后端及足够显存；安装 GPU 后端不代表任何模型都能放入显存。

**Core 包**仅含桌面程序，适合已有配套运行时的用户或使用在线／API 翻译；不含 RapidOCR、PDF 等 Python 运行时，不能视为全功能离线包。配套运行时放在程序旁的 `runtime/` 中。完整安装说明见 [发布说明](docs/RELEASING.md)。

**Standard 标准便携版**包含 RapidOCR 和 PDF／DOCX 文档运行时，仍不含大型翻译模型。通常选择此包即可。包内附第三方许可、OCR 模型来源及源码获取说明；对应源码和构建材料随同一次 Release 提供。PyMuPDF／MuPDF 部分适用 AGPL-3.0，详见[运行时许可与构建](docs/RUNTIME_BUILD.md)。

模型不存入源码仓库，也不打进默认安装包。模型清单、固定版本、大小与 SHA-256 在 [HY-MT 清单](src-tauri/src/hymt_catalog.json)；模型有独立许可证，下载使用前请阅读官方条款。

## 数据与隐私

便携版的数据保存在程序目录下。API 凭据使用操作系统凭据存储；导出配置时仍应自行检查服务地址等个人信息。选用在线服务或 API 时，待翻译文字／图片会发送给相应服务。本地翻译在模型安装后可离线使用；下载模型、安装组件和在线翻译需要联网。详见 [隐私说明](docs/PRIVACY.md)。

## 开发

- [构建与验证](BUILD.md)
- [模型与设备](HYMT-MODELS.md)
- [术语库与翻译记忆](TERMINOLOGY.md)
- [多语言维护](locales/README.md)
- [系统移植状态](PORTABILITY.md)

源码目录：`web/` 为界面，`src-tauri/` 为桌面核心，`engine/` 为独立推理／OCR／文档运行时，`locales/` 为界面翻译，`tests/` 为无桌面操作的回归验证。生成文件保留在仓库中，修改对应源文件后运行生成脚本。

## License / 致谢

本项目参考并改造了 [ClicknTranslate](https://github.com/jabrailkhalil/clickntranslate)，保留其 GPL-3.0 许可证与署名。PaperBridge 源码按 [GPL-3.0](LICENSE) 提供。外部模型和运行时组件各自适用原有许可证，不能将整个模型包视为 GPL 或 MIT。参见 [NOTICE](NOTICE.md) 与 [第三方说明](docs/THIRD_PARTY_NOTICES.md)。

维护者：[qia7767](https://github.com/qia7767/)。

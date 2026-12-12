<p align="center">
  <img src="docs/images/logo.png" width="112" height="112" alt="PaperBridge 研译 Logo">
</p>
<h1 align="center">研译 · PaperBridge</h1>

<p align="center"><strong>让研究跨越语言。</strong><br>Research beyond language barriers.</p>
<p align="center">
  <a href="https://github.com/qia7767/PaperBridge/releases/latest"><img src="https://img.shields.io/github/v/release/qia7767/PaperBridge?label=release&amp;color=2563eb" alt="Latest stable release"></a>
  <img src="https://img.shields.io/badge/Windows-x64-2563eb" alt="Windows x64">
  <a href="LICENSE"><img src="https://img.shields.io/badge/Source-GPL--3.0-5267b8" alt="Source license: GPL-3.0"></a>
</p>
<p align="center"><a href="README.md"><strong>简体中文</strong></a> · <a href="docs/README.en.md">English</a> · <a href="docs/README.zh-Hant.md">繁體中文</a> · <a href="docs/README.ja.md">日本語</a></p>
<p align="center">
  <a href="https://github.com/qia7767/PaperBridge/releases/latest"><strong>下载 / Download</strong></a> ·
  <a href="docs/RELEASE_NOTES.md">更新说明</a> ·
  <a href="https://github.com/qia7767/PaperBridge/issues">问题反馈</a>
</p>

研译是一款面向论文阅读、屏幕取词与日常阅读的桌面翻译工具。将文字翻译、截图 OCR、实时区域翻译和术语库放在同一个工作流程中，支持简体中文、繁體中文、English、日本語界面。

主要本地翻译模型基于 **HY-MT**。

Local translation powered primarily by **HY-MT**.

![研译主界面：使用 HY-MT3 在 GPU 上进行英中翻译，底部提供截图翻译、截图识字、整屏翻译和实时翻译入口](docs/images/app-main.png)

## 目录

- [下载与安装](#下载与安装)
- [使用说明](#使用说明)
- [功能介绍](#功能介绍)
- [支持的平台](#支持的平台)
- [从源码构建](#从源码构建)
- [常见问题](#常见问题)
- [许可证与致谢](#许可证与致谢)

## 下载与安装

**首次使用建议下载 [Standard 标准便携版](https://github.com/qia7767/PaperBridge/releases/download/v0.3.2/PaperBridge-0.3.2-windows-x64-Standard.zip)**，也可前往 [Releases](https://github.com/qia7767/PaperBridge/releases/latest) 查看完整附件与 [更新说明](docs/RELEASE_NOTES.md)。

| 发布包 | 包含内容 | 适用场景 |
| --- | --- | --- |
| **Standard · Windows x64** | 桌面程序、RapidOCR、PDF／DOCX 文档运行时 | 大多数用户；需要截图识字或文档处理 |
| **Core · Windows x64** | 桌面程序，不含上述 Python 运行时 | 主要使用在线／API 文字翻译，或已有配套运行时 |

1. 将 ZIP 完整解压到可写目录，运行 `PaperBridge.exe`；不要直接在压缩包内启动。
2. 系统需要 **Microsoft Edge WebView2 Runtime**。
3. 如需本地翻译，在「设置 → 模型管理」安装模型与对应推理引擎，再到「翻译与 OCR」选择模型和设备。

两种发布包均不包含大型翻译模型、可选的 HY-MT／PaddleOCR 推理引擎、个人配置或词库数据。Core 不是完整离线包；配套运行时应放在程序旁的 `runtime/` 目录。详见 [发布与安装说明](docs/RELEASING.md)。

## 使用说明

在主界面输入或粘贴文字，选择翻译方向即可翻译；也可通过底部入口截图翻译、截图识字、整屏翻译，或选择一个区域持续识别。PDF／DOCX 翻译使用文档工作区。

| 操作 | 默认快捷键 |
| --- | --- |
| 截图翻译 | `Ctrl+Alt+T` |
| 划词翻译 | `Ctrl+Alt+Q` |
| 框选实时翻译区域 | `Ctrl+Alt+G` |
| 小窗内立即执行当前任务 | `Ctrl+Enter`，小窗处于焦点时 |
| 实时区域立即截图、识别并翻译 | `Ctrl+Alt+Enter`，全局快捷键 |
| 调整小窗字号缩放 | `Ctrl+滚轮`，小窗处于焦点时 |

全局快捷键可在设置中修改。实时截图快捷键可作用于最后操作的小窗，也可对全部实时小窗执行。启用位置记忆后，各类型小窗按最后关闭窗口的尺寸、位置和选项恢复。

便携数据保存在程序目录下。本地模型安装后可离线使用；选用在线服务或 API 时，相应内容会发送给该服务。API 密钥使用系统凭据存储。详见 [隐私说明](docs/PRIVACY.md)。

## 功能介绍

### 阅读翻译与轻量小窗

支持文字、选中文字、截图及粘贴图片翻译；可用术语库统一专业词汇，并将确认的译文保存为翻译记忆。同一小窗可保留可选的近期上下文，重新翻译或关闭小窗时清空该上下文。

沉浸模式收起常规工具栏，让原文和译文占据更多阅读空间。

![沉浸模式翻译小窗：并排阅读英文原文与中文译文](docs/images/popup-immersive.png)

### 多区域实时翻译

框选屏幕区域后，手动执行识别翻译，或开启按间隔自动识别。可复用同一小窗重新框选，也可保留多个区域分别监控；识别区域支持显示、拖动与缩放。

![实时翻译：上方显示屏幕识别区域，下方小窗展示 OCR 原文与译文](docs/images/live-translation.png)

也可用于游戏对白：框选对白区域，将译文显示在独立的沉浸小窗中。

![游戏对白实时翻译：选中下方对白区域，右上角的沉浸小窗显示译文](docs/images/live-translation-game.png)

透明样式还可让原文与译文叠放在游戏画面上，搭配句子对照高亮，边看画面边阅读。

![游戏画面上的透明翻译小窗：中日文本对照、句子高亮与下方识别区域](docs/images/live-translation-transparent.png)

### 本地模型与引擎管理

HY-MT1.5 与 HY-MT3 分开管理，按模型选择 CPU／GPU 和线程数。模型列表支持搜索、安装状态筛选、暂停、续传与 SHA-256 校验；浏览列表不会加载大型模型。

OCR 支持 RapidOCR、Tesseract、EasyOCR、Windows OCR 与可选的 PaddleOCR-VL-1.8。PaddleOCR 的 GGUF 与原始 BF16／Safetensors 使用不同推理后端，安装方式见 [PaddleOCR 说明](docs/PADDLEOCR-VL.md)。同时支持 Argos、本地以外的在线翻译和自定义 API 预设。

![HY-MT3 模型管理：量化模型、运行设备、CPU 线程及组件安装状态](docs/images/model-manager-hymt3.png)

详见 [模型与设备](HYMT-MODELS.md)。模型大小、兼容性和所需引擎以列表实际标注为准；安装 GPU 引擎后仍需有足够显存。

### 三类小窗，各自定义样式

翻译、截图识字、实时翻译小窗可分别设置工具栏和样式预设。支持沉浸模式、字体、文字／背景／边框颜色与透明度、滚动条、窗口阴影，以及每个样式自己的句子对照高亮。预览宽度只影响设置中的预览。

![小窗样式设置：实时预览、命名预设、句子高亮、字体和背景边框设置](docs/images/popup-style-settings.png)

术语库与翻译记忆的使用方法见 [词库说明](TERMINOLOGY.md)。

## 支持的平台

当前正式发布并验证的是 **Windows x64**。桌面端采用 Tauri 与 Rust，识别及文档处理使用独立运行时；可选模型后端的设备要求各不相同。其他系统的适配情况见 [平台移植说明](PORTABILITY.md)。

## 从源码构建

准备 Rust、Visual Studio C++ 构建工具、Windows SDK、WebView2 和 Python 3.11+，在仓库根目录生成界面资源并构建桌面端：

```powershell
python scripts/build_locales.py
python scripts/build_toolbar_defaults.py
python scripts/build_settings_windows.py
cargo build --release --locked --manifest-path src-tauri/Cargo.toml
```

独立 OCR／文档运行时、完整依赖和验证步骤见 [构建文档](BUILD.md)；运行时源码与构建方式见 [RUNTIME_BUILD](docs/RUNTIME_BUILD.md)。公开构建不要启用 `test-harness`。

## 常见问题

**新电脑没有模型，选择框为什么是空的？**

这是正常状态。在模型管理中安装所需模型和引擎后，选择框才会提供可用模型。首次启动的词库同样为空，可自行导入或创建。

**模型下载很慢，可以走代理吗？**

可以。下载器读取 Windows 系统代理，也支持启动时的 `HTTP_PROXY`／`HTTPS_PROXY` 环境变量。启用代理后，从托盘彻底退出研译并重开；端口使用代理软件的 HTTP／混合端口。当前没有独立的代理设置界面。

**每次翻译都会重新加载模型吗？**

可在「翻译与 OCR → 自动释放模型」选择释放策略。按需加载的模型依策略释放；手动加载或启动时预加载的模型保持常驻，直到手动释放或退出程序。

## 许可证与致谢

部分功能设计参考了 [ClicknTranslate](https://github.com/jabrailkhalil/clickntranslate)。PaperBridge 源码按 [GPL-3.0](LICENSE) 提供；模型与第三方组件分别适用其原有许可证。

Standard 包含的 PyMuPDF／MuPDF 部分适用 AGPL-3.0。每次 Release 提供相应源码、第三方说明和 SHA-256 校验文件。详见 [NOTICE](NOTICE.md)、[第三方说明](docs/THIRD_PARTY_NOTICES.md) 与 [运行时许可和构建](docs/RUNTIME_BUILD.md)。

维护者：[qia7767](https://github.com/qia7767/)。问题与建议可提交到 [Issues](https://github.com/qia7767/PaperBridge/issues)。

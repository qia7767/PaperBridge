# 研译 · PaperBridge

让研究跨越语言。面向阅读、截图和专业术语的桌面翻译工具。

简体中文 · [English](docs/README.en.md) · [繁體中文](docs/README.zh-Hant.md) · [日本語](docs/README.ja.md)

支持简体中文、繁體中文、English、日本語界面。当前发布目标是 Windows x64；其他系统尚未经实机验证。

- 文本、截图、选中文字、图片粘贴与截图识字。
- 实时翻译：多个独立屏幕区域，支持复用原小窗重新框选、手动翻译和定时识别；全局立即截图翻译可作用于最后操作或全部区域。
- HY-MT GGUF 本地翻译、Argos、在线服务和自定义 API 预设；CPU／GPU 运行设备选择。
- 术语库、已确认译文的翻译记忆、可选的单窗口近期上下文。
- 三类独立小窗：工具栏排序、沉浸模式、多份命名样式预设、深色模式。
- 字体、背景与边框可分别调整；内置取色器支持屏幕取色，设置编辑支持撤销与重做。
- 词库与历史记录按页显示；模型下载支持暂停、续传和校验。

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

# PaperBridge 0.1.0-rc.1

## 简体中文

让研究跨越语言。首个 Windows x64 发布候选版，提供文字、截图、选取文字与实时区域翻译，支持本地引擎、在线服务和 API 预设。

- 简体中文、繁體中文、English、日本語四种界面；本轮修整 134 条三语文案，并补充窗口位置说明。
- 术语库、翻译记忆及按小窗隔离的有限近期上下文。词库和历史记录只传输、渲染当前页。
- 三类小窗独立工具栏、沉浸模式、命名样式预设，以及字体、背景和边框设置。颜色编辑支持撤销／重做和独立取色器。
- 立即翻译保留当前上下文；独立的重新翻译按钮可绕过缓存与翻译记忆。
- 修复实时翻译在工具栏重排后暂停图标消失的问题，同时修复识别区域图标的描边。
- 实时翻译的选项可延续上次关闭状态。启用记住尺寸与位置后，保存的位置优先，不再被选区旁自动定位覆盖；所有入口统一恢复该类小窗的选项，设置页直接打开时跳过框选并使用上次关闭的区域。
- 实时翻译可复用同一小窗重新框选，也可保留多个区域。全局立即截图翻译默认 Ctrl+Alt+Enter，可作用于最后操作或全部实时小窗；三类小窗的局部操作统一 Ctrl+Enter。
- 刷新只清空当前窗口的近期上下文，普通翻译继续沿用；各类位置与按键状态以最后关闭窗口为准。
- 模型加载与下载在后台执行；查看模型或设备列表不会自动加载模型。下载可暂停与续传。

**下载：**通常选择 **Standard**，包含 RapidOCR 和 PDF／DOCX 文档运行时；**Core** 仅含桌面程序，适合在线／API 翻译或自备配套运行时。两者均不含大型翻译模型，模型与后端按需从官方固定版本下载。原始许可、OCR 模型来源、应用源码及运行时对应源码与构建说明同批提供。PyMuPDF／MuPDF 部分适用 AGPL-3.0。

**验证：**原生测试与无头界面回归通过。未在本轮操作桌面、重启用户程序或加载大型翻译模型；GPU、游戏覆盖、屏幕取色、多显示器及干净系统仍需实机验收。此候选版未数字签名。

- 发布前修复 Argos 缺少本地目录时离线反复请求的问题；普通浏览不再隐式联网。新增干净运行时的 PDF／DOCX 与图片 OCR 回归测试。

## English

Research beyond language barriers. This first Windows x64 release candidate supports text, screenshot, selected-text and live region translation using local engines, online services or API presets.

Four interface languages, termbases, translation memory, bounded per-popup context, paged history, independent popup toolbars and named style presets are included. The application color picker supports undo/redo. Model browsing does not load models; loading and downloads run in the background.

This update polishes English, Traditional Chinese and Japanese labels, fixes the missing pause/region icons after toolbar reordering, and gives remembered live-popup positions priority over placement beside the capture region. All entry points restore the popup type’s opening options. Opening from Settings skips selection and uses the last closed region.

The **Core ZIP excludes the Python OCR/document runtime and model weights**. Exact application and dependency sources and SHA-256 checksums are supplied separately. The **Standard ZIP** includes RapidOCR and PDF/DOCX processing; its original notices, model provenance and matching runtime sources/build materials accompany this release. PyMuPDF/MuPDF portions use AGPL-3.0. Large translation weights are separate downloads. Native tests and headless UI checks pass; hardware workflows still require manual acceptance. Unsigned release candidate.

## 繁體中文

讓研究跨越語言。首個 Windows x64 發布候選版，支援文字、截圖、選取文字與螢幕區域即時翻譯，可使用本機引擎、線上服務或 API 預設。

提供四種介面語言、詞庫、翻譯記憶、各小視窗獨立的有限上下文、歷史分頁、獨立工具列及具名樣式預設。取色器支援復原與重做；瀏覽模型不會自動載入，載入與下載均於背景執行。

本輪修整三語文案，修復工具列重排後暫停及辨識區域圖示消失，並讓已記住的即時翻譯視窗位置優先於選區旁自動定位。所有入口統一還原此類小視窗的開啟選項；從設定頁直接開啟時，略過框選並使用最後關閉的區域。

**Core 包不含 Python OCR／文件執行環境與模型權重。**原始碼、精確依賴來源與 SHA-256 校驗檔另附。**Standard 包**包含 RapidOCR 與 PDF／DOCX 執行環境；原始授權、模型來源及對應原始碼和構建材料隨版本提供。PyMuPDF／MuPDF 部分適用 AGPL-3.0，大型翻譯模型另行下載。原生與無頭介面測試通過，硬體功能仍待實機驗收；此候選版尚未數位簽章。

## 日本語

言語の壁を越えて研究を。Windows x64 向けの初回リリース候補版です。ローカルエンジン、オンラインサービス、API プリセットで、テキスト・スクリーンショット・選択テキスト・画面範囲のリアルタイム翻訳を行えます。

4 言語の UI、用語集、翻訳メモリ、ポップアップごとに独立した直近の文脈、履歴のページ表示、個別のツールバーと名前付きスタイルプリセットを搭載。カラーピッカーの変更は取り消し・やり直しができます。モデルの一覧を見ても読み込みは始まらず、読み込みとダウンロードはバックグラウンドで実行します。

英語・繁体字中国語・日本語の表現を調整し、ツールバーの並べ替え後に一時停止・認識範囲のアイコンが消える問題を修正しました。リアルタイム翻訳では保存済みの位置を自動配置より優先します。すべての起動方法で保存した設定を復元します。設定画面から開くと範囲選択を省略し、最後に閉じた範囲を使用します。

**Core 版には Python の OCR・文書処理用ランタイムとモデルの重みは含まれません。**アプリと依存関係の正確なソースおよび SHA-256 を別途提供します。**Standard 版**には RapidOCR と PDF・DOCX ランタイムを同梱し、元のライセンス、モデルの出典、対応ソースとビルド手順を併せて提供します。PyMuPDF／MuPDF 部分には AGPL-3.0 が適用され、大容量の翻訳モデルは別途ダウンロードします。ネイティブテストとヘッドレス UI 検証は通過していますが、実機での最終確認は別途必要です。デジタル署名はありません。

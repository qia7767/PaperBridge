# PaperBridge 0.3.0 · 2026-12-07

## 简体中文

本版加入 PaddleOCR-VL-1.8 管理，完善本地模型常驻策略，并集中修整小窗样式与独立设置窗口。

- **PaddleOCR-VL-1.8：**可选择 BF16 Safetensors 和多种 GGUF 量化模型；设备、CPU 线程、下载线程与引擎检查采用统一布局。GGUF 使用 llama.cpp，Safetensors 使用 PyTorch / Transformers，需安装匹配的推理引擎。修复下载 Safetensors 时被当前 GGUF 设备设置阻止的问题。
- **模型加载与释放：**翻译与本地 OCR 可按任务完成、空闲、相关小窗关闭或程序退出释放；空闲分钟设为 0 时采用内置判断。手动加载和启动预加载的模型保持常驻。预加载增加预热，复用本地连接，减少首次任务的额外等待。
- **小窗外框：**页面统一绘制边框、圆角与阴影，关闭原生阴影产生的额外边框；保留拖动与缩放。完全透明预设不再叠加系统外框。
- **预设独立高亮：**三个小窗可分别设置句子对照高亮开关和颜色，随样式预设保存、复制、导入导出。旧配置继承原来的高亮设置；主窗口设置单独保留。截图识字小窗支持当前句子高亮。
- **设置与阅读：**修复独立设置页的拖动区域，右上角按钮上移，滚动条移到关闭按钮下方；预览滚动条可真实滚动和拖动。字体支持搜索、自动匹配、最近使用及移除；补充纸张样式。显示器变化后将越界窗口调整回可见区域。
- **其他修复：**截图选框颜色可自定义；修正长段落对照高亮的位置；统一设备名称、模型格式说明及四语界面。

**下载：**多数用户选择 **Standard**（含 RapidOCR、PDF/DOCX 运行时）；已有运行时或仅用在线/API 翻译可选 **Core**。两者均不含大型翻译模型、PaddleOCR-VL 权重或可选 PyTorch 引擎，按需从模型管理下载。

升级前退出托盘中的旧程序。保留原来的 `data/`、`runtime/`、`models/`、`engines/` 和 `translators/`，替换程序文件即可继续使用现有配置与模型；请先备份重要设置和词库。

验证包括 116 项原生测试（另有 2 项集成测试未执行）、69 个四语界面状态、小窗/高亮/预设/取色器回归，以及 100%、125%、150% 下的边框像素检查。用户已确认实际小窗边框与缩放正常。不同显卡、模型大小及多显示器组合仍取决于设备环境；本版未数字签名。

应用为 GPL-3.0；模型遵循各自许可，PaddleOCR-VL-1.8 官方模型为 Apache-2.0。Standard 的 PyMuPDF/MuPDF 部分遵循 AGPL-3.0。标准包沿用已核对的 OCR/文档运行时，新版辅助脚本随应用源码提供；原生依赖、运行时对应源码、许可与 SHA-256 随 Release 提供。

## English

This release adds PaddleOCR-VL-1.8 management, improves resident local models, and refines popup styling and detached settings.

- Manage BF16 Safetensors and quantized GGUF OCR models with consistent model, device, thread and download controls. GGUF uses llama.cpp; Safetensors uses PyTorch / Transformers. Install the matching engine. Safetensors downloads no longer fail because of the selected GGUF device.
- Configure automatic model release after a task, idle time, related popup closure, or application exit. Zero idle minutes enables adaptive timing. Manually loaded and startup-preloaded models remain resident. Preloading warms supported backends and reuses local connections.
- The page draws one complete popup border, rounded corners and shadow. Native shadows are disabled to remove the extra system frame; dragging and resizing remain available.
- Each popup type and style preset has its own sentence-highlight toggle and color, including copy/import/export. Existing settings are migrated. Main-window highlighting remains separate; OCR-only windows can highlight the current sentence.
- Detached settings regain dragging, move their buttons upward and place the scrollbar below Close. Preview scrollbars are interactive. Font search, closest matching, recent-font removal, paper styles and offscreen-window recovery are included.
- Add capture-border colors and repair long-paragraph highlight alignment, device labels and four-language text.

Choose **Standard** for RapidOCR and PDF/DOCX processing, or **Core** for the app alone. Neither archive bundles large translation models, PaddleOCR-VL weights or optional PyTorch engines; install them from Model Management. Exit the old tray process before upgrading, back up important settings and preserve your data, runtime and model folders.

Validation: 116 native tests passed, 2 integration tests were not run; 69 localized UI states and popup/highlight/preset/color-picker regressions passed. Borders were checked at 100/125/150% scale, with user confirmation of native popup borders and resizing. GPU/model/monitor combinations remain hardware dependent. Unsigned release.

Application: GPL-3.0. Models retain their own licenses; official PaddleOCR-VL-1.8 weights use Apache-2.0. PyMuPDF/MuPDF portions in Standard use AGPL-3.0. Reviewed OCR/document runtime binaries are retained; updated helper scripts are in the application source. Matching sources, original notices and SHA-256 checksums accompany this release.

## 繁體中文

本版新增 PaddleOCR-VL-1.8 管理，完善本機模型常駐及小視窗樣式。

- 支援 BF16 Safetensors 與多種 GGUF 量化模型，統一裝置、執行緒、下載與引擎檢查。GGUF 使用 llama.cpp；Safetensors 使用 PyTorch / Transformers，須安裝對應引擎。修正 Safetensors 下載受 GGUF 裝置設定阻擋的問題。
- 翻譯與本機 OCR 可設定自動釋放策略；閒置分鐘為 0 時採用內建判斷。手動載入及啟動預載模型維持常駐；預載加入暖機並重用本機連線。
- 小視窗邊框、圓角與陰影由頁面統一繪製，保留拖曳與縮放，避免透明樣式殘留系統外框。
- 三類小視窗的句子醒目顯示開關與色彩各自儲存在樣式預設中，支援複製、匯入與匯出。舊設定會保留；主視窗獨立控制。截圖識字支援目前句子的醒目顯示。
- 獨立設定視窗恢復拖曳、控制按鈕上移、捲軸置於關閉按鈕下方；預覽捲軸可實際操作。新增字型搜尋、最近使用管理、紙張樣式及視窗越界復原；修正長段落對照位置，支援自訂選框色彩。

通常選擇 **Standard**（RapidOCR、PDF/DOCX 執行環境），僅需要程式可選 **Core**。兩者均不含大型翻譯模型、PaddleOCR-VL 權重及選用的 PyTorch 引擎，請由模型管理安裝。升級前從系統匣退出，備份重要資料並保留原有資料、執行環境與模型目錄。

116 項原生測試及 69 個四語介面狀態通過，另有 2 項整合測試未執行；小視窗、高亮、預設、取色器及 100/125/150% 邊框檢查通過，使用者確認實際外框與縮放正常。硬體組合仍依裝置環境而異。本版未數位簽章。程式為 GPL-3.0；模型依各自授權，PaddleOCR-VL-1.8 官方模型為 Apache-2.0；Standard 的 PyMuPDF/MuPDF 部分為 AGPL-3.0。對應原始碼、授權及校驗值隨版提供。

## 日本語

PaddleOCR-VL-1.8 の管理、ローカルモデルの常駐、小窓のスタイルを改善しました。

- BF16 Safetensors と各種 GGUF 量子化モデルを選択できます。デバイス、スレッド、ダウンロード、エンジン確認を統一しました。GGUF は llama.cpp、Safetensors は PyTorch / Transformers を使います。形式に対応したエンジンが必要です。GGUF のデバイス設定による Safetensors ダウンロードの失敗を修正しました。
- 翻訳・ローカル OCR の自動解放を設定できます。アイドル時間 0 は内蔵の判断を使用します。手動読み込みと起動時の事前読み込みは常駐を維持します。対応バックエンドのウォームアップとローカル接続の再利用を追加しました。
- 枠線、角丸、影をページで描画し、余分なシステム枠を取り除きました。ドラッグとサイズ変更を維持します。
- 小窓の種類とスタイルプリセットごとに、文の強調表示と色を保存できます。複製・インポート・エクスポートに対応し、従来の設定を引き継ぎます。メイン画面は独立して設定できます。OCR 専用小窓では現在の文を強調表示できます。
- 独立設定画面のドラッグを復元し、右上のボタンを上へ移動、スクロールバーを閉じるボタンの下へ配置しました。プレビューのスクロール、フォント検索・最近使ったフォント、紙のスタイル、画面外ウィンドウの復元、選択枠の色、長文の対応表示を改善しました。

通常は **Standard**（RapidOCR・PDF/DOCX ランタイム付き）を選びます。**Core** はアプリのみです。大容量翻訳モデル、PaddleOCR-VL の重み、任意の PyTorch エンジンは含まず、モデル管理から追加します。更新前に旧版をトレイから終了し、重要な設定をバックアップしてデータ・ランタイム・モデルのフォルダーを保持してください。

ネイティブテスト 116 件とローカライズ UI 69 状態が通過し、統合テスト 2 件は未実行です。小窓、強調表示、プリセット、カラーピッカー、100/125/150% の枠線を検証し、実際の枠線とサイズ変更は利用者が確認しました。GPU・モデル・モニターの組み合わせは環境に依存します。未署名のリリースです。アプリは GPL-3.0、モデルはそれぞれのライセンス、公式 PaddleOCR-VL-1.8 モデルは Apache-2.0、Standard の PyMuPDF/MuPDF 部分は AGPL-3.0 です。対応ソース、ライセンス、チェックサムを同時提供します。

<p align="center"><img src="images/logo.png" width="104" height="104" alt="PaperBridge Logo"></p>
<h1 align="center">研譯 · 讓研究跨越語言</h1>
<p align="center"><strong>Research beyond language barriers.</strong><br>為閱讀、截圖與專業術語設計的桌面翻譯工具。</p>
<p align="center">主要本機翻譯模型基於 <strong>HY-MT1.5</strong>。<br>官方 1.8B／7B GGUF 模型依需求另行下載。</p>
<p align="center"><a href="../README.md">简体中文</a> · <a href="README.en.md">English</a> · <a href="README.zh-Hant.md"><strong>繁體中文</strong></a> · <a href="README.ja.md">日本語</a></p>
<p align="center"><a href="https://github.com/qia7767/PaperBridge/releases"><strong>Download · 下载 · 下載 · ダウンロード</strong></a> · <a href="RELEASE_NOTES.md">Release notes</a> · <a href="https://github.com/qia7767/PaperBridge/issues">Feedback</a></p>

![PaperBridge feature overview: translation, OCR, live regions, terminology and memory](images/overview.svg)

## 功能

- 文字、截圖、選取文字與貼上圖片翻譯，以及 OCR 文字辨識。
- 選定螢幕區域後，可手動執行即時翻譯，或開啟定時自動辨識。
- 支援 HY-MT GGUF、Argos 本機引擎、線上服務與自訂 API 預設。
- 詞庫、已儲存譯文的翻譯記憶，以及依小視窗隔離的近期上下文。
- 三類小視窗獨立設定，支援拖曳工具列控制項、沉浸模式、具名樣式預設與深色模式。
- 分別調整字型、文字、背景與邊框；提供取色器、螢幕取色，以及設定編輯的復原與重做。
- 詞庫與歷史記錄分頁顯示，模型下載支援暫停、續傳與校驗。

## 0.2.0-rc.1 更新

新增獨立的 **HY-MT1.5／HY-MT3** 設定與 HY-MT3 1.8B／7B GGUF 安裝入口。HY-MT3 完整模型推論仍在驗證；不相容的 30B-A3B 與 FP8 項目已停用。同時改善選框停住後繼續拖曳的回應、在等待新翻譯時保留原有譯文，並修整小視窗樣式與儲存流程。詳見[版本說明](RELEASE_NOTES.md)。

## 開始使用

目前僅驗證 Windows x64。將便攜 ZIP 解壓縮至可寫入的資料夾，執行 `PaperBridge.exe`。系統須具備 Microsoft Edge WebView2 Runtime。

**Core 包**包含桌面程式，可使用線上／API 文字翻譯；RapidOCR 與文件處理須另備配套執行環境，放在程式旁的 `runtime/` 資料夾。Core 並非完整離線套件。

**Standard 標準便攜版**包含 RapidOCR 與 PDF／DOCX 文件處理，適合大多數使用者。大型翻譯模型另行下載。套件附原始授權與模型來源；對應原始碼和構建說明隨同一次 [GitHub Release](https://github.com/qia7767/PaperBridge/releases) 提供。PyMuPDF／MuPDF 部分適用 AGPL-3.0，詳見[執行環境授權與構建](RUNTIME_BUILD.md)。

大型模型採分開下載。在「設定 → 模型管理」安裝模型與推論引擎，再到「翻譯與 OCR」選擇裝置並手動載入。瀏覽模型或裝置選單不會自動載入模型。使用 GPU 須有相應後端及足夠的可用顯示記憶體。

介面語言可在「設定 → 一般」切換，與翻譯方向分開管理。鎖定方向後，重複使用小視窗時會保留語言組合。「立即翻譯」會使用目前設定、上下文與符合條件的已儲存譯文；「強制重新翻譯」會略過翻譯快取與翻譯記憶，清空本小視窗的近期上下文，並保留目前詞庫。

![PaperBridge reading workflow](images/workflow.svg)

## 隱私與開發

本機引擎在安裝完成後可離線使用。線上服務會接收送出翻譯的文字或圖片；支援提示詞的 API 也可能接收符合的術語與已啟用的近期上下文。個人設定、歷史與詞庫不可隨發布包公開，API 金鑰使用作業系統憑證存放區。

詳見[構建與驗證](../BUILD.md)、[詞庫與翻譯記憶](../TERMINOLOGY.md)、[隱私說明](PRIVACY.md)及[發布準備](RELEASING.md)。

維護者：[qia7767](https://github.com/qia7767/)。本專案參考並改造 [ClicknTranslate](https://github.com/jabrailkhalil/clickntranslate)，原始碼採 [GPL-3.0](../LICENSE)。第三方元件及模型另依各自授權，詳見[第三方說明](THIRD_PARTY_NOTICES.md)。

三類小視窗統一使用 Ctrl+Enter。全域立即擷取翻譯預設 Ctrl+Alt+Enter，可選擇最後操作或全部即時小視窗。即時翻譯可沿用原視窗重新框選，也可保留多個獨立區域。啟用相應設定後，各類小視窗還原最後關閉視窗的位置與選項；預覽寬度僅影響設定預覽。

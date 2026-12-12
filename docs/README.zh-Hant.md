<p align="center">
  <img src="images/logo.png" width="112" height="112" alt="PaperBridge 研译 Logo">
</p>
<h1 align="center">研译 · PaperBridge</h1>

<p align="center"><strong>讓研究跨越語言。</strong><br>Research beyond language barriers.</p>
<p align="center">
  <a href="https://github.com/qia7767/PaperBridge/releases/latest"><img src="https://img.shields.io/github/v/release/qia7767/PaperBridge?label=release&amp;color=2563eb" alt="Latest stable release"></a>
  <img src="https://img.shields.io/badge/Windows-x64-2563eb" alt="Windows x64">
  <a href="../LICENSE"><img src="https://img.shields.io/badge/Source-GPL--3.0-5267b8" alt="Source license: GPL-3.0"></a>
</p>
<p align="center"><a href="../README.md">简体中文</a> · <a href="README.en.md">English</a> · <a href="README.zh-Hant.md"><strong>繁體中文</strong></a> · <a href="README.ja.md">日本語</a></p>
<p align="center">
  <a href="https://github.com/qia7767/PaperBridge/releases/latest"><strong>下載 / Download</strong></a> ·
  <a href="RELEASE_NOTES.md">版本說明</a> ·
  <a href="https://github.com/qia7767/PaperBridge/issues">問題回報</a>
</p>

研譯是一款為論文與日常閱讀設計的桌面翻譯工具，將文字翻譯、截圖 OCR、即時區域翻譯與術語庫整合在同一個流程中。介面支援簡體中文、繁體中文、English、日本語。

主要本機翻譯模型基於 **HY-MT**。

Local translation powered primarily by **HY-MT**.

![研譯主介面：以 HY-MT3 在 GPU 上進行英中翻譯，底部提供截圖翻譯、文字辨識、全螢幕與即時翻譯入口](images/app-main.png)

## 目錄

- [下載與安裝](#下載與安裝)
- [使用說明](#使用說明)
- [功能介紹](#功能介紹)
- [支援平台](#支援平台)
- [從原始碼構建](#從原始碼構建)
- [常見問題](#常見問題)
- [授權與致謝](#授權與致謝)

## 下載與安裝

**初次使用建議下載 [Standard 標準便攜版](https://github.com/qia7767/PaperBridge/releases/download/v0.3.2/PaperBridge-0.3.2-windows-x64-Standard.zip)**，或前往 [Releases](https://github.com/qia7767/PaperBridge/releases/latest) 查看完整附件與 [版本說明](RELEASE_NOTES.md)。

| 發布包 | 內容 | 適用情境 |
| --- | --- | --- |
| **Standard · Windows x64** | 桌面程式、RapidOCR、PDF／DOCX 執行環境 | 大多數使用者，需要截圖辨識或文件處理 |
| **Core · Windows x64** | 桌面程式，不含上述 Python 執行環境 | 主要使用線上／API 文字翻譯，或已有配套執行環境 |

1. 將整個 ZIP 解壓縮至可寫入的資料夾，執行 `PaperBridge.exe`。
2. 系統需要 **Microsoft Edge WebView2 Runtime**。
3. 如需本機翻譯，在「設定 → 模型管理」安裝模型與推論引擎，再到「翻譯與 OCR」選擇模型及裝置。

兩種套件皆不含大型翻譯模型、選用的 HY-MT／PaddleOCR 推論引擎、個人設定或詞庫資料。Core 並非完整離線套件；配套執行環境應放在程式旁的 `runtime/`。詳見 [發布與安裝說明](RELEASING.md)。

## 使用說明

輸入或貼上文字，選擇翻譯方向後即可翻譯。底部入口可開啟截圖翻譯、文字辨識、全螢幕翻譯或即時區域；PDF／DOCX 翻譯使用文件工作區。

| 操作 | 預設快捷鍵 |
| --- | --- |
| 截圖翻譯 | `Ctrl+Alt+T` |
| 選取文字翻譯 | `Ctrl+Alt+Q` |
| 框選即時翻譯區域 | `Ctrl+Alt+G` |
| 執行目前小視窗任務 | `Ctrl+Enter`，小視窗取得焦點時 |
| 全域立即擷取、辨識與翻譯 | `Ctrl+Alt+Enter` |
| 調整小視窗文字縮放 | `Ctrl+滾輪`，小視窗取得焦點時 |

全域快捷鍵可自行修改，即時擷取可作用於最後操作的小視窗或所有即時小視窗。啟用位置記憶後，各類型小視窗會還原該類型最後關閉視窗的尺寸、位置與選項。

便攜資料儲存在程式目錄。本機模型安裝後可離線使用；線上服務會接收送出翻譯的內容。API 金鑰使用作業系統憑證存放區。詳見 [隱私說明](PRIVACY.md)。

## 功能介紹

### 閱讀翻譯與輕量小視窗

支援文字、選取內容、截圖及貼上圖片翻譯。術語庫可統一專業用詞，確認過的譯文可存為翻譯記憶。各小視窗可保留獨立的近期上下文，重新翻譯或關閉時清空。

沉浸模式收起一般工具列，讓原文與譯文擁有更多閱讀空間。

![沉浸模式小視窗：並排閱讀英文原文與中文譯文](images/popup-immersive.png)

### 多區域即時翻譯

框選螢幕區域後，可手動執行辨識翻譯，或設定間隔自動辨識。可沿用同一小視窗重新框選，也可保留多個獨立區域；辨識框支援顯示、拖曳及縮放。

![即時翻譯：上方是辨識區域，下方小視窗顯示原文與譯文](images/live-translation.png)

也可用於遊戲對白：框選對白區域，將譯文顯示在獨立的沉浸小視窗中。

![遊戲對白即時翻譯：選取下方對白區域，右上角的沉浸小視窗顯示譯文](images/live-translation-game.png)

透明樣式也可讓原文與譯文疊放於遊戲畫面上，搭配句子對照高亮，邊看畫面邊閱讀。

![遊戲畫面上的透明翻譯小視窗：中日文字對照、句子高亮與下方辨識區域](images/live-translation-transparent.png)

### 本機模型與引擎管理

HY-MT1.5 與 HY-MT3 分開管理，可選擇 CPU／GPU 與執行緒數。模型清單支援搜尋、安裝狀態篩選、暫停、續傳與 SHA-256 校驗；瀏覽不會載入大型模型。

OCR 支援 RapidOCR、Tesseract、EasyOCR、Windows OCR 與選用的 PaddleOCR-VL-1.8。其 GGUF 與原始 BF16／Safetensors 使用不同後端，詳見 [PaddleOCR 說明](PADDLEOCR-VL.md)。另支援 Argos、線上翻譯及自訂 API 預設。

![HY-MT3 模型管理：量化版本、執行裝置、CPU 執行緒及元件安裝狀態](images/model-manager-hymt3.png)

詳見 [模型與裝置](../HYMT-MODELS.md)。相容性與引擎需求以實際清單為準；GPU 推論仍須有足夠的可用顯示記憶體。

### 三類小視窗獨立樣式

翻譯、文字辨識、即時翻譯小視窗可各自設定工具列與樣式預設。可調整沉浸模式、字型、文字／背景／邊框顏色與不透明度、捲軸、陰影及各樣式自己的句子對照高亮。預覽寬度僅影響設定預覽。

![小視窗樣式：即時預覽、具名預設、句子高亮、字型與背景邊框設定](images/popup-style-settings.png)

術語與翻譯記憶的操作方式見 [詞庫說明](../TERMINOLOGY.md)。

## 支援平台

目前正式發布並驗證的是 **Windows x64**。桌面端採用 Tauri 與 Rust，文字辨識與文件處理使用獨立執行環境。各選用後端有不同的硬體需求；其他系統狀態見 [平台移植說明](../PORTABILITY.md)。

## 從原始碼構建

準備 Rust、Visual Studio C++ 建置工具、Windows SDK、WebView2 與 Python 3.11+，在儲存庫根目錄執行：

```powershell
python scripts/build_locales.py
python scripts/build_toolbar_defaults.py
python scripts/build_settings_windows.py
cargo build --release --locked --manifest-path src-tauri/Cargo.toml
```

獨立 OCR／文件執行環境、依賴與驗證步驟見 [構建文檔](../BUILD.md)，對應原始碼見 [RUNTIME_BUILD](RUNTIME_BUILD.md)。公開構建勿啟用 `test-harness`。

## 常見問題

**新電腦的模型選擇框為何空白？**

選擇框只提供已安裝的模型。先在模型管理安裝所需模型與引擎；初次啟動的詞庫資料夾同樣保持空白。

**下載模型很慢，可以走代理嗎？**

可以。下載器讀取 Windows 系統代理，也支援啟動時的 `HTTP_PROXY`／`HTTPS_PROXY`。啟用代理後，從系統匣完全退出研譯再重開；使用代理軟體的 HTTP／混合連接埠。目前沒有獨立代理設定介面。

**每次翻譯都會重新載入模型嗎？**

可在「翻譯與 OCR → 自動釋放模型」選擇策略。按需載入的模型依策略釋放；手動載入或啟動時預載的模型保持常駐，直到手動釋放或退出程式。

## 授權與致謝

部分功能設計參考了 [ClicknTranslate](https://github.com/jabrailkhalil/clickntranslate)。PaperBridge 原始碼採 [GPL-3.0](../LICENSE)；模型與第三方元件各自適用原有授權。

Standard 中的 PyMuPDF／MuPDF 部分適用 AGPL-3.0。每次 Release 提供對應原始碼、第三方說明與 SHA-256 校驗檔，詳見 [NOTICE](../NOTICE.md)、[第三方說明](THIRD_PARTY_NOTICES.md) 及 [執行環境授權與構建](RUNTIME_BUILD.md)。

維護者：[qia7767](https://github.com/qia7767/)。問題與建議可提交至 [Issues](https://github.com/qia7767/PaperBridge/issues)。

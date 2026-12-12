# PaperBridge 0.3.1 · 2026-12-12

## 简体中文

本版将当前预览版中的界面与模型管理修复整理为正式版。

- **下拉菜单：**语言、模型、字体和状态筛选使用统一浮层，在较矮的窗口中自动选择展开方向，避免被列表、底栏或保存按钮遮挡。
- **独立设置窗口：**滚动后仍可通过顶部空白拖动窗口；双击可最大化或恢复。小窗工具栏的预览空白也可用于拖动，预览里的控件和文字保持各自操作。滚动条统一靠近右边缘。
- **托盘设置：**右键菜单新增“设置”，直接打开设置页面；已有未保存的修改会保留。
- **模型管理：**状态列提供紧凑筛选菜单；下载进度分别显示实际线程数和设置上限。pip 依赖下载按单连接显示，不再与模型分段下载混淆。
- **显卡列表：**短暂检测失败后可在重新打开设置或窗口恢复焦点时重新获取设备，避免一直只显示 CPU。
- **样式编辑：**“样式已修改”提示移至设置底栏，并统一高亮颜色标签的字体样式。四语 README 的功能参考说明同步整理。

**下载：**多数用户选择 **Standard**，包含 RapidOCR 与 PDF/DOCX 运行时；已有运行时或仅使用在线/API 翻译可选 **Core**。两者均不包含大型翻译模型、PaddleOCR-VL 权重或可选 PyTorch 引擎，按需在模型管理中安装。本版未新增 HY-MT 的 Transformers 运行后端。

**升级：**从托盘退出旧程序，备份重要配置和词库，将新 `PaperBridge.exe` 放入原目录。保留 `data/`、`runtime/`、`models/`、`engines/`、`argos/`、`translators/` 和个人预设；原 `PaperBridge-preview.exe` 可在确认升级后移除。

自动检查覆盖原生单元测试、四语界面、矮窗口下拉菜单、独立设置拖动、托盘设置、字体和模型管理。发布程序不包含开发测试接口；这些自动检查不替代所有显卡、多显示器和真实模型组合的实机验收。

应用源码按 GPL-3.0 提供，外部引擎和模型保留各自许可；Standard 中 PyMuPDF/MuPDF 相关部分适用 AGPL-3.0。本次同时提供源码、依赖源码、运行时源码、许可说明与 SHA-256 校验文件。程序尚未进行数字签名。

## English

This stable update includes the fixes from the latest local preview.

- Shared dropdown layers stay above lists and footers, choose an appropriate opening direction in short windows, and cover language, model, font and status selectors.
- Detached settings retain blank-area dragging after scrolling, support double-click maximize/restore, and use consistent scrollbar placement. Unused toolbar-preview space can drag the window while preview controls retain their own interactions.
- The tray menu opens Settings directly and preserves unsaved edits.
- Model lists gain compact status filters. Download progress distinguishes active connections from the configured limit, including single-connection pip dependency downloads.
- GPU lists retry after transient detection failures when settings reopen or the window regains focus.
- The modified-style hint moves to the settings footer; highlight-color labels and feature acknowledgments are consistent across the four languages.

Choose **Standard** for the included RapidOCR and PDF/DOCX runtime, or **Core** if you already have the runtime or only use online/API text translation. Large translation models, PaddleOCR-VL weights and optional PyTorch engines remain separate downloads. This update does not add a Transformers backend for HY-MT.

Exit the old app from the tray before upgrading. Back up important settings, replace `PaperBridge.exe`, and retain data, runtime, models, engines, Argos, translators and personal presets. Remove the old preview executable after confirming the upgrade.

Automated checks cover native units, localization, dropdowns in short windows, detached settings, tray Settings, fonts and model management. The production build disables development test commands. Hardware and real-model combinations still require validation on the target machine. Source is GPL-3.0; dependencies and models retain their own licenses, including AGPL-3.0 for the PyMuPDF/MuPDF portions of Standard. Matching sources, notices and SHA-256 checksums are supplied. The executable is unsigned.

## 繁體中文

本版將目前預覽版中的介面與模型管理修正整理為正式版。

- 下拉選單使用統一浮層，在矮視窗中選擇合適的展開方向，避免被清單與底欄遮擋。
- 獨立設定視窗在捲動後仍可拖曳頂部空白，支援雙擊最大化／還原，並統一捲軸配置。工具列預覽的未使用空白也可拖曳，預覽控制項維持原有操作。
- 系統匣右鍵新增「設定」，保留尚未儲存的編輯。
- 模型清單提供緊湊的狀態篩選，下載執行緒區分實際連線數與設定上限，並標示 pip 相依套件的單連線下載。
- 顯示卡偵測暫時失敗後，重新開啟設定或視窗取得焦點可再次取得裝置。
- 樣式修改提示移至底欄，統一高亮顏色標籤和四語功能參考說明。

一般使用者選 **Standard**，內含 RapidOCR 與 PDF/DOCX 執行環境；已有執行環境或只用線上/API 文字翻譯可選 **Core**。大型模型與選用引擎另外安裝，本版未加入 HY-MT 的 Transformers 後端。更新前從系統匣退出舊程式並備份重要設定，替換 `PaperBridge.exe`，保留資料、模型、執行環境及個人預設；確認後可移除舊預覽程式。

自動檢查涵蓋原生單元測試、四語介面、矮視窗下拉選單、獨立設定、系統匣、字型及模型管理。正式程式停用開發測試介面；硬體與實際模型組合仍須實機驗證。應用採 GPL-3.0，第三方元件和模型依各自授權，Standard 的 PyMuPDF/MuPDF 部分適用 AGPL-3.0。提供對應原始碼、授權及 SHA-256，程式尚未數位簽署。

## 日本語

最新のローカルプレビューに含まれる修正を正式版として公開します。

- ドロップダウンを共通レイヤーへ統一し、高さの低いウィンドウでもリストやフッターに隠れないようにしました。
- 独立設定画面はスクロール後も上部の空白でドラッグでき、ダブルクリックで最大化／復元できます。スクロールバーの配置と、ツールバープレビューの空白でのドラッグも改善しました。
- トレイメニューから設定を直接開き、未保存の編集を保持します。
- モデル状態のフィルター、実際のダウンロード接続数と設定上限を表示します。pip の依存パッケージの単一接続ダウンロードも区別します。
- 一時的な GPU 検出失敗後、設定の再表示やフォーカス復帰でデバイスを再取得します。
- スタイル変更の案内をフッターへ移動し、強調色ラベルと機能の参考元の表記を統一しました。

通常は RapidOCR・PDF/DOCX ランタイム付きの **Standard** を選びます。既存ランタイムを使う場合やオンライン/API 翻訳のみの場合は **Core** を選べます。大容量モデルと任意エンジンは別途導入します。今回は HY-MT の Transformers バックエンドを追加していません。更新前に旧版をトレイから終了して重要な設定をバックアップし、`PaperBridge.exe` を置き換え、データ、ランタイム、モデル、個人プリセットを保持してください。確認後に旧プレビュー実行ファイルを削除できます。

ネイティブ単体テスト、多言語 UI、低いウィンドウのメニュー、独立設定、トレイ、フォント、モデル管理を自動検証します。製品ビルドでは開発テスト用コマンドを無効化します。GPU や実モデルの組み合わせは実機での確認が必要です。ソースは GPL-3.0、依存コンポーネントとモデルには個別のライセンスが適用され、Standard の PyMuPDF/MuPDF 部分は AGPL-3.0 です。対応ソース、ライセンス、SHA-256 を提供します。実行ファイルは未署名です。

# PaperBridge 0.3.2 · 2026-12-13

## 简体中文

修复全新安装时的问题：

- **API 设置：**未创建任何 API 预设时，模型管理的 API 页面正常显示，可新建、保存和启用预设。
- **模型状态：**未安装本地翻译模型时，主页面显示“未安装模型”，隐藏默认型号和运行设备；模型已安装但缺少推理引擎时，显示“未安装引擎”。加载中的实际模型与设备继续同步显示。
- **模型选择：**HY-MT1.5、HY-MT3 与 PaddleOCR 的选择框不再显示未安装的默认型号。没有可用模型时留空；调整设备和线程不会把空白显示写成无效模型配置。设置页和模型管理的独立窗口同步处理。
- **引擎安装入口：**HY-MT1.5、HY-MT3 模型管理页移除上方重复的“安装 GPU 引擎”按钮，统一在组件列表勾选后安装。
- **重复安装反馈：**已有下载或安装任务时，安装按钮呈现忙碌样式，点击会在右下角提示等待或取消当前任务。提交前同步全局任务状态，其他窗口的任务或状态同步延迟不会导致静默返回，也不会重复启动下载。
- **空白词库：**首次启动不再自动创建核物理词库，词库文件夹保持为空；已有词库、翻译记忆和手动修订继续保留。

Standard 包含 RapidOCR 与 PDF/DOCX 运行时；Core 不含该运行时。两者均不带个人配置、词库数据、大型模型权重或可选的 HY-MT／PaddleOCR 推理引擎。引擎与模型在模型管理中按需安装；同版本引擎安装包可复用本机下载缓存。提供对应源码、许可与 SHA-256 校验文件。

## English

- Restore the API settings editor when no presets exist, including creating, saving and activating the first preset.
- Show “Model not installed” instead of a default model/device on a clean installation; distinguish a missing inference engine and retain actual active-model status.
- Keep HY-MT1.5, HY-MT3 and PaddleOCR selectors blank when their saved model is not installed. Device/thread edits preserve the saved model ID. Embedded and detached editors share the same behavior.
- Remove the duplicate GPU-engine installation shortcut above both HY-MT model lists; installation remains available through checked component rows.
- Busy installation buttons explain the active task in a notification. A shared-state preflight and backend-lock feedback prevent silent clicks and duplicate installation dispatches, including across model-manager windows.
- Start with an empty termbase folder. Existing termbases, confirmed translation memories and manual edits are preserved.

Standard includes the RapidOCR and PDF/DOCX runtime; Core does not. Neither package contains personal settings, termbase data, large model weights or optional HY-MT/PaddleOCR inference engines. Install engines and models in Model Management; matching engine archives can reuse the local download cache. Corresponding sources, notices and SHA-256 checksums are provided.

## 繁體中文

- 修正沒有 API 預設時頁面空白的問題，可正常新增、儲存與啟用第一個預設。
- 尚未安裝模型時不再顯示預設型號和裝置，並區分缺少推理引擎的情況，保留實際載入模型的狀態。
- HY-MT1.5、HY-MT3 與 PaddleOCR 的模型尚未安裝時選擇框留空，修改裝置或執行緒不會覆寫已儲存的模型設定；內嵌與獨立編輯器行為一致。
- HY-MT1.5、HY-MT3 模型管理頁移除上方重複的 GPU 引擎安裝按鈕，統一勾選元件清單後安裝。
- 已有下載或安裝工作時，安裝按鈕顯示忙碌樣式，點擊以右下角通知說明；提交前同步全域工作狀態，避免跨視窗或狀態延遲造成無聲返回及重複下載。
- 首次啟動的詞庫資料夾保持空白，不再自動加入核物理詞庫；既有詞庫、翻譯記憶與人工修訂保留。

Standard 內含 RapidOCR 與 PDF/DOCX 執行環境；Core 不含。兩者均不包含個人設定、詞庫資料、大型模型權重或選用的 HY-MT／PaddleOCR 推理引擎。引擎與模型在模型管理中按需安裝，同版本引擎安裝包可重用本機下載快取。提供對應原始碼、授權與 SHA-256 校驗檔。

## 日本語

- API プリセットがない場合に設定画面が空白になる問題を修正し、最初のプリセットの作成・保存・有効化に対応しました。
- モデル未導入時は既定のモデル名とデバイスを表示せず、推論エンジン不足も区別します。実際に読み込まれているモデルの状態は維持します。
- HY-MT1.5・HY-MT3・PaddleOCR の選択済みモデルが未導入の場合、選択欄を空白にします。デバイスやスレッド数の編集で保存済みのモデル ID を上書きしません。埋め込み・独立設定画面に共通で適用します。
- 両 HY-MT モデル管理画面の上部にある重複した GPU エンジンのインストールボタンを除き、コンポーネント一覧で選択してインストールする操作に統一しました。
- インストールが進行中の場合はボタンの見た目を変え、クリック時に通知を表示します。送信前に共有状態を確認し、別ウィンドウの処理や状態反映の遅れによる無反応と重複実行を防ぎます。
- 初回起動時の用語集フォルダーを空にし、核物理の用語集を自動追加しないようにしました。既存の用語集・翻訳メモリー・手動修正は保持します。

Standard は RapidOCR・PDF/DOCX ランタイムを含み、Core は含みません。個人設定、用語集データ、大容量モデルの重み、任意の HY-MT/PaddleOCR 推論エンジンはどちらにも含まれません。エンジンとモデルはモデル管理画面から導入し、同じバージョンのエンジンはローカルのダウンロードキャッシュを再利用できます。対応ソース、ライセンス、SHA-256 チェックサムを提供します。

---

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

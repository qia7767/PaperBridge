# PaperBridge 0.2.0-rc.1 · 2026-12-03

## 简体中文

本版集中改善截图选框、实时翻译与小窗阅读体验，并新增独立的 HY-MT3 管理入口。

- **选框更跟手：**实时识别区域采用系统拖动／缩放；选框只绘制四条细边。左键按住期间保持帧时钟就绪，停住后继续移动时无需重新启动帧循环；静止时不重复修改界面，松开后停止。拖动期间暂停该区域的自动识别。
- **阅读不中断：**再次识别或翻译时保留已有文字，成功后替换；只有空白编辑区显示“正在识别／翻译”。移除句子高亮说明气泡，精简小窗右键菜单。
- **HY-MT 分代管理：**HY-MT1.5 与 HY-MT3 的设备、模型、加载状态和安装目录独立。新增官方 HY-MT3 1.8B／7B GGUF 安装项；不兼容的 30B-A3B 和 FP8 项目禁用。浏览列表与保存设置不会自动加载模型。
- **小窗样式：**独立沉浸模式、滚动条与系统阴影开关；文字缩放 10%–200%；焦点位于小窗时可用 Ctrl+滚轮调整。工具栏按宽度逐个换行，预览宽度仅影响设置预览。
- **保存更明确：**修改已命名样式时，可选择仅更新预设、更新预设并应用、仅应用当前样式；补充说明并统一悬浮提示外观。
- **启动方式：**Windows 自启动改用当前用户 Startup 文件夹的快捷方式。取消勾选并保存即删除；只清理能确认属于本程序的旧版 Run 项。
- **诊断：**最近 16 次选框操作的帧间隔与响应时长写入本地 `data/interaction-timing.json`，用于继续定位卡顿。

**下载建议：**通常选择 **Standard**，包含 RapidOCR 和 PDF／DOCX 运行时；**Core** 仅含桌面程序，适合在线／API 翻译或已有运行时的用户。两者均不含大型翻译模型。解压到可写目录，运行 `PaperBridge.exe`；升级前退出托盘中的旧程序，并保留原来的 `data/`、`runtime/` 和模型目录。

**验证与范围：**88 项原生测试、69 个本地化界面状态和选框／小窗回归检查通过。本机反馈静止后恢复拖动已明显改善。HY-MT3 完整模型推理、多显示器及各类 GPU 组合仍需验证；不代表所有模型都能在当前显存中运行。本候选版未数字签名。

应用按 GPL-3.0 提供；模型使用各自许可。Standard 的 PyMuPDF／MuPDF 部分适用 AGPL-3.0。OCR／文档运行时沿用首版已核对的构建，配套许可、模型来源、对应源码和 SHA-256 校验值随同本版提供。

## English

This candidate improves screen-region selection and popup reading, and adds independent HY-MT3 management.

- Native OS dragging/resizing for live regions and four narrow border surfaces. During a held-button gesture, the frame clock stays active through stationary pauses; idle ticks do no DOM writes and release stops the clock. Automatic OCR waits for editing to finish.
- Existing source text and translations remain visible while replacements are pending. Progress placeholders apply to empty editors. The reading instruction bubble is removed and popup context menus retain common editing commands.
- Separate HY-MT1.5 / HY-MT3 profiles, devices, resident states and installation folders. Official 1.8B / 7B HY-MT3 GGUF entries are available; unsupported 30B-A3B and FP8 entries are disabled. Browsing or saving settings never loads a model automatically.
- Per-popup immersive, scrollbar and native-shadow settings; 10%–200% text zoom and focused Ctrl+wheel. Toolbar tools wrap progressively; preview width affects only Settings.
- Explicit named-style save choices, consistent themed tooltips and per-user Startup shortcuts instead of new Windows Run entries.
- The latest 16 interaction timing summaries are stored locally in `data/interaction-timing.json` for troubleshooting.

Choose **Standard** for RapidOCR and PDF/DOCX processing, or **Core** for the desktop app alone. Neither ZIP includes large translation weights. Extract into a writable folder and run `PaperBridge.exe`. Exit the old tray process before upgrading; preserve your data, runtime and model folders.

**Validation:** 88 native tests, 69 localized UI states and capture/popup regressions pass. Local feedback reports improved stop/resume dragging. Full-weight HY-MT3 inference and multi-monitor/GPU combinations remain under validation. Unsigned release candidate. The reviewed OCR/document runtime is unchanged from the first release. Application/dependency/runtime sources, notices and SHA-256 checksums accompany this release; PyMuPDF/MuPDF components retain AGPL-3.0 terms.

## 繁體中文

本版改善選框、小視窗閱讀及即時翻譯，新增獨立 HY-MT3 管理。

- 即時辨識區域由系統直接拖曳／縮放，選框改為四條細邊。按住左鍵時，停住再移動仍保持幀時鐘就緒；靜止時不重複修改介面，放開後停止，編輯期間暫停自動辨識。
- 等待新辨識／翻譯時保留原有文字，成功後替換；空白區域才顯示進度佔位文字。移除閱讀說明氣泡，精簡右鍵選單。
- HY-MT1.5／HY-MT3 的設定、裝置、載入狀態與安裝路徑獨立。新增官方 1.8B／7B GGUF 安裝項目；30B-A3B 與 FP8 暫不相容，已停用。瀏覽或儲存設定不會自動載入。
- 各類小視窗可獨立設定沉浸模式、捲軸與視窗陰影；文字縮放 10%–200%，小視窗取得焦點後支援 Ctrl+滾輪。預覽寬度只影響設定預覽。
- 具名樣式提供明確的更新／套用選項，統一懸浮提示；Windows 自動啟動改用目前使用者 Startup 資料夾的捷徑。
- 最近 16 次選框操作的時序摘要儲存在本機 `data/interaction-timing.json`。

通常選擇 **Standard**（RapidOCR、PDF／DOCX 執行環境），只需要桌面程式可選 **Core**。兩者均不含大型翻譯權重。解壓縮至可寫入資料夾後執行 `PaperBridge.exe`；升級前從系統匣退出舊程式，保留資料、執行環境和模型目錄。

88 項原生測試、69 個本地化介面狀態及選框／小視窗回歸檢查通過；本機回饋顯示停住後繼續拖曳已改善。HY-MT3 完整模型推論、多顯示器和各種 GPU 組合仍在驗證。此候選版尚未數位簽章。OCR／文件執行環境沿用首版已核對的構建，對應原始碼、授權與 SHA-256 隨版提供；PyMuPDF／MuPDF 部分適用 AGPL-3.0。

## 日本語

範囲選択と小窓での読みやすさを改善し、HY-MT3 を独立して管理できるようにしました。

- リアルタイム認識範囲は OS のドラッグ・サイズ変更を使用し、枠線を細い 4 辺に分離しました。左ボタンを押している間は、途中で止めてもフレームクロックを維持します。静止中の DOM 書き換えは行わず、ボタンを離すと停止し、範囲編集中は自動 OCR を待機させます。
- 再認識・再翻訳中も既存の文字を残し、成功後に置き換えます。待機メッセージは空の欄にだけ表示します。読書領域の説明ツールチップを削除し、右クリックメニューを一般的な編集操作に絞りました。
- HY-MT1.5 と HY-MT3 の設定、デバイス、読み込み状態、保存先を分離。公式 1.8B / 7B GGUF のインストール項目を追加しました。未対応の 30B-A3B・FP8 は無効です。閲覧や設定保存で自動的にモデルを読み込むことはありません。
- 小窓ごとの集中モード、スクロールバー、ウィンドウの影、10%–200% の文字サイズ、フォーカス中の Ctrl+ホイールに対応。プレビュー幅は設定画面だけに適用します。
- 名前付きスタイルの更新・適用操作とツールチップを改善。Windows の自動起動は、現在のユーザーの Startup フォルダーに置くショートカットを使用します。
- 直近 16 回の操作時間の概要は、ローカルの `data/interaction-timing.json` に保存します。

通常は RapidOCR と PDF・DOCX ランタイム付きの **Standard** を選びます。**Core** はデスクトップアプリのみです。どちらにも大容量の翻訳モデルは含まれません。書き込み可能なフォルダーに展開し、`PaperBridge.exe` を実行してください。更新前にシステムトレイから旧版を終了し、データ、ランタイム、モデルのフォルダーを保持してください。

ネイティブテスト 88 件、ローカライズ UI 69 状態、範囲選択・小窓の回帰検証が通過しました。利用者からドラッグ再開時の改善が報告されています。HY-MT3 の実モデル推論と複数モニター・GPU の組み合わせは検証中です。デジタル署名のないリリース候補版です。OCR・文書処理ランタイムは初回リリースの検証済みビルドを継続使用し、対応ソース、ライセンス、SHA-256 を同梱・併記します。PyMuPDF／MuPDF 部分には AGPL-3.0 が適用されます。

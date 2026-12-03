<p align="center"><img src="images/logo.png" width="104" height="104" alt="PaperBridge Logo"></p>
<h1 align="center">PaperBridge · 言語の壁を越えて研究を</h1>
<p align="center"><strong>Research beyond language barriers.</strong><br>読書、画面キャプチャー、専門用語の翻訳を支援するデスクトップアプリ。</p>
<p align="center">ローカル翻訳には主に <strong>HY-MT1.5</strong> を使用します。<br>公式の 1.8B／7B GGUF モデルは必要に応じて別途ダウンロードします。</p>
<p align="center"><a href="../README.md">简体中文</a> · <a href="README.en.md">English</a> · <a href="README.zh-Hant.md">繁體中文</a> · <a href="README.ja.md"><strong>日本語</strong></a></p>
<p align="center"><a href="https://github.com/qia7767/PaperBridge/releases"><strong>Download · 下载 · 下載 · ダウンロード</strong></a> · <a href="RELEASE_NOTES.md">Release notes</a> · <a href="https://github.com/qia7767/PaperBridge/issues">Feedback</a></p>

![PaperBridge feature overview: translation, OCR, live regions, terminology and memory](images/overview.svg)

## 機能

- テキスト、スクリーンショット、選択テキスト、貼り付けた画像の翻訳と OCR。
- 指定した画面範囲のリアルタイム翻訳。手動実行と一定間隔での自動実行に対応。
- HY-MT GGUF・Argos のローカルエンジン、オンラインサービス、カスタム API プリセット。
- 用語集、保存した訳文を再利用する翻訳メモリ、ポップアップごとに独立した直近の文脈。
- 3 種類のポップアップを個別に設定。ツールバーの並べ替え、集中モード、名前付きスタイルプリセット、ダークモード。
- フォント、文字色、背景、枠線の調整。カラーピッカーと画面の色の取得。設定変更の取り消しとやり直し。
- 用語集と履歴のページ表示、ダウンロードの一時停止・再開、モデルのチェックサム検証。

## 0.2.0-rc.1 の更新

**HY-MT1.5 / HY-MT3** の設定を分離し、HY-MT3 の 1.8B / 7B GGUF インストール項目を追加しました。HY-MT3 の実モデルでの推論は検証中です。未対応の 30B-A3B・FP8 項目は無効になっています。範囲のドラッグを一度止めて再開したときの応答、再翻訳中の既存訳文の保持、小窓のスタイルと保存操作も改善しました。[リリースノート](RELEASE_NOTES.md)をご覧ください。

## 使い始めるには

現在、動作確認の対象は Windows x64 です。ポータブル ZIP を書き込み可能なフォルダーに展開し、`PaperBridge.exe` を実行します。Microsoft Edge WebView2 Runtime が必要です。

**Core 版**にはデスクトップアプリが含まれます。オンライン／API によるテキスト翻訳は、別の Python ランタイムなしで使用できます。RapidOCR や文書処理を使う場合は、対応するランタイムを実行ファイルと同じ場所の `runtime/` に配置してください。Core 版だけではすべてのオフライン機能を利用できません。

**Standard 版**には RapidOCR と PDF・DOCX 処理用ランタイムが含まれ、通常はこちらを選びます。大容量の翻訳モデルは別途ダウンロードします。ライセンスとモデルの出典を同梱し、対応ソースとビルド手順を同じ [GitHub Release](https://github.com/qia7767/PaperBridge/releases) で提供します。PyMuPDF／MuPDF 部分には AGPL-3.0 が適用されます。[ランタイムのライセンスとビルド手順](RUNTIME_BUILD.md)をご確認ください。

大容量モデルは別途ダウンロードします。「設定 → モデル管理」でモデルと推論エンジンをインストールし、「翻訳と OCR」でデバイスを選んでモデルを読み込みます。モデルやデバイスの一覧を閲覧するだけでは読み込みは始まりません。GPU を使うには、対応バックエンドと十分な空き GPU メモリが必要です。

表示言語は「設定 → 一般」で変更できます。翻訳方向とは独立した設定です。方向を固定すると、ポップアップを再利用しても言語の組み合わせを保持します。「今すぐ翻訳」は現在の設定、文脈、利用可能な保存済み訳文を使用します。「再翻訳」は翻訳キャッシュと翻訳メモリを使わず、この小窓の直近の文脈を消去し、選択した用語集を保持して翻訳します。

![PaperBridge reading workflow](images/workflow.svg)

## プライバシーと開発

ローカルエンジンは必要なコンポーネントのインストール後、オフラインで動作します。オンラインサービスには翻訳対象の文字や画像が送信されます。プロンプト対応 API には、一致する用語や、有効にした直近の文脈も送信される場合があります。個人設定、履歴、用語集を公開しないでください。API キーは OS の資格情報ストアで管理します。

[ビルドと検証](../BUILD.md)、[用語集と翻訳メモリ](../TERMINOLOGY.md)、[プライバシー](PRIVACY.md)、[リリース準備](RELEASING.md)も参照してください。

メンテナー：[qia7767](https://github.com/qia7767/)。本アプリは [ClicknTranslate](https://github.com/jabrailkhalil/clickntranslate) を参考にし、一部を改変しています。ソースコードは [GPL-3.0](../LICENSE) で提供します。依存コンポーネントとモデルには、それぞれのライセンスが適用されます。[サードパーティーの情報](THIRD_PARTY_NOTICES.md)をご確認ください。

3 種類の小窓で Ctrl+Enter を共通に使います。別のグローバルショートカットは初期設定で Ctrl+Alt+Enter です。最後に操作した小窓、またはすべてのリアルタイム翻訳小窓を対象にできます。同じ小窓で範囲を選び直すほか、複数の範囲を個別に監視できます。対応する設定を有効にすると、種類ごとに最後に閉じた小窓の位置と設定を復元します。プレビュー幅は設定画面の表示だけに適用します。

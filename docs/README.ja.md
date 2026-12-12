<p align="center">
  <img src="images/logo.png" width="112" height="112" alt="PaperBridge 研译 Logo">
</p>
<h1 align="center">研译 · PaperBridge</h1>

<p align="center"><strong>言語の壁を越えて研究を。</strong><br>Research beyond language barriers.</p>
<p align="center">
  <a href="https://github.com/qia7767/PaperBridge/releases/latest"><img src="https://img.shields.io/github/v/release/qia7767/PaperBridge?label=release&amp;color=2563eb" alt="Latest stable release"></a>
  <img src="https://img.shields.io/badge/Windows-x64-2563eb" alt="Windows x64">
  <a href="../LICENSE"><img src="https://img.shields.io/badge/Source-GPL--3.0-5267b8" alt="Source license: GPL-3.0"></a>
</p>
<p align="center"><a href="../README.md">简体中文</a> · <a href="README.en.md">English</a> · <a href="README.zh-Hant.md">繁體中文</a> · <a href="README.ja.md"><strong>日本語</strong></a></p>
<p align="center">
  <a href="https://github.com/qia7767/PaperBridge/releases/latest"><strong>ダウンロード / Download</strong></a> ·
  <a href="RELEASE_NOTES.md">リリースノート</a> ·
  <a href="https://github.com/qia7767/PaperBridge/issues">フィードバック</a>
</p>

PaperBridge は、論文や日常の読書に使えるデスクトップ翻訳アプリです。テキスト翻訳、スクリーンショット OCR、画面領域のリアルタイム翻訳、専門用語集をまとめて扱えます。表示言語は簡体字中国語、繁体字中国語、英語、日本語に対応しています。

ローカル翻訳には主に **HY-MT** を使用します。

Local translation powered primarily by **HY-MT**.

![HY-MT3 と GPU による英中翻訳。下部にはスクリーンショット翻訳、OCR、全画面翻訳、リアルタイム翻訳の入口](images/app-main.png)

## 目次

- [ダウンロードと導入](#ダウンロードと導入)
- [使い方](#使い方)
- [機能](#機能)
- [対応プラットフォーム](#対応プラットフォーム)
- [ソースからのビルド](#ソースからのビルド)
- [よくある質問](#よくある質問)
- [ライセンスと謝辞](#ライセンスと謝辞)

## ダウンロードと導入

**初めて使う場合は [Standard ポータブル版](https://github.com/qia7767/PaperBridge/releases/download/v0.3.2/PaperBridge-0.3.2-windows-x64-Standard.zip)** を選んでください。[最新リリース](https://github.com/qia7767/PaperBridge/releases/latest) と [リリースノート](RELEASE_NOTES.md)も参照できます。

| パッケージ | 内容 | 用途 |
| --- | --- | --- |
| **Standard · Windows x64** | デスクトップアプリ、RapidOCR、PDF/DOCX ランタイム | スクリーンショット OCR や文書処理を含む通常の利用 |
| **Core · Windows x64** | 上記の Python ランタイムを含まないアプリ | オンライン/API テキスト翻訳、または対応ランタイムを導入済みの場合 |

1. ZIP 全体を書き込み可能なフォルダーに展開し、`PaperBridge.exe` を実行します。
2. **Microsoft Edge WebView2 Runtime** が必要です。
3. ローカル翻訳を使う場合は「設定 → モデル管理」でモデルと推論エンジンを導入し、「翻訳と OCR」でモデルとデバイスを選びます。

大容量モデル、任意の HY-MT/PaddleOCR 推論エンジン、個人設定、用語集データはどちらにも含まれません。Core 単体ですべてのオフライン機能は使えません。対応ランタイムは実行ファイルと同じ場所の `runtime/` に配置します。[導入とリリースの詳細](RELEASING.md)をご覧ください。

## 使い方

テキストを入力または貼り付け、言語の組み合わせを選んで翻訳します。メイン画面の入口からスクリーンショット翻訳、OCR、全画面翻訳、リアルタイム翻訳を開けます。PDF/DOCX の翻訳には文書ワークスペースを使います。

| 操作 | 初期ショートカット |
| --- | --- |
| スクリーンショット翻訳 | `Ctrl+Alt+T` |
| 選択テキストの翻訳 | `Ctrl+Alt+Q` |
| リアルタイム翻訳領域の選択 | `Ctrl+Alt+G` |
| フォーカス中の小窓で現在の処理を実行 | `Ctrl+Enter` |
| グローバルに領域を撮影・認識・翻訳 | `Ctrl+Alt+Enter` |
| フォーカス中の小窓で文字を拡大・縮小 | `Ctrl+マウスホイール` |

グローバルショートカットは変更できます。即時撮影の対象は、最後に操作した小窓またはすべてのリアルタイム小窓から選べます。位置の記憶を有効にすると、種類ごとに最後に閉じた小窓のサイズ、位置、設定を復元します。

ポータブルデータはアプリのフォルダーに保存されます。ローカルモデルは導入後にオフラインで利用できます。オンラインサービスには送信した翻訳内容が渡ります。API キーは OS の資格情報ストアを使います。[プライバシー](PRIVACY.md)をご確認ください。

## 機能

### 読書を支える翻訳小窓

テキスト、選択内容、スクリーンショット、貼り付け画像を翻訳できます。用語集で専門語を統一し、確認した訳文を翻訳メモリに保存できます。任意の直近の文脈は小窓ごとに独立し、再翻訳や小窓を閉じる操作で消去します。

集中モードでは通常のツールバーを隠し、原文と訳文の表示領域を広く使えます。

![集中モードの小窓で英語の原文と中国語の訳文を並べて表示](images/popup-immersive.png)

### 複数の画面領域をリアルタイム翻訳

選択した領域を手動で認識・翻訳するほか、一定間隔での自動認識も可能です。同じ小窓で領域を選び直すことも、複数の領域を個別に監視することもできます。認識枠は表示、移動、サイズ変更に対応します。

![上部に認識領域、下部に OCR 原文と訳文を表示するリアルタイム翻訳](images/live-translation.png)

ゲームの会話にも使えます。セリフの領域を選択すると、独立した集中モードの小窓で訳文を読めます。

![ゲームのセリフ領域を選択し、右上の集中モード小窓に訳文を表示するリアルタイム翻訳](images/live-translation-game.png)

背景を透明にした小窓なら、ゲーム画面を見ながら原文と訳文を比較できます。対訳ハイライトも併用できます。

![ゲーム画面に重ねた透明な翻訳小窓。中国語と日本語の対照表示、対訳ハイライト、下部の認識領域](images/live-translation-transparent.png)

### 必要なローカルモデルを管理

HY-MT1.5 と HY-MT3 を別々に管理し、CPU/GPU と CPU スレッド数を選べます。検索、インストール状態の絞り込み、ダウンロードの一時停止・再開、SHA-256 検証に対応します。一覧を開くだけでは大容量モデルを読み込みません。

OCR は RapidOCR、Tesseract、EasyOCR、Windows OCR、任意の PaddleOCR-VL-1.8 に対応します。PaddleOCR の GGUF と元の BF16/Safetensors では異なるバックエンドを使います。[PaddleOCR の導入](PADDLEOCR-VL.md)を参照してください。Argos、オンライン翻訳サービス、カスタム API プリセットも利用できます。

![HY-MT3 のモデル管理画面。量子化形式、実行デバイス、CPU スレッド数、導入状態を表示](images/model-manager-hymt3.png)

詳しくは [モデルとデバイス](../HYMT-MODELS.md)をご覧ください。対応状況と必要なエンジンは実際の一覧に従います。GPU 推論には十分な空き VRAM も必要です。

### 3 種類の小窓を個別に設定

翻訳、OCR、リアルタイム翻訳の小窓に、それぞれツールバーとスタイルを設定できます。集中モード、フォント、文字・背景・枠線の色と不透明度、スクロールバー、影、スタイルごとの対訳ハイライトを調整できます。プレビュー幅は設定画面の表示だけに適用します。

![小窓のスタイル設定。ライブプレビュー、名前付きプリセット、対訳ハイライト、フォントと色の調整](images/popup-style-settings.png)

用語集と翻訳メモリは [用語集の説明](../TERMINOLOGY.md)も参照してください。

## 対応プラットフォーム

正式リリースと動作確認の対象は **Windows x64** です。デスクトップ側は Tauri と Rust、OCR と文書処理は独立したランタイムを使用します。任意のモデルバックエンドにはそれぞれハードウェア要件があります。他 OS の状況は [移植状況](../PORTABILITY.md)をご覧ください。

## ソースからのビルド

Rust、Visual Studio C++ ビルドツール、Windows SDK、WebView2、Python 3.11+ を用意し、リポジトリのルートで実行します。

```powershell
python scripts/build_locales.py
python scripts/build_toolbar_defaults.py
python scripts/build_settings_windows.py
cargo build --release --locked --manifest-path src-tauri/Cargo.toml
```

独立した OCR/文書ランタイム、依存関係、検証手順は [ビルド手順](../BUILD.md)、対応ソースは [RUNTIME_BUILD](RUNTIME_BUILD.md)をご覧ください。公開ビルドでは `test-harness` を有効にしないでください。

## よくある質問

**新しい PC でモデル選択欄が空なのはなぜですか？**

導入済みのモデルを表示するためです。モデル管理から必要なモデルとエンジンを導入してください。初回起動時の用語集フォルダーも空です。

**モデルのダウンロードにプロキシを使えますか？**

Windows のシステムプロキシ設定と、起動時の `HTTP_PROXY`/`HTTPS_PROXY` に対応します。有効にした後はトレイから完全に終了し、再起動してください。HTTP/混合ポートを使います。専用のプロキシ設定画面は現在ありません。

**翻訳するたびにモデルを読み込み直しますか？**

「翻訳と OCR → モデルの自動解放」で方式を選べます。必要時に読み込んだモデルにはこの設定が適用されます。手動または起動時に読み込んだモデルは、手動で解放するかアプリを終了するまで常駐します。

## ライセンスと謝辞

一部機能の設計は [ClicknTranslate](https://github.com/jabrailkhalil/clickntranslate) を参考にしています。PaperBridge のソースは [GPL-3.0](../LICENSE) で提供します。モデルと依存コンポーネントにはそれぞれのライセンスが適用されます。

Standard に含まれる PyMuPDF/MuPDF 部分には AGPL-3.0 が適用されます。リリースには対応ソース、ライセンス情報、SHA-256 チェックサムを用意しています。[NOTICE](../NOTICE.md)、[サードパーティーの情報](THIRD_PARTY_NOTICES.md)、[ランタイムのライセンスとビルド](RUNTIME_BUILD.md)も参照してください。

メンテナー：[qia7767](https://github.com/qia7767/)。不具合と提案は [Issues](https://github.com/qia7767/PaperBridge/issues) へお寄せください。

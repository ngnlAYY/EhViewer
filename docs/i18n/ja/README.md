<!-- Translates README.md ee96701a8378 -->
# EhViewer

[English](../../../README.md) · [简体中文](../zh-CN/README.md) · [繁體中文](../zh-TW/README.md) · **日本語** · [한국어](../ko/README.md)

Android 向けの非公式 E-Hentai・ExHentai アプリです。Rust 製のコアの上に Compose Multiplatform の UI を載せています。外観、操作感、使い方は、オリジナルの Android アプリ EhViewer にできるだけ合わせています。

| リスト | グリッド | ギャラリー | ドロワー |
| --- | --- | --- | --- |
| <img src="../../../client/android/src/test/screenshots/gallery_list/list_detail.png" alt="ギャラリーのリスト表示" width="190"> | <img src="../../../client/android/src/test/screenshots/gallery_list/list_grid.png" alt="ギャラリーのグリッド表示" width="190"> | <img src="../../../client/android/src/test/screenshots/gallery_detail/compact_detail.png" alt="ギャラリーページ" width="190"> | <img src="../../../client/android/src/test/screenshots/drawer/dark.png" alt="中国語表示・ダークテーマのドロワー" width="190"> |

これらの画像は、UI テストがビルドのたびに比較対象とするスクリーンショットです。そのため、表紙はテストパターンになっています。

## 機能

- **ブラウズ**: ホーム、購読、人気のギャラリー、トップリスト、お気に入り、履歴を閲覧できます。フィルター、画像、保存したクイック検索を使って検索でき、アップローダー、タイトル、タグ、コメントをブロックできます。
- **詳しく見る**: 投票と翻訳に対応したタグ、評価、コメント、プレビュー、Torrent、アーカイブ、ギャラリーの新しいバージョンを確認できます。
- **読む**: 1 ページずつ、または縦に連続表示して読めます。タップゾーン、音量ボタン、カラーフィルター、境界線のクロップに対応しています。リーダーでは、サイトのギャラリー、ダウンロードしたギャラリー、端末内のアーカイブ (ZIP/CBZ、RAR/CBR、7z/CB7、TAR/CBT) を開けます。パスワード付きのアーカイブにも対応しています。
- **どのページもきれいに表示**: JPEG、PNG、WebP、GIF、BMP、ICO に対応し、アニメーション GIF と WebP も再生できます。HEIC と AVIF は、Android がデコードできる環境で表示できます。ICC カラーを反映し、大きなページはデコードしながら縮小するため、メモリをあまり消費しません。
- **ダウンロード**: 選んだフォルダーに、ラベルで分類して、ページのファイルまたはメタデータ付きの CBZ アーカイブとして保存できます。アップローダーがギャラリーを差し替えた場合は、変更されたページだけをダウンロードします。
- **プライバシーを守る**: アプリのロック、設定によるスクリーンショットの抑制を備え、接続ではシステムのルート証明書だけを信頼します。
- **自然な使い心地**: ダイナミックカラー対応の Material 3 とブラックダークテーマを備えています。インターフェースは英語、ドイツ語、スペイン語、フランス語、日本語、韓国語、ノルウェー語、タイ語、トルコ語、簡体字中国語、繁体字中国語に対応しています。

## アプリの入手

Android 8.0 (API 26) 以降の `arm64-v8a`、`x86_64`、`armeabi-v7a` で動作します。[CI ワークフロー](../../../.github/workflows/ci.yml)は、プッシュのたびにこの 3 つの ABI 向けのデバッグ APK をビルドし、`ehviewer-rust-<commit>` という名前でその実行結果に添付します。自分でビルドする場合は、[ビルド](building.md)を参照してください。

アプリケーション ID は `moe.tarsin.ehviewer.rust` です。そのため、オリジナルのアプリを置き換えることなく、並べてインストールできます。

## ビルド方法

JDK 25、`rustup` で導入した Rust、Android SDK と NDK を用意したうえで、次を実行します。

```sh
./gradlew :android:assembleDebug   # build/android/ehviewer-rust.apk, arm64-v8a
```

正確なバージョン、その他の ABI、リリースビルドについては、[ビルド](building.md)を参照してください。

## リポジトリ構成

| パス | 内容 |
| --- | --- |
| `rust/` | アプリのライブラリ (`apps/ehviewer`、`libehviewer.so`)、その crate、パッチを当てた上流の crate、テストデータ |
| `client/` | Compose UI と生成されたバインディング (`shared/`)、Android アプリ (`android/`) |
| `gradle/build-logic/` | included build として組み込む Gradle ビルド。Cargo、バインディング、フォーマット、カバレッジ、APK 検証のプラグイン |
| `tools/` | パリティレーン (`parity/`) とワークスペースのゲート (`xtask/`、`cargo xtask`) |
| `docs/` | 以下のドキュメントとその翻訳 (`i18n/`) |

## ドキュメント

- [ビルド](building.md): 必要な環境、デバッグ APK とリリース APK、署名と公開。
- [アーキテクチャ](../../architecture.md): UI とコア、パッケージと依存の方向。
- [テスト](../../testing.md): コミット時のチェック、テストの階層、カバレッジ。
- [スタイル](../../style.md): フォーマット、命名、コメント、翻訳。
- [UI の取り決め](../../ui-parity.md): すべての画面とオリジナルとの対照。
- [ロードマップ](../../roadmap.md): 次のステップと、残っている実機での確認。

## コントリビュート

不具合の報告には [issue フォーム](../../../.github/ISSUE_TEMPLATE/bug-report.yml)を使ってください。変更は[チェック](../../testing.md#checks)を通過し、[スタイル](../../style.md)に従う必要があります。報告やログには、Cookie などの認証情報を絶対に含めないでください。

## ライセンス

GPL-3.0-or-later です。[LICENSE](../../../LICENSE) と [NOTICE](../../../NOTICE) を参照してください。

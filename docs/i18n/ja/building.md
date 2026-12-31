<!-- Translates docs/building.md 62661a34b4d6 -->
# ビルド

## 必要な環境

- `rustup` で導入した Rust `1.100.1` stable。`rust-toolchain.toml` が、コンポーネントと Android ターゲットを含めてこのバージョンに固定しています。
- JDK 25 LTS (`.java-version`)。`JAVA_HOME` から検出します。
- Android SDK 37、Build Tools 37.0.0、NDK r30 LTS (`30.0.16248370`)。SDK は Android の環境変数または `local.properties` から、NDK は `ANDROID_NDK_HOME` または SDK 配下の `ndkVersion` から解決します。
- Gradle は、ルートにある wrapper を使います。Gradle のタスクは Cargo を実行し、`gobley-uniffi-bindgen` 0.3.7 を一度だけ `.gradle/uniffi-bindgen/0.3.7/` にビルドします。

[チェック](../../testing.md#checks)には、次のものも必要です。

- パリティレーン用の Python 3.12 以降と C コンパイラ。
- `cargo xtask parity fetch` 用の `curl`。このコマンドは、レーンが使うバージョン固定の jar と ICU ([`tools/parity/inputs.json`](../../../tools/parity/inputs.json)) のうち、手元にないものをダウンロードします。チェックの中で、これらのファイルのためにネットワーク接続を必要とするのはこの手順だけです。
- Rust のカバレッジ用の cargo-llvm-cov 0.8.6 (`cargo install --locked cargo-llvm-cov --version 0.8.6`)。

## デバッグ APK

```sh
./gradlew :android:assembleDebug   # local checks (arm64-v8a)
./gradlew --no-daemon --max-workers=2 :android:assembleDebug -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a   # CI
```

APK は `build/android/ehviewer-rust.apk` に出力され、ローカルの Gradle デバッグ鍵で署名されます。インストールや起動は行いません。

`:android:assembleDebug` は `cargoBuild<Variant><Abi>` タスクを実行します。このタスクは、Cargo プロファイル `android-debug` で ABI ごとに `libehviewer.so` をビルドします。このプロファイルは dev プロファイルのチェックを有効にしたまま、外部の crate、コーデック、リーダー、アーカイブ処理を最適化します。`generateUniffiBindings` が Kotlin バインディングを書き出し、`client/android/` がマニフェスト、リソース、プラットフォーム側のクラスを追加します。

その後、`:android:verifyDebugApk` が、APK を上記の場所に公開する前に検査します。対象は、要求した ABI とちょうど一致するネイティブライブラリ (ELF ヘッダー、16 KiB アラインメント、JNI と UniFFI のエクスポート)、出所が判明している実体のある DEX クラス、ハッシュで照合する Maven アーティファクト、そして APK の識別情報、SDK レベル、マージ後の権限、エクスポートされたコンポーネント、ZIP アラインメント、署名です。期待値は `gradle/build-logic` の `ApkContract` にあります。

## リリース APK

```sh
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease   # arm64-v8a
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a
```

APK は `client/android/build/outputs/apk/release/android-release.apk` に出力されます。Cargo プロファイル `release` (fat LTO、コード生成ユニット 1 個、デバッグ情報なし) と、リソース圧縮を有効にした R8 (`client/android/proguard-rules.pro`、`res/raw/keep.xml`) でビルドします。`:android:verifyReleaseApk` は、ネイティブライブラリを検査し、あわせて、Rust のソースが名前で参照するすべてのクラスがリリースの DEX に残っていることを確認します。`EHVIEWER_RELEASE` を指定せずにビルドしたものは、デフォルトで CI 更新チャンネルを使用します。

### 署名

認証情報は、まず環境変数、次に Gradle プロパティ、最後に `local.properties` から取得します。

| 環境変数 | プロパティ |
| --- | --- |
| `EHVIEWER_RELEASE_STORE_FILE` | `ehviewer.release.storeFile` |
| `EHVIEWER_RELEASE_STORE_PASSWORD` | `ehviewer.release.storePassword` |
| `EHVIEWER_RELEASE_KEY_ALIAS` | `ehviewer.release.keyAlias` |
| `EHVIEWER_RELEASE_KEY_PASSWORD` | `ehviewer.release.keyPassword` |
| `EHVIEWER_RELEASE_STORE_TYPE` (省略可) | `ehviewer.release.storeType` |

キーストアのパスが相対パスの場合は、リポジトリのルートが起点になります。認証情報がない場合、ビルドは `.gradle/signing/release.keystore` にローカルのキーストア (PKCS12、RSA 4096、エイリアス `ehviewer`) を作成し、以後もそれを使います。

### 公開

公開するかどうかはプロジェクトの所有者が決めます。

1. `client/android/build.gradle.kts` の `versionCode` と `versionName` を上げます。Android は、より高い `versionCode` のアプリに低いものを上書きインストールすることを拒否します。
2. `EHVIEWER_RELEASE=1` を指定してリリース APK をビルドし、インストール済みのリリースと同じ鍵で署名します。Android は更新にこれを要求します。ビルドが自動で作成するキーストアは、1 台のマシンにしか存在しません。
3. `Cargo.toml` に書かれたリポジトリの release として APK を公開します。タグは `versionName` と 1 文字も違わないものにし、`v` は付けません。最新の release のタグがインストール済みのバージョン名と異なれば、更新機能は常にその release を提示します。
4. 各 APK アセットの名前に ABI (`arm64-v8a`、`x86_64`、`armeabi-v7a`) を入れます。更新機能は、名前にインストール済みビルドの ABI を含む最初のアセットを選び、なければ最初のアセットを選びます ([ehviewer-updater](../../../rust/crates/ehviewer-updater/README.md))。

アプリケーション ID `moe.tarsin.ehviewer.rust` では、オリジナルのアプリをアップグレードできません。

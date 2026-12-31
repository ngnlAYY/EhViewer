<!-- Translates docs/building.md 62661a34b4d6 -->
# 建置

## 環境需求

- 透過 `rustup` 安裝的 Rust `1.100.1` 穩定版；`rust-toolchain.toml` 固定了此版本及其元件與 Android 目標。
- JDK 25 LTS（`.java-version`），透過 `JAVA_HOME` 尋找。
- Android SDK 37、Build Tools 37.0.0 與 NDK r30 LTS（`30.0.16248370`）。SDK 的位置由 Android 環境設定或 `local.properties` 決定，NDK 則由 `ANDROID_NDK_HOME` 或 SDK 底下的 `ndkVersion` 決定。
- Gradle 由根目錄的 wrapper 提供。其工作（task）會執行 Cargo，並建置一次 `gobley-uniffi-bindgen` 0.3.7，放在 `.gradle/uniffi-bindgen/0.3.7/`。

[檢查](../../testing.md#checks)另外需要：

- Python 3.12 以上版本與一個 C 編譯器，供一致性比對流程使用。
- `curl`，供 `cargo xtask parity fetch` 使用：它會下載比對流程所固定版本的 jar 與 ICU（[`tools/parity/inputs.json`](../../../tools/parity/inputs.json)）中尚未存在的部分。整套檢查中，只有這個步驟需要為此連上網路。
- cargo-llvm-cov 0.8.6（`cargo install --locked cargo-llvm-cov --version 0.8.6`），用於 Rust 覆蓋率。

## 除錯版 APK

```sh
./gradlew :android:assembleDebug   # local checks (arm64-v8a)
./gradlew --no-daemon --max-workers=2 :android:assembleDebug -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a   # CI
```

APK 位於 `build/android/ehviewer-rust.apk`，以本機的 Gradle 除錯金鑰簽署。過程中不會安裝或啟動任何東西。

`:android:assembleDebug` 會執行各個 `cargoBuild<Variant><Abi>` 工作，以 Cargo 設定檔 `android-debug` 為每個 ABI 建置 `libehviewer.so`：保留 dev 設定檔的檢查，但外部 crate、編解碼器、閱讀器與壓縮檔處理部分會經過最佳化。`generateUniffiBindings` 產生 Kotlin 綁定，`client/android/` 則加入 manifest、資源與平台類別。

接著 `:android:verifyDebugApk` 會在 APK 發布到該位置之前進行檢查，項目包括：原生函式庫是否恰好涵蓋所要求的 ABI（ELF 標頭、16 KiB 對齊、JNI 與 UniFFI 匯出符號）、來源已知的真實 DEX 類別、依雜湊值核對的 Maven 構件，以及 APK 的識別資訊、SDK 版本等級、合併後的權限、匯出的元件、ZIP 對齊與簽章。預期值定義在 `gradle/build-logic` 的 `ApkContract` 中。

## 發布版 APK

```sh
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease   # arm64-v8a
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a
```

APK 位於 `client/android/build/outputs/apk/release/android-release.apk`：使用 Cargo 設定檔 `release`（fat LTO、單一 codegen unit、不含除錯資訊），並啟用 R8 與資源縮減（`client/android/proguard-rules.pro`、`res/raw/keep.xml`）。`:android:verifyReleaseApk` 會檢查原生函式庫，以及發布版 DEX 是否保留了 Rust 原始碼中指名的每個類別。未設定 `EHVIEWER_RELEASE` 的建置預設使用 CI 更新頻道。

### 簽署

簽署憑證資訊會先從環境變數讀取，其次是 Gradle 屬性，最後是 `local.properties`：

| 環境變數 | 屬性 |
| --- | --- |
| `EHVIEWER_RELEASE_STORE_FILE` | `ehviewer.release.storeFile` |
| `EHVIEWER_RELEASE_STORE_PASSWORD` | `ehviewer.release.storePassword` |
| `EHVIEWER_RELEASE_KEY_ALIAS` | `ehviewer.release.keyAlias` |
| `EHVIEWER_RELEASE_KEY_PASSWORD` | `ehviewer.release.keyPassword` |
| `EHVIEWER_RELEASE_STORE_TYPE`（選用） | `ehviewer.release.storeType` |

金鑰儲存庫的相對路徑以儲存庫根目錄為起點。若未提供憑證資訊，建置時會在 `.gradle/signing/release.keystore` 建立本機金鑰儲存庫（PKCS12、RSA 4096、別名 `ehviewer`），之後沿用。

### 發布

是否發布由專案擁有者決定。

1. 提高 `client/android/build.gradle.kts` 中的 `versionCode` 與 `versionName`。Android 不允許以較低的 `versionCode` 覆蓋安裝較高的版本。
2. 設定 `EHVIEWER_RELEASE=1` 建置發布版 APK，並以已安裝的發布版所使用的金鑰簽署，這是 Android 對更新的要求。建置時自動建立的金鑰儲存庫只存在於一台機器上。
3. 在 `Cargo.toml` 指定的儲存庫中，將 APK 作為一個 release 發布，其標籤必須與 `versionName` 逐字元相同，不得加上 `v`：只要最新 release 的標籤與已安裝版本的版本名稱不同，更新功能就會提供該 release。
4. 在每個 APK 附件的名稱中標明 ABI（`arm64-v8a`、`x86_64`、`armeabi-v7a`）。更新功能會取名稱中包含已安裝版本的 ABI 的第一個附件，若沒有則取第一個附件（[ehviewer-updater](../../../rust/crates/ehviewer-updater/README.md)）。

應用程式 ID `moe.tarsin.ehviewer.rust` 無法用來升級原版應用程式。

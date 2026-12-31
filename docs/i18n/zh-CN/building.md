<!-- Translates docs/building.md 62661a34b4d6 -->
# 构建

## 环境要求

- 通过 `rustup` 安装的 Rust `1.100.1` stable；`rust-toolchain.toml` 固定了该版本及其组件和 Android 目标。
- JDK 25 LTS（`.java-version`），通过 `JAVA_HOME` 查找。
- Android SDK 37、Build Tools 37.0.0 和 NDK r30 LTS（`30.0.16248370`）。SDK 根据 Android 环境变量或 `local.properties` 定位，NDK 则根据 `ANDROID_NDK_HOME` 或 SDK 下对应 `ndkVersion` 的目录定位。
- Gradle 由仓库根目录的 wrapper 提供。它的任务会运行 Cargo，并将 `gobley-uniffi-bindgen` 0.3.7 构建一次，放在 `.gradle/uniffi-bindgen/0.3.7/` 中。

运行[检查](testing.md#检查)还需要：

- Python 3.12 或更新版本以及一个 C 编译器，用于对照通道。
- `curl`，供 `cargo xtask parity fetch` 使用：它会下载对照通道固定版本的 jar 和 ICU（[`tools/parity/inputs.json`](../../../tools/parity/inputs.json)）中本地缺少的部分。各项检查中，只有这一步需要联网获取这些文件。
- cargo-llvm-cov 0.8.6（`cargo install --locked cargo-llvm-cov --version 0.8.6`），用于统计 Rust 覆盖率。

## 调试版 APK

```sh
./gradlew :android:assembleDebug   # local checks (arm64-v8a)
./gradlew --no-daemon --max-workers=2 :android:assembleDebug -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a   # CI
```

生成的 APK 是 `build/android/ehviewer-rust.apk`，用本地的 Gradle 调试密钥签名。此过程不会安装或启动任何东西。

`:android:assembleDebug` 会运行 `cargoBuild<Variant><Abi>` 任务，使用 Cargo 配置 `android-debug` 为每个 ABI 构建 `libehviewer.so`：该配置保留 dev 配置的各项检查，同时对外部 crate、编解码器、阅读器和压缩包处理进行优化。`generateUniffiBindings` 生成 Kotlin 绑定，`client/android/` 则加入清单、资源和平台类。

随后 `:android:verifyDebugApk` 会在 APK 发布到上述位置之前进行校验：原生库恰好对应所请求的 ABI（ELF 头、16 KiB 对齐、JNI 和 UniFFI 导出符号）、来源明确的真实 DEX 类、按哈希核对的 Maven 构件，以及 APK 的应用标识、SDK 级别、合并后的权限、导出组件、ZIP 对齐和签名。预期值定义在 `gradle/build-logic` 的 `ApkContract` 中。

## 发布版 APK

```sh
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease   # arm64-v8a
EHVIEWER_RELEASE=1 ./gradlew :android:assembleRelease -PnativeAbis=arm64-v8a,x86_64,armeabi-v7a
```

生成的 APK 是 `client/android/build/outputs/apk/release/android-release.apk`：使用 Cargo 配置 `release`（fat LTO、单个代码生成单元、无调试信息），并启用带资源压缩（resource shrinking）的 R8（`client/android/proguard-rules.pro`、`res/raw/keep.xml`）。`:android:verifyReleaseApk` 检查原生库，并确认发布版 DEX 保留了 Rust 源码中引用的每一个类。未设置 `EHVIEWER_RELEASE` 的构建默认使用 CI 构建更新频道。

### 签名

签名凭据依次从环境变量、Gradle 属性、`local.properties` 中读取：

| 环境变量 | 属性 |
| --- | --- |
| `EHVIEWER_RELEASE_STORE_FILE` | `ehviewer.release.storeFile` |
| `EHVIEWER_RELEASE_STORE_PASSWORD` | `ehviewer.release.storePassword` |
| `EHVIEWER_RELEASE_KEY_ALIAS` | `ehviewer.release.keyAlias` |
| `EHVIEWER_RELEASE_KEY_PASSWORD` | `ehviewer.release.keyPassword` |
| `EHVIEWER_RELEASE_STORE_TYPE`（可选） | `ehviewer.release.storeType` |

密钥库的相对路径从仓库根目录算起。如果没有提供凭据，构建会在 `.gradle/signing/release.keystore` 创建一个本地密钥库（PKCS12、RSA 4096、别名 `ehviewer`），此后一直沿用。

### 发布

是否发布由项目所有者决定。

1. 提高 `client/android/build.gradle.kts` 中的 `versionCode` 和 `versionName`。Android 不允许用较低的 `versionCode` 覆盖安装较高的版本。
2. 设置 `EHVIEWER_RELEASE=1` 构建发布版 APK，并用已安装的发布版所使用的密钥签名，这是 Android 对更新的要求。构建过程自动创建的密钥库只存在于一台机器上。
3. 在 `Cargo.toml` 指定的仓库中将 APK 作为一个 release 发布，其标签须与 `versionName` 逐字符相同，不得添加 `v`：只要最新 release 的标签与已安装版本的版本名称不同，更新器就会提示更新到该 release。
4. 在每个 APK 附件的名称中写明 ABI（`arm64-v8a`、`x86_64`、`armeabi-v7a`）。更新器取名称中包含已安装版本的 ABI 的第一个附件，若没有则取第一个附件（[ehviewer-updater](../../../rust/crates/ehviewer-updater/README.md)）。

应用 ID `moe.tarsin.ehviewer.rust` 无法用来升级原版应用。

<!-- Translates docs/testing.md 72515105141f -->
# 测试

## 检查

CI 工作流（`.github/workflows/ci.yml`）会运行下列命令。每次提交前都要先运行它们，其中单元测试运行两遍（第二遍不使用缓存）。

```sh
cargo fmt --all -- --check
cargo fmt --manifest-path tools/xtask/Cargo.toml -- --check
cargo xtask layout
cargo xtask names
cargo xtask docs
cargo clippy --locked --all-targets --manifest-path tools/xtask/Cargo.toml --target-dir target/xtask -- -D warnings
cargo test --locked --manifest-path tools/xtask/Cargo.toml --target-dir target/xtask
python3 -B -m unittest discover -s tools/parity/tests
./gradlew --no-daemon --max-workers=2 -p gradle/build-logic test
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
RUSTDOCFLAGS='-D warnings' cargo doc --locked --workspace --all-features --no-deps
cargo xtask parity fetch             # the lanes' pinned inputs
cargo xtask parity jvm-utf8          # also writes the oracle a test replays
cargo test --locked --workspace --all-features
cargo xtask licenses --check
./gradlew --no-daemon --max-workers=2 spotlessCheck :android:testDebugUnitTest checkKotlinCoverage
# Parity lanes
cargo xtask parity datastore-serializer
cargo xtask parity ktor-cookies
bash tools/parity/database-schema/verify.sh
python3 -B tools/parity/icu-like/verify.py
python3 -B tools/parity/java-regex/verify.py
python3 -I tools/parity/room-paging/verify.py
python3 -I tools/parity/room-delegate/export.py --check
python3 -I tools/parity/room-migrations/export.py --check
# Coverage: every production source with code at 95% lines and functions
cargo xtask coverage --run
```

本地检查只为 `aarch64-linux-android` 构建 Android 版本：用 `--target aarch64-linux-android` 和 NDK 编译器运行 Android Clippy，并构建 arm64-v8a APK。CI 工作流则为三种 ABI 运行 Android Clippy 并构建 APK。

CI 在每次推送时都会运行这两项覆盖率检查。在重写完成之前，新界面可以先于其测试合入；在测试补齐之前，它的文件无法通过这两项检查。

### 检查所比对的文件

- `rust/apps/ehviewer/licenses.tsv` 记录链接进应用的每个 Rust crate 的确切版本；APK 在 `META-INF/licenses/` 下附带这些 crate 的许可证文本、应用的 [LICENSE](../../../LICENSE) 和 [NOTICE](../../../NOTICE)，以及 libwebp 的许可证。依赖更新改动了 `Cargo.lock`，或者 `LICENSE`、`NOTICE` 有改动时，都要接着运行 `cargo xtask licenses`。
- `client/android/src/test/screenshots` 存放主题、共享组件和各个界面的 Roborazzi 截图。Gradle 测试任务以零容差校验它们，并与原版的截图进行比较；原版截图通过 `tools/parity/tools/original.py` 从提交 `11c2e80c3` 读取（克隆的仓库中需要有该提交）。截图有变化时，用 `-Proborazzi.test.verify=false -Proborazzi.test.record=true` 重新录制。
- `docs/i18n` 存放[译文](style.md#翻译)。英文文档改动后，在译文跟进之前 `cargo xtask docs` 会一直失败。
- `ehviewer-preferences` 的测试回放一个 JVM 参照程序的输出，该输出由 `cargo xtask parity jvm-utf8` 根据 `cargo xtask parity fetch` 获取的输入生成。`ehviewer-data` 的测试回放已提交到仓库的 `tools/parity/java-regex/expected.tsv`。

## 测试分层

- 单元测试放在代码旁的 `<module>/tests.rs` 中；集成测试放在所属包的 `tests/` 目录中，按名称导入该 crate。
- 测试离线运行、结果确定、可安全并行，不发起任何网络请求。多个 crate 共用的测试夹具放在 `rust/test_data/`。
- 测试名称描述行为。
- 界面逻辑通过其类型化 API 测试：构造状态，施加操作，断言副作用和视图。
- Compose 界面用 Robolectric 测试（`client/android/src/test`），输入是测试构造的视图数据和一个假的 `ShellSession`；Rust 库不会在宿主机上加载。
- [对照通道](../../../tools/parity/README.md)以原版应用的源码、JVM 参照程序和固化的记录为依据检查行为。
- 凭据绝不出现在测试输出或日志中。

## 覆盖率

凡是定义了函数或带有覆盖率记录的生产源文件，每个文件自身的行覆盖率和函数覆盖率都必须达到至少 95%。仅用于测试的模块和 `ehviewer-testing` 不计入统计；`tools/xtask/src/coverage.rs` 列出了豁免的仅能在设备上运行的文件，并逐一说明原因：

```sh
cargo xtask coverage --run
```

每个含有代码的 Kotlin 源文件在 Robolectric 测试下的行覆盖率都必须达到至少 95%（Kover）；`gradle/build-logic`（`KotlinCoverageVerifier`）豁免了 activity、进程级的 Rust 会话和图片请求，以及由 Rust 注册原生方法的 Java 类：

```sh
./gradlew checkKotlinCoverage
```

Kover 按文件报告行覆盖率；只含 `expect` 声明或无方法体接口的文件没有记录。

## 设备测试

最低 SDK 26 和目标 SDK 37 只是构建设置，不能当作在设备上验证过的证据。每次在设备上运行都需要重新取得许可；尚未完成的设备检查列在[路线图](../../roadmap.md)中。凭据绝不能经过日志；见[输入门禁](../../ui-parity.md#android-input-gates)。

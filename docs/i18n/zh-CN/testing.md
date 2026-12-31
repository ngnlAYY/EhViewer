<!-- Translates docs/testing.md 02c359354cd1 -->
# 测试

## 检查

```sh
cargo xtask check                  # every check; the end names the failed ones
cargo xtask check layout clippy    # some of them
cargo xtask check --list
```

每次提交前都要先运行全部检查，单元测试还要不使用缓存再运行一遍：`cargo xtask check test` 和 `./gradlew :android:testDebugUnitTest --rerun`。

| 检查 | 运行的内容 |
| --- | --- |
| `format` | 对工作区和 `tools/xtask` 运行 rustfmt |
| `layout` | `cargo xtask layout`：[源码布局规则](architecture.md#源码布局规则)，以及实际构建的是否为 `rust/vendor` 中的 crate |
| `names` | `cargo xtask names`：[命名规则](style.md) |
| `docs` | `cargo xtask docs`：链接和译文 |
| `licenses` | `cargo xtask licenses --check` |
| `tools` | `tools/xtask` 的 Clippy 和测试，以及对照工具的测试 |
| `clippy` | 针对宿主机的 Clippy |
| `clippy-android` | 使用 NDK 编译器、针对 Android 的 Clippy |
| `rustdoc` | 各 crate 的文档，不允许有警告 |
| `test` | Rust 测试；先生成其中一部分测试要回放的 JVM 参照程序输出 |
| `parity` | [对照通道](../../../tools/parity/README.md)；先获取其固定版本的输入 |
| `coverage` | `cargo xtask coverage --run`：见[覆盖率](#覆盖率) |
| `build-logic` | `gradle/build-logic` 中 Gradle 插件的测试 |
| `client` | Kotlin 格式、包含截图的测试、覆盖率，以及调试版 APK 及其校验 |

这些检查的命令写在 `tools/xtask/src/check.rs` 中。CI 工作流（`.github/workflows/ci.yml`）在每次推送时运行全部检查，并带上 `--all-abis`：此时 `clippy-android` 和 `client` 会为三种 ABI 构建，否则只为 arm64-v8a 构建。运行检查所需的环境见[环境要求](building.md#环境要求)。

在重写完成之前，新界面可以先于其测试合入；在测试补齐之前，它的文件无法通过这两项覆盖率检查。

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

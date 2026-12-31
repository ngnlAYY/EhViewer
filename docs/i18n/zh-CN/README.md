<!-- Translates README.md ee96701a8378 -->
# EhViewer

[English](../../../README.md) · **简体中文** · [繁體中文](../zh-TW/README.md) · [日本語](../ja/README.md) · [한국어](../ko/README.md)

适用于 Android 的非官方 E-Hentai 和 ExHentai 应用：Rust 核心之上是 Compose Multiplatform 界面。它的外观、交互和用法都紧密沿袭原版 EhViewer Android 应用。

| 列表 | 网格 | 画廊 | 抽屉 |
| --- | --- | --- | --- |
| <img src="../../../client/android/src/test/screenshots/gallery_list/list_detail.png" alt="画廊列表" width="190"> | <img src="../../../client/android/src/test/screenshots/gallery_list/list_grid.png" alt="画廊网格" width="190"> | <img src="../../../client/android/src/test/screenshots/gallery_detail/compact_detail.png" alt="画廊详情页" width="190"> | <img src="../../../client/android/src/test/screenshots/drawer/dark.png" alt="中文界面、深色主题下的抽屉" width="190"> |

这些图片就是界面测试用来比对每个构建版本的截图，所以封面都是测试图案。

## 功能

- **浏览**主页、订阅、热门画廊、排行、收藏和历史。支持带过滤条件的搜索、图片搜索和已保存的快速搜索，还可以屏蔽上传者、标题、标签和评论。
- **细看详情**：带投票和翻译的标签、评分、评论、预览、种子、压缩包，以及画廊的较新版本。
- **阅读**时可逐页翻看或连续滚动，支持点按区域、音量键、滤镜和裁剪边缘。阅读器可以打开站点上的画廊、已下载的内容和设备上的压缩包：ZIP/CBZ、RAR/CBR、7z/CB7 和 TAR/CBT，带密码的也可以。
- **看清每一页**：支持 JPEG、PNG、WebP、GIF、BMP 和 ICO（包括 GIF 和 WebP 动画），以及 Android 能解码的 HEIC 和 AVIF。遵循 ICC 色彩配置；大图在解码时就缩小，因此占用内存很少。
- **下载**到自选文件夹，按下载标签分类，可保存为逐页文件，也可保存为带元数据的 CBZ 压缩包。上传者用新版本替换画廊后，只下载有变化的页面。
- **保护隐私**：应用锁、可按需禁止屏幕截图，网络连接只信任系统的根证书。
- **用着顺手**：支持动态配色的 Material 3、纯黑深色主题，界面语言有英语、德语、西班牙语、法语、日语、韩语、挪威语、泰语、土耳其语以及简体和繁体中文。

## 获取应用

应用可在 Android 8.0（API 26）及更高版本的 `arm64-v8a`、`x86_64` 和 `armeabi-v7a` 设备上运行。[CI 工作流](../../../.github/workflows/ci.yml)在每次推送时为这三种 ABI 构建调试版 APK，并以 `ehviewer-rust-<commit>` 为名附加到对应的那次运行中。如需自行构建，请参阅[构建](building.md)。

它的应用 ID 是 `moe.tarsin.ehviewer.rust`，因此会与原版应用并存安装，不会替换原版。

## 自行构建

备好 JDK 25、通过 `rustup` 安装的 Rust 以及 Android SDK 和 NDK 后：

```sh
./gradlew :android:assembleDebug   # build/android/ehviewer-rust.apk, arm64-v8a
```

具体版本要求、其他 ABI 和发布版构建见[构建](building.md)。

## 仓库结构

| 路径 | 内容 |
| --- | --- |
| `rust/` | 应用库（`apps/ehviewer`，即 `libehviewer.so`）、它的各个 crate、打过补丁的上游 crate 和测试数据 |
| `client/` | Compose 界面和生成的绑定（`shared/`），以及 Android 应用（`android/`） |
| `gradle/build-logic/` | 作为 included build 引入的 Gradle 构建：Cargo、绑定、格式化、覆盖率和 APK 校验插件 |
| `tools/` | 对照通道（`parity/`）和工作区门禁（`xtask/`，即 `cargo xtask`） |
| `docs/` | 下列文档及其译文（`i18n/`） |

## 文档

- [构建](building.md)：环境要求、调试版和发布版 APK、签名与发布。
- [架构](architecture.md)：界面与核心、各个包和依赖方向。
- [测试](testing.md)：提交前的检查、测试分层和覆盖率。
- [代码风格](style.md)：格式、命名、注释和翻译。
- [界面约定](../../ui-parity.md)：每个界面与原版的对照。
- [路线图](../../roadmap.md)：接下来的步骤和尚未完成的设备检查。

## 参与贡献

报告问题请使用[问题表单](../../../.github/ISSUE_TEMPLATE/bug-report.yml)。代码改动须通过[检查](testing.md#检查)并遵循[代码风格](style.md)。切勿在问题报告或日志中放入 Cookie 或其他凭据。

## 许可证

GPL-3.0-or-later；见 [LICENSE](../../../LICENSE) 和 [NOTICE](../../../NOTICE)。

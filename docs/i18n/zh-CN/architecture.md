<!-- Translates docs/architecture.md 343556b9c7fd -->
# 架构

整个仓库是一个 Cargo 工作区：Compose Multiplatform 界面之下是 EhViewer 的 Rust 应用。

## 原则

- **应用就是 Rust。** 导航、界面状态、网络、持久化、设置、下载、后台工作、编解码器和压缩包处理都用 Rust 实现。Kotlin 和 Java 只负责界面和很薄的平台胶水代码。
- **先 Android，后 iOS。** 没有桌面目标，产品中也没有 JVM：Kotlin 运行在 ART 和 Kotlin/Native 上。只有 Gradle 构建需要 JDK。
- **以原版为参照。** 界面紧密沿袭原版 EhViewer Android 应用（[界面约定](../../ui-parity.md)），但代码是重新编写的，不是移植。原版的源码、资源和截图都从提交 `11c2e80c3` 读取，从不取自工作树。
- **界面逻辑是类型化的。** 状态是由调用方持有的公开结构体；动作是枚举，每个变体携带自己所需的数据；一步操作是 `fn update(&mut self, action: Action) -> Vec<Effect>`，与之配套的是 `fn view(&self) -> View`。Effect 只说明平台必须做什么，逻辑本身不执行其中任何一项。
- **输入在进入时检查。** 来自网络、文件、用户和平台的值都是如此。crate 之间没有序列化：Serde 只用于真正的 JSON、HTML 和文件格式。
- **不假装成功。** 未实现的函数绝不报告成功。数据升级需要有复制的测试数据、事务性迁移和恢复测试。
- **机密不进入错误和日志**：包括凭据、令牌和候选 URL。

## 界面层

```text
client/android/ (application module) --> client/shared/ (Compose UI, generated bindings) --> libehviewer.so
```

界面采用 Compose Multiplatform（Kotlin）和 Material 3，由仓库根目录的 Gradle 项目构建。`client/shared` 是 Kotlin Multiplatform 库：包含 `commonMain` 中的 Compose 界面，以及 `gobley-uniffi-bindgen` 通过 UniFFI 从 Rust 库生成的 Kotlin 绑定；`gradle/build-logic` 中的 Gradle 任务用 Cargo 构建该库并运行生成器。`client/android` 是 Android 应用：包含清单和资源、`MainActivity`、将未捕获异常交给 Rust 生成崩溃报告的 application 类，以及由 Rust 注册原生方法的 Java 平台类（下载服务、每日检查 worker、`WebView` 客户端、接收平台操作（effect）结果的类、快捷方式 activity）。iOS 目标在 `client/shared` 中声明，只能在 macOS 上构建。

Kotlin 只渲染视图数据和发送输入，不含任何业务逻辑。与 Rust 的边界是 `rust/apps/ehviewer` 的 `ffi` 模块：每次变化给出一份类型化快照，输入以调用方式传递，另有一个回调接口通知快照已变化。`libehviewer.so` 是进程中唯一的 Rust 库，包含各项服务、JNI 原生方法和 UniFFI 对外接口。除它之外，APK 只带有 JNA 的 `libjnidispatch.so` 和 AndroidX 的 `libandroidx.graphics.path.so`。这个对外接口就是导航器和应用根：它启动各项服务和导航器；它的快照包含返回栈（每个条目的 id 和类型化目的地）、抽屉（含 `ehviewer-i18n` 按设备语言区域提供的文字标签）和应用根的状态；输入包括抽屉操作、返回、intent、保存的返回栈和语言区域；当快照或某个条目的视图数据变化时，由监听器通知。`Appearance` 给出主题所用的设置（深色模式、纯黑深色主题、类别颜色适配），数据行携带分类徽标及其颜色，颜色来自 `ehviewer_domain::gallery_rules`。

### 各界面的对外接口

返回栈中的每个条目对应一个 `uniffi::Object` 句柄，它就是该界面对外的接口，通过条目的 id 查找，id 从不重复使用。`snapshot()` 返回由模型视图数据构建的记录，每项输入是一个方法，`entry_changed(entry)` 通知 Kotlin 重新读取。多个界面共有的部分（长按操作、搜索栏、账号按钮）各有自己的句柄。

- Rust 在收到输入后以及有内容送达模型时推进模型，从不依靠定时器。
- Kotlin 在界面进入组合时就地读取第一份快照，之后的快照都在默认调度器上读取。
- 长列表只传递自 Kotlin 所持修订版以来有变化的行（`RowPatch`）。
- 保存的返回栈是一份类型化的目的地记录，由 Kotlin 保存在平台的已保存状态中。
- 界面把提示交给 Rust，Rust 将其与外壳自身的提示一起排队；应用根在唯一的 snackbar 宿主中显示它们。

### 像素

图片以解码后的像素越过边界，每张只传一次，从不逐帧传递。所有图片的获取、磁盘缓存和解码都由核心完成，因此它的编解码器及其上限同样适用于已下载的画廊、压缩包条目和第二个平台。

- 缩略图：`Shell::images()` 以地址形式借出预乘的 RGBA，有效期到调用返回为止。界面在调用中构建位图，并保存在内存缓存中，缓存大小由 Rust 给出。
- 阅读器页面：静态页面在解码线程上交给界面的 `PageRenderer`，很长的页面按每条最多 4096 行分条。动画以及渲染器不接收的页面留在 Rust 中，在查看器绘制期间保持固定。缩放和平移是查看器自身的变换。

### 绑定与原生构建

`gobley-uniffi-bindgen` 根据该库的宿主机构建生成 Android（JNA）和 Kotlin/Native 的绑定，因为元数据在各个目标上都相同；生成的内容不会签入仓库。它将 `uniffi_bindgen` 固定在 0.29.4，所以 `uniffi` 也保持该版本。构建过程按它自带的 lockfile 将它安装到 `.gradle/uniffi-bindgen/`：如果把它作为工作区成员，这个从不随应用发布的工具就会把自己的依赖带进 `Cargo.lock` 和许可证清单。

运行 Cargo 的任务是 `gradle/build-logic` 中的类型化任务，没有任何第三方 Gradle 插件运行 Cargo。`client/android` 单独成为一个模块，是因为 AGP 9 不支持在同一模块中同时使用 `com.android.application` 和 `kotlin.multiplatform`。iOS 目标尚未构建过。

### 平台 `WebView`

登录页（`WebViewSignInScreen`）和站点页面（`SitePageScreen`，均在 `client/shared/.../ui` 中）的 `WebView` 及其 Cookie 由 Rust 适配器掌管；Compose 为该视图指定它在窗口中占用的区域；在站点页面上，该区域位于 Compose 绘制的顶栏和“应用”按钮下方。该视图浮在组合内容之上，因此当应用锁遮住窗口时，以及所在界面离开组合后，Compose 会给它一个空区域，从而将其隐藏。

### 主题与组件

`EhTheme`（`client/shared/.../ui/EhTheme.kt`）是采用原版配色的 Compose Material 3：Android 12 及更高版本使用动态配色，Android 8.1 到 11 使用 materialkolor 以壁纸颜色为种子生成的配色方案，其他情况使用基准深色方案和富有表现力（expressive）的浅色方案，并可通过设置让深色方案使用纯黑表面；字体排版和形状沿用 Material 3，动效方案采用 expressive 方案，空间位移动画也采用 effects 弹簧参数。平台相关部分通过 `expect/actual` 实现（`platformColorScheme`），设置来自 Rust（`Appearance`）。共享组件位于 `client/shared/.../ui/component`：它们接收可直接显示的文本和 Rust 的徽标表，不包含任何规则，其中有绘制内容的组件在 `client/android/src/test/screenshots` 下有 Roborazzi 基准截图。应用只附带 Material 的核心图标集；需要的扩展图标在 `EhIcons` 中绘制，因为扩展图标集会给 APK 增加数千个类。分类 chip 通过原版所用的 materialkolor 库中的 `Hct`，将 Rust 给出的徽标颜色与主题的主色容器进行调和，因为后者只存在于主题中。

设置界面位于 `client/shared/.../ui/settings`：包括偏好项控件（`Preferences.kt`）、页面及其对话框（`SettingsScreen.kt`、`SettingsParts.kt`）、屏蔽列表页面和许可证页面。页面渲染其句柄提供的 `SettingsSnapshot`，每个 `SettingsRow` 显示为一行，控件由其 `RowControl` 决定，并把每项输入发给句柄；标题、摘要、可见性和对话框都来自 Rust。

## 目录布局

```text
.
├── Cargo.toml            virtual workspace: members, dependency pins, lints, profiles, patches
├── Cargo.lock            the one lock (--locked)
├── rust/
│   ├── apps/ehviewer/    composition root; library ehviewer -> libehviewer.so, the UniFFI surface
│   ├── crates/           libraries, one bounded responsibility each
│   ├── vendor/           patched libwebp-sys, zip, lzma-rust2, sevenz-rust2
│   └── test_data/        offline fixtures several crates share
├── build.gradle.kts, settings.gradle.kts, gradle/, gradlew   the Gradle build and build-logic
├── client/
│   ├── shared/           Kotlin Multiplatform library: Compose UI and generated bindings
│   └── android/          Android application module: manifest, resources, activity, platform classes
├── tools/
│   ├── parity/           evidence lanes bound to the original application
│   └── xtask/            workspace gates and JVM parity runners (`cargo xtask`)
├── docs/                 this guide; translations (i18n/), README pictures (images/)
└── build/, target/       ignored outputs
```

## 包

| 包 | 职责 | 工作区依赖 |
| --- | --- | --- |
| [rust/apps/ehviewer](../../../rust/apps/ehviewer/README.md) | 组合根：应用服务、界面的 `ffi` 接口、Android 入口、适配器注入 | android, http, engine, data, spider, download, reader, image, thumbnail, updater, storage, preferences, database, net, effects, screens, domain, i18n, locks, screen-rules, signin |
| [ehviewer-android](../../../rust/crates/ehviewer-android/README.md) | Android 适配器：JNI 访问和主线程队列、应用目录和设备信息、平台 TLS 验证器的启动和证书库、WebView Cookie 管理器和登录页、文档存储和下载位置、前台下载服务、平台图片解码器、软件包安装调用、平台操作 | signin, http, net, data, image, spider, download, updater, effects, i18n, screen-rules, domain, locks |
| [ehviewer-i18n](../../../rust/crates/ehviewer-i18n/README.md) | 字符串目录：应用每一条字符串和复数形式的类型化键、按 Android 的编译方式编译的所有随附语言资源、格式化、CLDR 复数规则和语言区域解析，不依赖任何 UI 工具包 | 无 |
| [ehviewer-effects](../../../rust/crates/ehviewer-effects/README.md) | 界面请求的平台操作：`Effects` 端口、它的事件，以及各实现共用的规则 | domain, locks |
| [ehviewer-screen-rules](../../../rust/crates/ehviewer-screen-rules/README.md) | 无状态的界面决策规则和外壳状态机（`shell`、`lists`、`gallery`、`settings`） | domain |
| [ehviewer-screens](../../../rust/crates/ehviewer-screens/README.md) | 界面模型：外壳之上的返回栈、各界面的工作作用域、按票据分发的平台应答、保存的状态、应用根（登录门槛、抽屉、网址输入对话框），以及登录、`WebView` 登录、画廊列表（含搜索栏、搜索过滤条件和快速搜索）、图片搜索、画廊详情（含种子和压缩包列表）、画廊评论、进度、阅读器、下载、收藏、历史和设置界面（含屏蔽列表、我的标签、用户配置和许可证页面），不依赖任何 UI 工具包 | domain, screen-rules, net, effects, i18n, image, reader, signin, thumbnail, download |
| [ehviewer-signin](../../../rust/crates/ehviewer-signin/README.md) | 登录 reducer 和 `WebView` 登录页 | net, screen-rules |
| [ehviewer-database](../../../rust/crates/ehviewer-database/README.md) | Room 模式描述、打开委托、迁移 | 无 |
| [ehviewer-storage](../../../rust/crates/ehviewer-storage/README.md) | 通过捆绑的 SQLite 访问 Room 数据库 | database, domain |
| [ehviewer-preferences](../../../rust/crates/ehviewer-preferences/README.md) | DataStore 编解码器、单进程文件存储、JVM UTF-8 | locks |
| [ehviewer-domain](../../../rust/crates/ehviewer-domain/README.md) | 核心领域规则和共享约定（目录、画廊、下载、文件、列表、阅读器、搜索） | 无 |
| [ehviewer-net](../../../rust/crates/ehviewer-net/README.md) | URL 结构、请求、HTML/JSON 解析、Cookie、HTTP 决策 | domain |
| [ehviewer-http](../../../rust/crates/ehviewer-http/README.md) | HTTP 传输：带上 Cookie、默认请求头、超时和引擎决策来执行 `ehviewer-net` 的请求计划 | net, domain, locks |
| [ehviewer-engine](../../../rust/crates/ehviewer-engine/README.md) | 站点操作：规划、发送、决策、解析；返回类型化的页面或错误 | domain, net, http, i18n, locks |
| [ehviewer-data](../../../rust/crates/ehviewer-data/README.md) | 围绕引擎的数据服务：列表过滤和信息补充、历史、本地收藏、收藏状态事件、快速搜索、搜索记录、记住的界面状态、已知的画廊版本和限速的新版本检查、事件通知、每日检查的排期、会话控制器（登录、游客模式、退出登录、个人资料） | domain, net, engine, storage, preferences, locks |
| [ehviewer-spider](../../../rust/crates/ehviewer-spider/README.md) | 按画廊划分的页面抓取器：队列、工作线程、页面令牌、图片下载、下载目录和阅读缓存 | domain, net, http, engine, i18n, locks |
| [ehviewer-reader](../../../rust/crates/ehviewer-reader/README.md) | 基于 spider 和压缩包的阅读器页面加载器：页面状态、预加载窗口、解码图片缓存 | domain, spider, archive, image, locks |
| [ehviewer-thumbnail](../../../rust/crates/ehviewer-thumbnail/README.md) | 缩略图和图片加载器：类型化请求、磁盘缓存、网络获取、已下载的缩略图、图片解码 | domain, net, http, engine, spider, image, locks |
| [ehviewer-download](../../../rust/crates/ehviewer-download/README.md) | 下载管理器：下载列表和标签、队列状态、并发、恢复、监听事件、以数据表示的通知和服务决策、CBZ 压缩包和导出 | domain, net, engine, storage, preferences, spider, archive, locks |
| [ehviewer-updater](../../../rust/crates/ehviewer-updater/README.md) | 应用更新器：新版本发布检查及其间隔、安装包下载和暂存、APK 身份检查、以数据表示的安装 intent 和权限步骤 | domain, net, http, engine, archive, preferences |
| [ehviewer-archive](../../../rust/crates/ehviewer-archive/README.md) | CBZ 写入和校验，带上限控制的 ZIP、7z、RAR 和 TAR 读取 | codec-limits, locks |
| [ehviewer-image](../../../rust/crates/ehviewer-image/README.md) | 图片解码：页面和缩略图的所有格式、页面的两种渲染版本、裁剪边缘、颜色配置文件、动画，以及渲染器绘制的图片类型 | domain, locks |
| [ehviewer-codec-limits](../../../rust/crates/ehviewer-codec-limits/README.md) | 针对编解码器输入、按线程限定的内存分配上限 | 无 |
| [ehviewer-locks](../../../rust/crates/ehviewer-locks/README.md) | 在持有者 panic 后仍保留其值的 `Mutex` 加锁方式（`Locked::locked`） | 无 |
| [ehviewer-testing](../../../rust/crates/ehviewer-testing/README.md) | 测试共用的设施：回环 HTTP/1.1 服务器、假的画廊站点、临时目录；仅作为开发依赖 | 无 |

## 依赖方向

上表列出了每个包的工作区依赖，与各个 `Cargo.toml` 文件一致。`ehviewer-testing` 仅作为开发依赖。

- 逻辑 crate 不依赖任何 UI 工具包或平台 API。
- 平台 crate 实现端口，只由应用来组装。
- 只有 `rust/apps/ehviewer` 依赖 UniFFI 并安装日志记录器（`android_logger`）；各个库通过 `log` 门面记录日志。任何 crate 都不依赖应用。
- 每条规则只归一个 crate 所有，调用方使用它的类型化 API。
- 被两个或更多成员使用的第三方 crate，在 `[workspace.dependencies]` 中统一固定版本。

新增功能时，端口加在拥有相应逻辑的 crate 旁，适配器放在平台或存储 crate 中，接线只在 `rust/apps/ehviewer` 中完成。只有在职责已经实现时才新建 crate。

## 组合根

`rust/apps/ehviewer/src/services` 是构建应用各项服务的唯一位置（见它的 [README](../../../rust/apps/ehviewer/README.md)）。`Services::start` 在每个进程中运行一次，早于任何界面，返回一个 `Services` 值；进程级的持有者（`process()`）将同一个 `Services` 交给外壳的 `ffi` 接口、下载服务和每日检查 worker，无论进程由其中哪一个启动。所有平台相关的内容都经由 `Host` 端口进入：应用目录、Cookie 存储（Android 上是 `WebView` 的 Cookie 罐，宿主机上是内存 Cookie 罐）、下载位置（Android 上是文档树或路径，宿主机上是目录；下载管理器运行期间可以更改）以及设备日志。各个库通过构造函数接收协作对象，从不访问全局对象；数据库文件、设置文件以及宿主目录下的缓存归这些服务所有。`Data`、`Library` 和启动步骤共用同一个设置句柄。引擎把解析失败的响应体交给服务设置的接收端，当 `save_parse_error_body` 开启时，接收端将其写入宿主的 `parse_error` 目录。`start` 在修复步骤完成，且数据库、下载库、各加载器和缩略图加载器就绪后返回；会话恢复、标签词典刷新、下载元数据读取、报告目录裁剪、临时文件清除和每日事件检查则在服务运行时的后台任务中执行。一个已知画廊版本存储（`ehviewer-data`）充当引擎的接收端，它向下载库指出某个下载的早期版本，下载库再把这些版本中已存储的页面交给 spider；同一运行时的一个任务会删除用户选择替换掉的早期下载。`Services::judgements` 告诉界面新版本能否从这些下载中取用页面（`ehviewer-download::update`），缺失的页面令牌则以版本检查的节奏通过 spider 读取。下载界面和详情界面共用一个更新对话框（`ehviewer-screens::gallery_update`），它判断每一页能否取用，并像下载按钮那样开始下载新版本；其 Compose 组件位于 `client/shared` 的 `component/gallery` 中，输入经由条目的 `EntryUpdate` 对象传给 Rust。宿主还提供时区、平台图片解码器、下载服务的挂接、每日检查的调度器（设置变化时，`Changes::request_news` 重新安排或取消其任务；`ehviewer-data` 同时为 Android 调度器和宿主机规划每天的排期），以及界面请求的平台操作（`Services::effects`；需要等待用户的应答用 `Services::take_events` 一次性读取）；崩溃处理器（panic hook 和日志开关）由服务安装，Android 的 application 类通过 `record_crash` 将未捕获的 Java 异常交给它。

会话是 `ehviewer-data` 的单个 `SessionController`（`Services::session`），它建立在 `SessionStore` 之上，`services::session` 用设置文件和宿主的 `Identity`（身份 Cookie 及其删除和刷写）实现了后者。恢复会话、登录、游客模式、退出登录和刷新个人资料都经由它完成。

界面只能通过 `ehviewer-screens` 的端口（`Account`、`Lists`、`Searches`、`Details`、`Comments`、`Readers`、`Downloads`、`Favorites`、`Histories`、`Versions`、`Configuration`、`Filters`、`WebPages`、`Libraries`）访问服务，这些端口由 `Services` 实现。阅读器中静态页面的像素交给 `PageRenderer`（由界面传给 `Shell::start`），Rust 不保留任何像素。大尺寸页面只按查看器静止时在视口中实际绘制的内容解码（视口由界面告知其 `Reader`），排版时仍按完整尺寸；放大后的查看器通过 `Reader::page_sharper` 借用完整图像，该图像不做任何缓存。许可证页面显示 `rust/apps/ehviewer/licenses.tsv`，即 `cargo xtask licenses` 生成的依赖清单：它列出 `cargo tree` 为 `aarch64-linux-android` 链接的 crate（不含过程宏），其许可证和网页地址取自 `cargo metadata`。该命令还会把这些 crate 的许可证文本以及 `LICENSE` 和 `NOTICE` 的副本写入 APK 的资源（`--check` 用于比对）。

## 源码布局规则

`cargo xtask layout` 强制执行下列规则；它的测试位于 `tools/xtask/`。

- 根目录条目遵循显式的允许列表；不在预期内的受跟踪根文件或目录会被拒绝。
- 工作区成员恰好是 `rust/apps/*` 和 `rust/crates/*`。每个成员都有 `README.md`，并继承 `[lints] workspace = true`。
- crate 的 `src/` 根目录只放 `lib.rs` 或 `main.rs`。顶层模块是目录（`name/mod.rs`），嵌套的叶子模块是 `name.rs`。
- 不使用 `#[path]` 属性。集成测试放在所属包的 `tests/` 目录中。
- Rust 包内的目录名要表明职责；`common`、`helpers`、`misc`、`shared`、`util` 和 `utils` 会被拒绝。
- 工作区成员的 Rust 文件，其生产代码行数（第一个 `#[cfg(test)]` 模块之前）限制为每个文件 600 行，每个 `mod.rs` 500 行。首行以 `// Generated` 开头的文件不受限制，由各自的导出器检查。
- `rust/apps/`、`rust/crates/` 和 `client/` 下的目录最多直接包含 16 个生产源文件（`.rs`、`.kt`、`.java`，不含测试、生成产物和基准测试）。
- 这些上限没有例外。

## 对照证据通道

`tools/parity/` 下的各条通道按路径和哈希绑定源文件。原版应用的文件通过 `tools/parity/tools/original.py` 从提交 `11c2e80c3` 读取。数据库模式通道借助一个使用真实 crate 名称的测试装置 rlib，用 rustc 编译拥有该模式的模块。jvm-utf8 和 datastore-serializer 通道运行 JVM 参照程序，其语料由偏好设置的测试回放。移动被绑定的源文件时，须在同一提交中重新绑定对应的通道。

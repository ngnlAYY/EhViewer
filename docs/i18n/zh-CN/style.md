<!-- Translates docs/style.md c10e5dadabe8 -->
# 代码风格

## 格式化与 lint

- 使用仓库中的 `rustfmt.toml` 运行 `cargo fmt --all`。
- `[workspace.lints]` 将 `missing_docs`、`unsafe_code`、`rust_2018_idioms`、`unused_lifetimes` 以及 Clippy 的 `all` 和 `pedantic` 设为 deny。CI 以 `-D warnings` 运行 Clippy。抑制某项 lint 时，标注在范围最小的项上并说明理由；不使用整个 crate 范围的 allow。
- Rustdoc 以 `-D warnings` 构建。
- `./gradlew spotlessCheck` 要求 `client/shared`、`client/android` 和 `gradle/build-logic` 的 Kotlin 与 Gradle 源码符合 ktfmt 的 Google 风格。

## 命名

`cargo xtask names` 是命名门禁。名称应表明职责：它不接受 `common`、`helpers`、`manager`、`misc`、`util` 和 `utils` 作为模块名；`cargo xtask layout` 还不允许 Rust 包内出现名为 `shared` 的目录。在模块内部，优先使用短名称（`State`、`Action`、`View`、`Effect`、`Error`），不要重复模块名。

## 源码布局

适用 [architecture.md](architecture.md#源码布局规则) 中的规则：模块即目录，不使用 `#[path]`，文件行数不超过上限。

## 注释与文档

- 注释和文档用现在时说明代码做什么、为什么这样做。
- 只描述应用的现状：不写历史、旧代码路径、兼容或回退说明，不提及阶段或切片，不列待办事项。多余的代码和文字直接删除，而不是加注说明。
- 模块文档解释行为。公开项要有说明其约定的文档。
- README 要简短：这个 crate 做什么、有哪些模块和依赖、如何检查。
- 文字内容先用英文撰写。

## 翻译

- `docs/i18n/<language>/` 存放一种语言的译文，每个文件沿用源文件的名称：`README.md` 对应仓库的 README，其余对应 `docs/` 中的文档。每种语言都要有 README，其中链接到其他语言的 README 和已译成该语言的文档。
- 译文的标题和代码块与源文件一致；代码、命令、路径和名称保持原样。用词采用应用本身在该语言中的说法（`rust/crates/ehviewer-i18n/resources`）。
- 译文的第一行注明源文件及所译的版本。源文件改动后，在译文内容与之一致之前 `cargo xtask docs` 会一直失败；之后用 `cargo xtask docs --update` 记录新版本。同一项检查还会找出所有文档中的失效链接。
- 界面约定、路线图和各个包的 README 属于工作记录，保持英文。

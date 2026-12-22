[English](CONTRIBUTING.md) · **简体中文**

# 参与贡献

## 提交前的检查

CI（[`.github/workflows/ci.yml`](.github/workflows/ci.yml)）在每个拉取请求上运行下面这些检查，提交前在本地跑一遍：

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p bern-agent --features javascript,bern-script/quickjs
node --test crates/bern-script/tests/*.test.mjs crates/bern-backend-web/tests/*.test.mjs
node --test scripts/bern-watchdog.test.mjs
node scripts/bern-watchdog.mjs audit
```

修改助手的学习逻辑时，使用预设回复的模拟模型和内存存储，同时核对模型请求次数、审批事件和保存的流程。修改技能发现时，用进程内 CLI 测试大型目录、受限权限、只读子任务和关闭 IPC 的场景。检查七个生成器（包含 `bern-backend-qt`）为每个启用助手的引擎只嵌入一份开发者手册，并且不嵌入自动生成的 CLI Markdown。

GTK 运行时 `crates/bern-gtk` 不是工作区成员，要单独检查。它需要 GTK 4.14、libadwaita 1.5、libsoup 3 和 WebKitGTK 6 的开发包（Debian 与 Ubuntu 上是 `libgtk-4-dev libadwaita-1-dev libsoup-3.0-dev libwebkitgtk-6.0-dev`）：

```sh
cd crates/bern-gtk
cargo fmt --check
cargo clippy --all-features --all-targets -- -D warnings
cargo test --all-features
```

装了 GTK 4 和 libadwaita 时，`bern-backend-gtk` 的测试还会对生成的 Linux 应用做类型检查。

GPUI 运行时 `crates/bern-gpui` 同样不在根工作区中，需要单独检查（按当前操作系统将 `macos` 替换为 `linux` 或 `windows`；加上 `,md3e` 可一并校验 Material 3 Expressive `ui = "gpui-md3e"` 特性，加上 `,test-support` 以编译并运行无头 `#[gpui::test]` 测试集）：

```sh
cd crates/bern-gpui
cargo fmt --check
cargo clippy --features macos,test-support --all-targets -- -D warnings
cargo test --features macos,test-support
cargo clippy --features macos,md3e,test-support --all-targets -- -D warnings
cargo test --features macos,md3e,test-support
```

## 防回归看门狗

`scripts/bern-watchdog.mjs` 会扫描改动中的高危框架回归风险，包括未隔离的共享 Backdrop 或 Presenter 默认样式变更、覆盖页顶栏默认边距、窗口/全屏/标题栏拖拽区、焦点与滚轮调度、原生控件边界，以及意外泄露的具体应用名称或本机路径。提交前可按工作区或提交区间运行：

```sh
node scripts/bern-watchdog.mjs audit
node scripts/bern-watchdog.mjs audit --range origin/master...HEAD
```

使用 AI 编程工具参与贡献时，必须遵守 [`AGENTS.md`](AGENTS.md)，并在结束任务、提交或发起拉取请求前完成 [`.agents/skills/bern-regression-guard/SKILL.md`](.agents/skills/bern-regression-guard/SKILL.md) 中的 6 维盲审流程。

## 测试

Compose 的图片重试和滚动测试共用 JVM 测试工程配置。在 GitHub Actions 上，Gradle 先从 Google 托管的 Maven Central 镜像解析插件和依赖，再查主站。生成的 Android 工程沿用自身的仓库配置。

- 测试要在任何一台电脑上得到同样的结果。需要 Xcode、Android SDK 或 Windows SDK 的部分，在缺少工具链时只检查能检查的内容，不能因此失败。只需要工具路径的地方，像 `crates/bern-cli/tests/svg_targets.rs` 那样在测试里给一套空的工具目录。
- 生成器的改动，最好用测试检查生成的代码；能在本机编译生成结果的目标，测试会顺带编译它。
- 修改 Windows 生成代码时，检查并行和单任务构建，确保每个选中的前端只编译和链接一次。
- 修改 Qt Quick 窗口时，检查首次退出和等待确认时再次退出这两条路径。请求激活窗口时，使用 `QQuickWindow` 从 `QWindow` 继承的接口。
- 修改 Windows 启动流程时，分别在默认构建和设置了 `BERN_WINDOWS_STARTUP` 的构建中检查两个前端的首次显示、再次打开、键盘焦点、窗口图标、嵌套分栏、启动期间的窗口命令和手势卸载。

## 运行时文案

各运行时自己显示的文字只在 [`crates/bern-target-api/src/texts.rs`](crates/bern-target-api/src/texts.rs) 的 `FRAMEWORK_TEXTS` 里声明一次，并且要写全每一种框架语言。测试会检查每种语言都有译文，也会检查运行时和生成器用到的每个 `bern.*` 键都已声明。

## 提交信息

沿用仓库已有的写法：

```text
<type>(<scope>): <用英文小写写成的一句摘要>

<正文：为什么改、改了什么行为，必要时写清没有改什么>
```

- `type` 用 `feat`、`fix`、`refactor`、`test`、`docs`、`ci` 或 `style`；`scope` 是改动所在的部分，例如 `swiftui`、`gtk`、`qt`、`compiler`、`targets`，跨度大时可以省略。
- 摘要说明这次提交做了什么，读者不打开 diff 也能看懂。`1`、`macos适配` 这样的信息说明不了改了什么。
- 一次提交只做一件事；格式化、重构和行为改动分开提交。

## 文档

组件、属性或平台能力变化时，按 [Docs/README.md 的更新规则](Docs/zh-CN/README.md#更新规则) 同步参考文档与验收记录。

文档有英文与简体中文两种语言，改一篇时在同一次提交里改两种语言，`cargo test -p bern --test docs` 检查两边是否对应。

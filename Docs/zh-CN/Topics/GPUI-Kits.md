[English](../../Topics/GPUI-Kits.md) · **简体中文**

# GPUI UI 套件（GPUI Kits）

Bern 的 GPUI 桌面后端将**稳定的运行时宿主**（`bern-gpui`）与**可插拔视觉控件套件**（`GpuiKit`）彻底解耦。系统原生目标（`swiftui`、`winui3`、`gtk`、`qt`、`compose`）继续负责原生系统融入；GPUI 套件则允许应用以普通 Rust crate 依赖的方式引入独立设计语言或自定义视觉美学，无需修改 `bern-cli`，也无需改动上层 `ui!` 应用代码。

## 架构边界

- **宿主（`bern-gpui`）**：负责引擎 FFI 桥接、响应式 `Ctx`/`Model`/`Field`/`Act` 会话运行时、窗口生命周期、系统菜单栏、状态栏托盘、快捷键、焦点路由、媒体/WebPage/SVG/Canvas 宿主、`NativeView(gpui: "...")` 以及 `ui.inspect` / `ui.activate` / `ui.edit` IPC 操控通道。
- **套件（`GpuiKit`）**：纯 Rust crate，实现 `bern_gpui::kit` 导出的 15 个强类型域 trait（`ThemeKit`、`IconKit`、`ChromeKit`、`ControlKit`、`ContentKit`、`BehaviorKit`、`FormKit`、`LayoutKit`、`MenuKit`、`NavigationKit`、`OverlayKit`、`SearchKit`、`TableKit`、`ExtraKit` 与 `MiscKit`）。
- **内置参考套件**：
  - `default`（`bern_gpui::kit::DefaultKit`）：Bern 内置的 `bern-surface` 视觉规范。
  - `md3e`（`bern_gpui_md3e::Md3eKit`，位于 `crates/bern-gpui-md3e`）：独立的 Material 3 Expressive 参考套件 crate。

## 显式委托回退策略

15 个 `GpuiKit` 域 trait 刻意**不提供隐式默认实现**。第三方套件要么原生自绘某个域，要么通过 `bern_gpui::delegate_gpui_kit!` 显式将其委托给 `bern_gpui::kit::DefaultKit`：

```rust
use bern_gpui::kit::{GpuiKit, KitDescriptor};

#[derive(Default)]
pub struct MyStyleKit;

// 原生实现需要定制的域（例如 ThemeKit、ControlKit 等），
// 对暂未自绘或沿用默认风格的域显式委托给 DefaultKit：
bern_gpui::delegate_gpui_kit!(MyStyleKit, TableKit, FormKit);

impl GpuiKit for MyStyleKit {
    fn descriptor(&self) -> KitDescriptor {
        KitDescriptor {
            id: "my-style",
            name: "My Style",
            version: env!("CARGO_PKG_VERSION"),
            delegated_domains: &["table", "form"],
        }
    }
}
```

每个被委托的域都会由 [`bern audit`](Backend-Audit.md) 明确标出，避免出现“误以为已自绘实则隐式回退”的盲区。

## 套件清单（`bern-kit.toml`）

在第三方 GPUI 套件 crate 根目录放置 `bern-kit.toml`，供 `bern audit` 将声明信息与源码 AST 交叉核验：

```toml
id = "my-style"
name = "My Style"
version = "0.1.0"
entry = "my_style_kit::MyStyleKit"
color_source = "custom"
delegated_domains = ["table", "form"]
```

## 在 `Bern.toml` 中配置套件

在 `Bern.toml` 的 `[kits.<name>]` 节声明第三方 Rust 依赖，并在任意桌面端 `ui = "gpui"` 目标里用 `kit = "<name>"` 引用：

```toml
[kits.my_style]
package = "my-style-kit"
path = "../my-style-kit"
# 或使用 crates.io / Git 来源（version、path、git 三选一）：
# version = "0.1"
# git = "https://github.com/example/my-style-kit.git"
# rev = "0123456"
features = []
entry = "my_style_kit::MyStyleKit"

[targets.desktop_macos]
platform = "macos"
ui = "gpui"
kit = "my_style"

[targets.desktop_linux]
platform = "linux"
ui = "gpui"
kit = "my_style"
```

内置套件 `"default"` 与 `"md3e"` 可直接引用，无需额外声明 `[kits.*]`（`ui = "gpui"` 搭配 `kit = "md3e"` 与简写 `ui = "gpui-md3e"` 等价）。

## 缓存隔离与代码生成

| 套件配置 | 生成的 `main.rs` 启动入口 | 胶水工程构建缓存目录 |
| --- | --- | --- |
| 默认风格（`ui = "gpui"`，不填 `kit`） | `bern_gpui::run(...)` | `target/bern-glue-gpui` |
| 内置 MD3E（`ui = "gpui-md3e"` 或 `kit = "md3e"`） | `bern_gpui::run_with_kit::<bern_gpui_md3e::Md3eKit>(...)` | `target/bern-glue-gpui-md3e` |
| 第三方套件（`kit = "<name>"`） | `bern_gpui::run_with_kit::<entry>(...)` | `target/bern-glue-gpui-<slug>` |

在多个套件之间切换不会互相失效对方的 Cargo 编译缓存；执行 `bern eject` 时也会自动保留所选套件依赖及 `run_with_kit` 启动入口。

## 验收第三方套件

可使用 [`bern audit --kit <dir>`](Backend-Audit.md) 做全量体检，或在第三方套件自己的 `cargo test` 中直接调用 `bern_audit::assert_kit_conformance` 校验 15 域覆盖率、`*Props` 字段消费、`Control` 注册与离屏运行期契约。

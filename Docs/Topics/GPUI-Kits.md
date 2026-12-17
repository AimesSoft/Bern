**English** · [简体中文](../zh-CN/Topics/GPUI-Kits.md)

# GPUI UI Kits

Bern's GPUI desktop target separates the **stable runtime host** (`bern-gpui`) from the **visual component kit** (`GpuiKit`). System-native targets (`swiftui`, `winui3`, `gtk`, `qt`, `compose`) remain the default for OS integration, while GPUI kits let applications adopt independent design languages or custom aesthetics as ordinary Rust crate dependencies without touching `bern-cli` or rewriting application UI code.

## Architecture boundary

- **Host (`bern-gpui`)**: owns the engine FFI bridge, reactive `Ctx`/`Model`/`Field`/`Act` session runtime, window lifecycle, menu bar, status item, shortcuts, focus routing, media/WebPage/SVG/Canvas hosts, `NativeView(gpui: "...")`, and the `ui.inspect` / `ui.activate` / `ui.edit` IPC control channel.
- **Kit (`GpuiKit`)**: a pure Rust crate implementing the 15 strongly-typed domain traits exported by `bern_gpui::kit` (`ThemeKit`, `IconKit`, `ChromeKit`, `ControlKit`, `ContentKit`, `BehaviorKit`, `FormKit`, `LayoutKit`, `MenuKit`, `NavigationKit`, `OverlayKit`, `SearchKit`, `TableKit`, `ExtraKit`, and `MiscKit`).
- **Built-in reference kits**:
  - `default` (`bern_gpui::kit::DefaultKit`): Bern's built-in `bern-surface` visual specification.
  - `md3e` (`bern_gpui_md3e::Md3eKit`, in `crates/bern-gpui-md3e`): standalone Material 3 Expressive reference kit crate.

## Explicit delegation policy

The 15 `GpuiKit` domain traits deliberately provide **no implicit default method bodies**. A third-party kit either implements a domain natively or explicitly delegates it to `bern_gpui::kit::DefaultKit` via `bern_gpui::delegate_gpui_kit!`:

```rust
use bern_gpui::kit::{GpuiKit, KitDescriptor};

#[derive(Default)]
pub struct MyStyleKit;

// Implement custom domains natively (for example ThemeKit, ControlKit, ...)
// and explicitly delegate unfinished or unchanged domains to DefaultKit:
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

Every delegated domain is surfaced explicitly by [`bern audit`](Backend-Audit.md) so teams always know which domains are natively drawn versus delegated.

## Kit manifest (`bern-kit.toml`)

Place a `bern-kit.toml` file at the root of a third-party GPUI kit crate so `bern audit` can cross-check declared metadata against source code:

```toml
id = "my-style"
name = "My Style"
version = "0.1.0"
entry = "my_style_kit::MyStyleKit"
color_source = "custom"
delegated_domains = ["table", "form"]
```

## Configuring a kit in `Bern.toml`

Declare third-party kits under `[kits.<name>]` and select them from any desktop `ui = "gpui"` target using `kit = "<name>"`:

```toml
[kits.my_style]
package = "my-style-kit"
path = "../my-style-kit"
# Or registry / Git source (specify exactly one of version, path, or git):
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

Built-in kits `"default"` and `"md3e"` can be referenced directly without a `[kits.*]` table (`ui = "gpui"` with `kit = "md3e"` is equivalent to the shorthand `ui = "gpui-md3e"`).

## Build isolation & code generation

| Kit configuration | Generated `main.rs` entry | Glue build cache directory |
| --- | --- | --- |
| Default (`ui = "gpui"`, no `kit`) | `bern_gpui::run(...)` | `target/bern-glue-gpui` |
| Built-in MD3E (`ui = "gpui-md3e"` or `kit = "md3e"`) | `bern_gpui::run_with_kit::<bern_gpui_md3e::Md3eKit>(...)` | `target/bern-glue-gpui-md3e` |
| Third-party (`kit = "<name>"`) | `bern_gpui::run_with_kit::<entry>(...)` | `target/bern-glue-gpui-<slug>` |

Switching between kits never invalidates another kit's Cargo build cache, and `bern eject` preserves the declared kit dependency and `run_with_kit` bootstrap in the exported Cargo workspace.

## Verifying a third-party kit

Use [`bern audit --kit <dir>`](Backend-Audit.md) or call `bern_audit::assert_kit_conformance` directly in the kit crate's `cargo test` suite to verify domain coverage, `*Props` field consumption, `Control` registration, and offscreen runtime behavior.

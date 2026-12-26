[English](../../Guides/Windows-Resources-and-Files.md) · **简体中文**

# 多窗口、随包资源与文件访问

本指南介绍声明式多窗口、托盘与菜单栏集成、随包资源管理以及跨平台文件读写接口。

## 1. 声明式多窗口（`WindowSet` 与 `Window`）

在根组件中用一个 `WindowSet` 统一声明应用的全部窗口：

```rust
#[component]
pub fn app(
    app: my_app::Client,
    windows: AppWindows,
    #[session] main_draft: MainDraft,
    #[session] settings_draft: SettingsDraft,
) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(
                id: main,
                title: tr! { "zh-Hans" => "主窗口", "en" => "Main" },
                initial: open,
                width: 960,
                height: 640,
                min_width: 720,
                min_height: 480
            ) {
                main_view(app: app)
            }
            Window(
                id: settings,
                title: tr! { "zh-Hans" => "设置", "en" => "Settings" },
                role: settings,
                width: 520,
                confirm_close: settings_draft.dirty,
                close_message: tr! { "zh-Hans" => "要保存更改吗？", "en" => "Save your changes?" }
            ) {
                settings_view(app: app)
            } => app.save_settings(settings_draft.name)
        }
    }
}
```

- **原生与虚拟窗口自动适配**：桌面平台与 iPadOS 打开独立原生系统窗口；iPhone、Android、Web、watchOS 与 tvOS 自动将次级窗口呈现为原生 sheet、全屏页或对话框，同时保留完全一致的 `windows.<id>.open()` / `close()` / `activate()` 命令。
- **多实例带键窗口与自定义拖动区**：在次级 `Window` 上声明 `multi: true` 后，可通过字符串键同时管理多个并发实例（`windows.<id>.open(key)`、`close(key)`、`activate(key)`），在视图中读取 `window.key` 识别当前实例；在 `chrome: borderless` 窗口中用 `WindowDragArea` 包裹标题栏区域，即可仅从句柄拖动窗口而不阻断内部按钮交互。
- **关闭确认协议**：声明 `confirm_close:` 并绑定保存命令（`=> app.save_settings(...)`）后，自动接通系统的「存储 / 不存储 / 取消」确认流程，同时覆盖窗口关闭与应用退出（`Cmd+Q`、`Ctrl+Q`、退出菜单及浏览器 `beforeunload`），且同样可通过应用 CLI 驱动（`window close` → `ConfirmationRequired` → `window confirm-close`）。

## 2. 桌面系统集成（`StatusItem` 与 `MenuBar`）

在 `WindowSet` 中还可以直接声明桌面系统入口：

- **`StatusItem`** — 系统托盘 / 菜单栏图标（单色 SVG 图标 + `CommandItem` 菜单，支持桌面端 `Switch(login_item: true)` 开机自启开关）。
- **`MenuBar`** — macOS 顶部菜单栏集成与 Linux Qt 6 窗口顶栏菜单（与 `chrome: unified` 融合），支持将 `CommandMenu(role: file | edit | view | window | help | app | about)` 并入系统标准菜单，也可添加自定义菜单。
- **浮动工具窗口与沉浸窗口** — 挂载浮层停靠窗口或配置工具窗外观与行为（`chrome: unified` / `borderless`、`always_on_top:`、`hide_on_deactivate:`、`no_activate: true`、`WindowDragArea`、`idle_after:` 与 `immersive:`）。

## 3. 随包资源（`[resources]`）

在 `Bern.toml` 中按相对路径显式声明需要随包发布的静态资源（图片、媒体、图标、动画 SVG 等）：

```toml
[resources]
paths = ["images", "media/intro.mp4"]
```

- 在 **`ui!`** 中直接按声明的相对路径引用：`Image(source: "images/cover.png")`。
- 在 **Rust 引擎** 中通过 `bern::resources::Resources::host()` 解析，完全无需关心 macOS `.app`、Android `assets/` 或 Windows 目录结构差异：

```rust
let source = bern::media::MediaSource::resource(&resources, "media/intro.mp4")?;
```

## 4. 应用图标（`[app.icon]`）

既可以只给一张通用方形 PNG，也可以按平台指定原生图标格式：

```toml
[app.icon]
default = "assets/icon.png"
macos = "assets/AppIcon.icon"        # PNG、.icns 或 Icon Composer .icon
ios = "assets/AppIcon.icon"          # PNG、.appiconset 或 Icon Composer .icon
tvos = "assets/AppIcon.brandassets"  # PNG（自动生成分层图与货架图）或 .brandassets
windows = "assets/app.ico"           # PNG 或 .ico
linux = "assets/hicolor"             # PNG 或 hicolor 图标主题目录
android = "assets/android-res"       # PNG 或 Android res 目录
browser = "assets/icon.svg"          # PNG、SVG 或网页图标目录
titlebar = "assets/brand-mark.svg"   # 可选：窗口标题栏专用图标（单色 SVG、方形 PNG 或 .ico）

# 可选深色模式应用图标：供原生图标格式不内嵌深浅双外观的平台使用
# （Windows、Linux、GPUI、PNG 版 Web/iOS）。也可直接在 `[app.icon]` 内简写 `dark = "assets/icon-dark.png"`。
[app.icon.dark]
default = "assets/icon-dark.png"
windows = "assets/app-dark.ico"      # 可选：PNG 或 .ico
linux = "assets/hicolor-dark"        # 可选：PNG 或 hicolor 图标主题目录
# titlebar = "assets/titlebar-dark.ico"  # 可选：覆盖深色标题栏图标（单色 SVG 会自动反色着色）
```

如需运行时动态切换备用图标，可在 `[app.alternate_icons]` 声明并绑定 `WindowSet(icon:)`。声明 `[app.icon.dark]`（或 `[app.icon].dark`）且未启用备用图标时，Windows 标题栏/窗口框/托盘图标、Linux GTK 与 Qt 6 窗口/托盘图标、GPUI 窗口图标、PNG 网页图标与 PNG iOS 图标集会自动随当前深浅色外观切换。声明 `[app.icon].titlebar` 后，在窗口标题栏左上角显示应用标志的平台（Windows）会单独使用该图标，同时保持可执行文件、任务栏与切换器仍显示主应用图标；传入单色 SVG 时，会自动按浅色标题栏渲染黑色、深色标题栏渲染白色并保留原有不透明度层次。

## 5. 文件选择、保存、拖放与系统打开方式

Bern 用 `MediaSource` 与 `bern::files` 统一封装桌面本地路径、Android SAF `content://` URI 与 Web `blob:` 地址：

- **文件 / 文件夹 / 相册选择**：`Button(id: open, label: ..., pick: draft.file, files: "video") => app.open(draft.file)`（选目录写 `files: "folder"`；写 `files: "photo"` 可在 iOS 与 Android 上直接拉起系统相册选择器，在桌面与 Web 端自动回退为图片文件选择；绑定 `Vec<MediaSource>` 草稿即支持多选）。
- **原生保存对话框**：`Button(id: export, label: ..., save: draft.out, suggested_name: tr! { ... }) => app.export(draft.out)`。
- **拖放接收**：用 `Drop(value: draft.dropped, files: "video") { ... } => app.open(draft.dropped)` 包裹区域。
- **系统关联打开**：在 `Bern.toml` 声明 `[[app.opens]]`，让系统「打开方式」把文件交给应用：

```toml
[[app.opens]]
files = ["mp4", "mkv"]
menu = { "zh-Hans" = "打开视频", "en" = "Open Video" }
```

- **在引擎中读写文件**：直接调用 `source.file_name()`、`source.open()`、`bern::files::read(&url)`、`bern::files::write(&target, &bytes)`、`bern::files::list(&dir)` 与 `bern::files::walk(&dir)`，框架自动处理本地路径、`file:` URL、Android `content://` 文档树（经 JNI）与 Web `blob:` / `save:` / `download:` 目标。
- **内存供图**：Rust 引擎动态生成或解密的图片可通过 `bern::files::serve` 直接供 `Image` 组件展示。

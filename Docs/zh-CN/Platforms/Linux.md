[English](../../Platforms/Linux.md) · **简体中文**

# Linux

Bern 在 `platform = "linux"` 下提供三套一等 UI 后端，均在进程内链接 Rust 引擎，且需在 Linux 环境下构建：

- **GTK 4 + libadwaita（`ui = "gtk"`，默认）**：面向提供 **GTK 4.14+** 与 **libadwaita 1.5+** 的发行版（如 Ubuntu 24.04+、Fedora 40+、Arch、SteamOS 等）。
- **Qt 6 Quick / QML（`ui = "qt"`，一等可选，仅支持 Linux）**：生成原生 C++20 / Qt 6 Quick / QML 的 CMake 工程（**CMake 3.16+**，建议 **3.21+**，**Qt 6.4+**：`Qt6Quick`、`Qt6QuickControls2`、`Qt6Widgets`、`Qt6Svg`），在 KDE Plasma 下自动启用原生 Breeze 样式（`org.kde.desktop`），在其他桌面环境下回退 `Fusion` 并继承系统 `QPalette`。
- **GPUI（`ui = "gpui"` / `ui = "gpui-md3e"`，一等可选）**：跨桌面统一的 GPU 渲染后端（含 Material 3 Expressive 变体），详见 [GPUI 平台手册](GPUI.md)。

需要同时面向多套 Linux 桌面生态分发的应用可在 `Bern.toml` 中分别声明独立目标（例如 `[targets.linux]` 配置 `ui = "gtk"`、`[targets.linux_qt]` 配置 `ui = "qt"`），打包产出各自独立的分发包。

## 环境准备

- **Rust 1.100+**（`rustup update`）。
- **GTK 4 后端（`ui = "gtk"`）**：**pkg-config**、**GTK 4.14+**、**libadwaita 1.5+** 与 **GStreamer**（用于媒体播放）：

```bash
# Debian / Ubuntu 24.04+
sudo apt install pkg-config libgtk-4-dev libadwaita-1-dev gstreamer1.0-libav

# Fedora 40+
sudo dnf install pkgconf-pkg-config gtk4-devel libadwaita-devel
```

如果 GTK 目标开启了 `webview = true`，还需安装 WebKitGTK 6 开发包（例如 Ubuntu/Debian 上的 `libwebkitgtk-6.0-dev` 或 Fedora 上的 `webkitgtk6.0-devel`）。

- **Qt 6 后端（`ui = "qt"`）**：**CMake 3.16+**（建议 **3.21+**）、**C++20 编译器**（`g++` / `clang++`）与 **Qt 6.4+** 开发包：

```bash
# Debian / Ubuntu 24.04+
sudo apt install cmake ninja-build g++ qt6-base-dev qt6-declarative-dev qt6-svg-dev \
  qt6-wayland-dev qml6-module-qtquick qml6-module-qtquick-controls \
  qml6-module-qtquick-layouts qml6-module-qtquick-templates \
  qml6-module-qtquick-window
# 可选：KDE Breeze QML 样式、Qt Multimedia（视频）与 Qt WebEngine（WebPage）
sudo apt install qml6-module-org-kde-desktop qt6-multimedia-dev qt6-webengine-dev

# Fedora 40+
sudo dnf install cmake ninja-build gcc-c++ qt6-qtbase-devel qt6-qtdeclarative-devel \
  qt6-qtsvg-devel qt6-qtwayland-devel qt6-qtmultimedia-devel qt6-qtwebengine-devel
```

构建前先运行环境自检：

```bash
bern doctor
```

## `Bern.toml` 配置

```toml
[app]
id = "tasks"
bundle_id = "com.example.tasks"
version = "0.1.0"
name = "Tasks"
publisher = "Example Inc"   # 写入 .deb 的 Maintainer 元数据

[app.icon]
default = "assets/icon.png"
linux = "assets/icons/hicolor"   # 可选：正方形 PNG 或 hicolor 图标主题目录

[app.icon.dark]
default = "assets/icon-dark.png"
linux = "assets/icons/hicolor-dark"  # 可选：深色模式窗口与托盘图标

[targets.linux]
platform = "linux"
ui = "gtk"
# prefer_gl_renderer = true   # 可选：在 Wayland + 硬件 GPU + GTK >= 4.16 环境下优先启用 GSK_RENDERER=gl

# 可选：独立的 Qt 6 Quick / QML 目标
[targets.linux_qt]
platform = "linux"
ui = "qt"
```

## 构建、运行与调试

```bash
# 构建原生程序、.desktop 入口、配套应用 CLI 与 Skill
bern build --target linux
bern build --target linux_qt

# 构建并启动应用
bern run --target linux
bern run --target linux_qt
```

构建产物位于 `target/bern/<target>/<Product>/`：

- `<app>` — 原生 GTK 4 或 Qt 6 应用主程序。
- `resources/` — 资源文件、翻译及可选的 `__bern_web_ui/`。
- `<bundle_id>.desktop` — freedesktop 桌面启动器文件。
- `bin/<app>` — 配套应用 CLI。
- `skills/<app>/SKILL.md` — 配套 AI Skill。

应用运行后可通过配套 CLI 操控：

```bash
target/bern/linux/Tasks/bin/tasks --help
target/bern/linux/Tasks/bin/tasks window screenshot --output linux.png
```

常用调试环境变量：

| 环境变量 | 作用 |
| --- | --- |
| `BERN_APPEARANCE=light\|dark` | 覆盖系统浅色/深色主题。 |
| `BERN_MOTION=reduce` | 关闭弹簧动画并强制减弱动态效果。 |
| `BERN_MOTION_LOG=1` | 向标准错误输出元素的动效变换日志。 |
| `BERN_TRACE=<rules>` | 开启性能追踪（也可通过 `bern run --trace` 传入）。 |
| `BERN_SNAPSHOT_DIR=<dir>` | 自动将窗口截图保存到 `<dir>`。 |
| `BERN_QT_STYLE=<style>` | 覆盖 `ui = "qt"` 的 Qt Quick Controls 2 样式（如 `org.kde.desktop` 或 `Fusion`）。 |

## 平台行为与适配要点

### GTK 4 与 Qt 6 行为对比

| 维度 | GTK 4（`ui = "gtk"`，默认） | Qt 6 Quick / QML（`ui = "qt"`） |
| --- | --- | --- |
| 控件与主题 | GTK 4.14+ + libadwaita 1.5+ | Qt 6.4+ Quick / QML（KDE Plasma 下默认用 `org.kde.desktop` / Breeze，声明 `WindowSet(palette:)` 或 `WindowSet(dynamic_color:)` 时切换为 `Fusion`；其余桌面回退 `Fusion` + 系统 `QPalette`） |
| `chrome: unified` 与 `MenuBar` | 将原生 `PopoverMenuBar` 放入 `adw::HeaderBar`（页面无自身标题时隐藏重复标题） | 启用 `Qt::FramelessWindowHint`、四边四角 `startSystemResize` 与窗口化 `1px` `control.border` 描边；有 `MenuBar` 时融合成单行 `32px` 菜单/拖拽/三大键顶栏，无 `MenuBar` 时由 `36px` `Header` 承担拖拽与三大键（`immersive` 时自动隐藏） |
| `Sidebar` 与 `SidebarHeader(role: title)` | 自动省略 `role: title`；外层叠加透明边缘拖拽条（`180–480px`）并将 `persist_width: true` 持久化到 `$XDG_STATE_HOME/bern/<bundle_id>/sidebar-widths.json` | 自动省略 `role: title`；默认 `240px`（或显式 `width:`）侧栏面板，支持 `collapsed` 折叠切换 |
| `StatusItem` 与自启 | StatusNotifierItem + dbusmenu；XDG autostart `.desktop` 条目 | `QSystemTrayIcon` + `QMenu`；XDG autostart `.desktop` 条目 |
| `Video` 与媒体 | 自定义 `MediaKernel`（`FrameSink` + GTK 帧时钟）/ GStreamer | 自定义 `MediaKernel`（`FrameSink`）/ 可选 `Qt6::Multimedia`（`QMediaPlayer`） |
| `WebPage` | WebKitGTK 6（Ubuntu 24.04+ 需配套 AppArmor profile） | 可选 `Qt6WebEngineQuick`（独立非持久化 `QQuickWebEngineProfile`，支持 `cookies_file`/`cookie_domain`、`user_agent`、`close_on` 选择器拦截与 `init_script` 注入）；未启用 WebEngine 时退化为带“在浏览器中打开”按钮的 `EmptyState` 占位页 |
| 桌面悬浮窗（`overlay`） | 透明无边框悬浮窗，支持悬停按钮栏、拖动与按按钮区域点击穿透（`set_input_region`） | 透明无边框置顶悬浮窗（`QWidget` + `QPainter`），支持 `TextEffect`、注音、`lit`/`route` 逐字点亮、点击穿透与解锁按钮交互、拖拽位置记忆及 `Window(overlay:)` 贴边定位 |
| `Tooltip` | 支持 `content`、`keys` 与两段式 `detail:` 展开 | 支持 `content` 与 `keys`（暂不展开两段式 `detail:`） |
| `NativeView` | `gtk: "native/foo.gtk.rs"`（`impl IsA<gtk::Widget>`） | `qt: "native/foo.qt.cpp"`（`QQuickItem* build(...)`）与 `qt: "native/foo.qt.qml"`（通过 `B::QmlNativeHost` 注入 `bernProps` / `bernActions` / `bernTheme`） |

- **窗口框架（`unified` 与 `borderless`）**：在 Qt 6 后端上，标准窗口启用 `chrome: unified` 时会设置 `Qt::FramelessWindowHint`、挂载四边四角 `startSystemResize` 拖拽缩放句柄，并在窗口化状态下绘制 `1px` `control.border` 细描边（确保无服务端阴影的 Wayland 合成器下边缘清晰）。当应用声明了 `MenuBar` 时，菜单栏与 `WindowDragArea`、`WindowButtons` 融合成单行 `32px` 顶栏；未声明 `MenuBar` 时，则由 `36px` `Header` 承担窗口拖拽与三大键；二者在 `immersive` 为真时自动隐藏。`chrome: borderless` 完全隐藏标题栏与边框，交由 `WindowDragArea` 控制拖动。
- **GPUI 窗口外框（客户端装饰）**：[GPUI 后端](GPUI.md) 在 Linux 上自绘窗口外框时（桌面不提供服务端装饰，或使用 `chrome: unified`），浮动窗口会在内容四周的透明留白里自行绘制阴影、`1px` 描边和圆角，缩放窗口的边缘命中带也位于这圈留白中。最大化、任意一边平铺以及全屏的窗口为直角，不绘制阴影和描边，也没有缩放边缘。内容区域（不含阴影留白）始终作为 xdg-shell 窗口几何告知合成器，因此合成器的焦点环、平铺布局和贴靠都贴合内容。niri 这类平铺合成器只有在相应配置下才会把平铺状态告诉应用：开启 `prefer-no-csd`，或为平铺窗口添加 `tiled-state true` 窗口规则，平铺窗口即可去掉阴影和描边。
- **顶栏与侧边栏**：由于 libadwaita 的侧边栏顶栏已展示应用名称（Qt 6 窗口标题栏同样已展示应用图标与名称），`SidebarHeader(role: title)` 在 Linux GTK 4 与 Qt 6 上均会自动省略。在 GTK 4 上，未指定固定 `width:` 的 `Sidebar` 会在原生 `adw::NavigationSplitView` / `adw::OverlaySplitView` 外层以 `gtk::Overlay` 叠加透明边缘拖拽条，支持直接拖拽调整侧栏宽度（`180–480px`）并完整保留窄窗自动折叠行为；启用 `Sidebar(persist_width: true)` 后会将拖拽宽度防抖持久化到 `$XDG_STATE_HOME/bern/<bundle_id>/sidebar-widths.json`。
- **系统托盘与开机自启**：GTK 4 上 `StatusItem` 通过 **StatusNotifierItem** 与 **dbusmenu** 注册托盘图标与菜单（兼容带 AppIndicator 的 GNOME、KDE Plasma 与 Wayland 顶栏）；Qt 6 上通过 `QSystemTrayIcon` 与原生 `QMenu` 实现。二者在关闭全部窗口后均保持进程常驻，且 `Switch(login_item: true)` 统一管理 XDG autostart `.desktop` 条目。
- **自定义媒体内核**：GTK 4 上当引擎安装自定义 `MediaKernel` 时，`Video` 提供 `FrameSink` 与 GTK 帧时钟；Qt 6 上同样支持自定义 `MediaKernel`（`FrameSink`）以及可选的 `Qt6::Multimedia`（`QMediaPlayer`）。
- **WebPage**：GTK 4 开启 `webview = true` 时使用 WebKitGTK 6。在 Ubuntu 24.04+ 上，AppArmor 默认限制未配置 profile 的程序创建非特权用户命名空间。`bern package` 生成的 `.deb` 会自动安装所需的 AppArmor profile；若本地运行开发构建或解压 `.tar.gz`，请手动安装对应 profile，或在本地开发测试时临时设置 `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1`。Qt 6 在构建环境提供 `Qt6WebEngineQuick` 时启用内嵌网页视图，为每个视图创建独立的非持久化 `QQuickWebEngineProfile`（`offTheRecord`），完整支持 `cookies_file`/`cookie_domain` 注入、自定义 `user_agent`、`close_on` CSS 选择器拦截（`bern-web-page://close`）、`init_script` 文档创建脚本注入以及新窗口同页跳转；未安装或未启用时，自动退化为带外部浏览器跳转按钮（`QDesktopServices::openUrl`）的 `EmptyState` 占位页。
- **桌面悬浮窗（`bern::overlay`）**：GTK 4 与 Qt 6 均在 Linux 上注册原生悬浮窗宿主，`bern::overlay::supported()` 返回 `true`。Qt 6 通过透明无边框置顶窗口呈现 `TextEffect`（`None`/`Shadow`/`Outline`）、注音、60fps `route` 逐字点亮、悬停操作栏、锁定点击穿透（Wayland 使用输入掩码，X11 主体全穿透配合伴随按钮区掩码避免正文裁剪）、拖拽位置持久化与 `Window(overlay:)` 贴边定位。
- **文件对话框、文件关联与图标**：两套后端均支持系统原生打开/保存文件对话框（GTK 文件选择门户 / `QFileDialog`）、`Drop`、快捷键与 `ShortcutInput` 录制、`runtime_palette`、`animated_svg`、`app_icons` 与 `vertical_sliders`。`[[app.opens]]` 会向 `.desktop` 写入 `MimeType=` 条目；`[app.icon].linux` 支持 PNG 或完整的 `hicolor` 图标主题目录。
- **原生视图**：可通过 `NativeView(gtk: "...")` 挂载同仓 GTK 4 控件，通过 `NativeView(qt: "...")` 挂载同仓 Qt 6 Quick 视图——同时支持 `.qt.cpp`（`QQuickItem* build(Props const&, Actions const&, Theme const&)`）与 `.qt.qml`（经 `B::QmlNativeHost` 注入 `bernProps` / `bernActions` / `bernTheme`）。详见 [原生视图](../Topics/Native-Views.md)。
- **优先使用 OpenGL 渲染器（`prefer_gl_renderer = true`）**：`[targets.<name>]` 下的可选配置，适用于嵌入 OpenGL 绘制表面（例如在 `NativeView` 中使用 `gtk::GLArea`）的 Linux GTK 目标。开启后，Bern 会在 GTK 初始化之前的纯单线程启动阶段设置 `GSK_RENDERER=gl`，且仅在 Wayland + 硬件 GPU + GTK >= 4.16 环境下生效；显式设置的 `GSK_RENDERER` 环境变量始终优先。
- **Qt 6 样式与图标**：在 KDE Plasma 下若安装了 `org.kde.desktop`（Breeze）会自动启用；当应用声明了运行时主题绑定（`WindowSet(palette:)` 或 `WindowSet(dynamic_color:)`）时，Bern 在 KDE 下也会启用 `Fusion` 样式，以确保原生控件响应运行时调色板、动态配色与强调色更新，而非被 KDE 的 `Kirigami.Theme` / `KColorScheme` 固定。在 GNOME 等其他桌面下自动回落到 `Fusion` 并继承系统 `QPalette`。当 `WindowSet(dynamic_color:)` 为 `false` 时，GTK 4 与 Qt 6 均不再跟随桌面高亮色，回退到 `[theme].brand_seed`（未配置时 GTK 4 使用标准 Adwaita 蓝，Qt 6 使用中性蓝）。系统符号图标通过 `QIcon::fromTheme` 加载，并内置 `breeze` / `Adwaita` 回落与 SVG 路径兜底。

### 从 Qt 系统托盘退出

窗口需要关闭确认时，Qt Quick 宿主会将它提到前面，并调用 `QWindow::requestActivate()` 请求焦点。桌面环境决定是否授予焦点。等待确认时再次选择退出，宿主会为同一窗口请求焦点，并保留当前确认框。

## 导出为独立原生工程

两套 Linux 后端均支持 `bern eject`：GTK 4 导出独立的 Cargo 工程；Qt 6 导出独立的 CMake 工程，并**同时支持 `--engine source` 与 `--engine prebuilt`**（prebuilt 模式下自带静态库 `lib/<arch>/libbern_app.a`）：

```bash
# 导出包含完整 Rust 源码或预编译静态引擎的独立 Qt 6 CMake 工程
bern eject --target linux_qt --engine source --out ./ejected-qt
bern eject --target linux_qt --engine prebuilt --out ./ejected-qt-prebuilt

# 直接使用 CMake 构建（不再依赖 bern CLI）
cmake -S ./ejected-qt -B ./ejected-qt/build && cmake --build ./ejected-qt/build
```

完整说明见[导出为独立纯原生项目](../Topics/Eject.md)。

## 打包与签名

```bash
bern package --target linux
bern package --target linux_qt
```

`bern package` 会构建 Release 程序，并在 `target/bern/dist/` 下生成两份分发包：

- **GTK 目标（`ui = "gtk"`）**：`<Product>-<version>-linux-<arch>.deb` 与 `<Product>-<version>-linux-<arch>.tar.gz`。
- **Qt 目标（`ui = "qt"`）**：`<Product>-<version>-linux-<arch>-qt.deb` 与 `<Product>-<version>-linux-<arch>-qt.tar.gz`，**零 GTK 运行时依赖**，在 `DEBIAN/control` 中自动声明 Qt 6 运行时依赖（`libqt6core6t64 | libqt6core6`、`libqt6gui6t64 | libqt6gui6`、`libqt6widgets6t64 | libqt6widgets6`、`libqt6qml6`、`libqt6quick6`、`libqt6quickcontrols2-6`、`libqt6svg6`，按需附加 Qt Multimedia / Qt WebEngine）。

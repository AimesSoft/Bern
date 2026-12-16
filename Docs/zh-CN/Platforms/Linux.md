[English](../../Platforms/Linux.md) · **简体中文**

# Linux

Bern 在 `platform = "linux"` 下提供两套独立的原生 Linux UI 后端，均在进程内链接 Rust 引擎，且需在 Linux 环境下构建：

- **GTK 4 + libadwaita（`ui = "gtk"`，默认）**：面向提供 **GTK 4.14+** 与 **libadwaita 1.5+** 的发行版（如 Ubuntu 24.04+、Fedora 40+、Arch、SteamOS 等）。
- **Qt 6 Quick / QML（`ui = "qt"`）**：面向提供 **Qt 6.4+**（`Qt6Quick`、`Qt6QuickControls2`、`Qt6Widgets`、`Qt6Svg`）的发行版，在 KDE Plasma 下自动启用原生 Breeze 样式（`org.kde.desktop`），在其他桌面环境下使用 `Fusion` 并继承系统 `QPalette`。

需要同时面向两套桌面生态分发的应用可在 `Bern.toml` 中分别声明 `[targets.linux]`（`ui = "gtk"`）与 `[targets.linux_qt]`（`ui = "qt"`），打包产出独立的分发包。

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

- **Qt 6 后端（`ui = "qt"`）**：**CMake 3.21+**、**C++20 编译器**（`g++` / `clang++`）与 **Qt 6.4+** 开发包：

```bash
# Debian / Ubuntu 24.04+
sudo apt install cmake ninja-build g++ qt6-base-dev qt6-declarative-dev qt6-svg-dev \
  qt6-wayland-dev qml6-module-qtquick qml6-module-qtquick-controls \
  qml6-module-qtquick-layouts qml6-module-qtquick-templates \
  qml6-module-qtquick-window qml6-module-qtquick-effects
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

- **顶栏与侧边栏**：由于 libadwaita 的侧边栏顶栏已展示应用名称（KDE 环境下也会在左端显示应用图标），`SidebarHeader(role: title)` 在 Linux 上会自动省略。未指定固定 `width:` 的 `Sidebar` 会在原生 `adw::NavigationSplitView` / `adw::OverlaySplitView` 外层以 `gtk::Overlay` 叠加透明边缘拖拽条，支持直接拖拽调整侧栏宽度（`180–480px`）并完整保留窄窗自动折叠行为；启用 `Sidebar(persist_width: true)` 后会将拖拽宽度防抖持久化到 `$XDG_STATE_HOME/bern/<bundle_id>/sidebar-widths.json`。
- **系统托盘与开机自启**：`StatusItem` 通过 **StatusNotifierItem** 与 **dbusmenu** 注册托盘图标与菜单（兼容带 AppIndicator 的 GNOME、KDE Plasma 与 Wayland 顶栏），关闭全部窗口后进程保持常驻。`Switch(login_item: true)` 管理 XDG autostart `.desktop` 条目。
- **自定义媒体内核**：当引擎安装自定义 `MediaKernel` 时，`Video` 会提供 `FrameSink` 与 GTK 帧时钟。
- **WebPage 与 Ubuntu 24.04+ AppArmor**：开启 `webview = true` 时，`WebPage` 使用 WebKitGTK 6。在 Ubuntu 24.04+ 上，AppArmor 默认限制未配置 profile 的程序创建非特权用户命名空间。`bern package` 生成的 `.deb` 会自动安装所需的 AppArmor profile；若本地运行开发构建或解压 `.tar.gz`，请手动安装对应 profile，或在本地开发测试时临时设置 `WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1`。
- **文件关联与图标**：`[[app.opens]]` 会向 `.desktop` 写入 `MimeType=` 条目；`[app.icon].linux` 支持 PNG 或完整的 `hicolor` 图标主题目录。
- **原生视图**：可通过 `NativeView(gtk: "...")` 挂载同仓 GTK 4 控件，通过 `NativeView(qt: "...")` 挂载同仓 Qt 6 Quick 视图（同时支持 `.qt.cpp` C++20 `QQuickItem*` 工厂与 `.qt.qml` QML 组件）。详见 [原生视图](../Topics/Native-Views.md)。
- **优先使用 OpenGL 渲染器（`prefer_gl_renderer = true`）**：`[targets.<name>]` 下的可选配置，适用于嵌入 OpenGL 绘制表面（例如在 `NativeView` 中使用 `gtk::GLArea`）的 Linux GTK 目标。开启后，Bern 会在 GTK 初始化之前的纯单线程启动阶段设置 `GSK_RENDERER=gl`，且仅在 Wayland + 硬件 GPU + GTK >= 4.16 环境下生效；显式设置的 `GSK_RENDERER` 环境变量始终优先。
- **Qt 6 样式与图标**：在 KDE Plasma 下若安装了 `org.kde.desktop`（Breeze）会自动启用；在 GNOME 等桌面下自动回落到 `Fusion` 并继承系统 `QPalette`。系统符号图标通过 `QIcon::fromTheme` 加载，并内置 `breeze` / `Adwaita` 回落与 SVG 路径兜底。

## 打包与签名

```bash
bern package --target linux
bern package --target linux_qt
```

`bern package` 会构建 Release 程序，并在 `target/bern/dist/` 下生成两份分发包：

- **GTK 目标（`ui = "gtk"`）**：`<Product>-<version>-linux-<arch>.deb` 与 `<Product>-<version>-linux-<arch>.tar.gz`。
- **Qt 目标（`ui = "qt"`）**：`<Product>-<version>-linux-<arch>-qt.deb` 与 `<Product>-<version>-linux-<arch>-qt.tar.gz`，在 `DEBIAN/control` 中自动声明 Qt 6 运行时依赖（`libqt6core6t64 | libqt6core6`、`libqt6gui6t64 | libqt6gui6`、`libqt6widgets6t64 | libqt6widgets6`、`libqt6qml6`、`libqt6quick6`、`libqt6quickcontrols2-6`、`libqt6svg6`，按需附加 Qt Multimedia / Qt WebEngine）。

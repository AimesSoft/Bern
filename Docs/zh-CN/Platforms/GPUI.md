[English](../../Platforms/GPUI.md) · **简体中文**

# GPUI（可选统一 GPU 桌面端）

Bern 提供两个可选的 **GPUI** 桌面端后端，可在 **macOS、Windows 与 Linux** 上以 GPU 加速绘制统一的桌面界面：

- **`ui = "gpui"`**：使用 Bern 自身的自绘视觉体系（基于 `BernTheme` 的 `bern-surface`，与 Web 目标共享）。
- **`ui = "gpui-md3e"`**：基于 `gpui-kit-material` 的 **Material 3 Expressive** 桌面后端，内置 Material HCT 动态取色并支持 `WindowSet(palette:)` 运行时色板覆写，同时复用相同的 GPUI 运行时、原生系统集成、媒体/`WebPage` 宿主与 `NativeView(gpui: "...")` 管线。

两者都不是任何平台的默认后端——当你希望三端桌面呈现完全一致的视觉风格（或与系统原生后端并存）时，可在 `Bern.toml` 中显式启用。

## 在 `ui = "gpui"` 与 `ui = "gpui-md3e"` 之间选择

| 维度 | `ui = "gpui"` | `ui = "gpui-md3e"` |
| --- | --- | --- |
| **目标标识** | `gpui-macos`、`gpui-windows`、`gpui-linux` | `gpui-md3e-macos`、`gpui-md3e-windows`、`gpui-md3e-linux` |
| **视觉体系** | Bern 自身的 `bern-surface` 视觉规范（基于 `BernTheme`，与 Web 共享） | 基于 `gpui-kit-material` 与 `gpui-component` 的 Material 3 Expressive |
| **色彩与主题** | 由 `[theme].brand_seed` 经 `BernTheme` 推导浅色/深色/高对比色板，支持 `WindowSet(palette:)` | 由 `[theme].brand_seed` 经 Material HCT 动态取色（`Spec2025`、`TonalSpot`）生成深浅色角色（未设种子时回退 Material Baseline），并支持 `WindowSet(palette:)` 角色覆写 |
| **动效体系** | `BernTheme` 与 `style!` 弹簧物理（自动遵循减少动态效果） | Material 3 Expressive 的 `MotionScheme::Expressive`（系统开启减少动态效果时自动切换 `MotionScheme::Standard`）+ `style!` 弹簧 |
| **图标体系** | Bern 内置 SVG 图标集 + 应用自有 SVG | 优先将 Bern 语义图标名映射至内嵌 Rounded Material Symbols，未映射项经 `CompositeAssets` 自动回退至 `icons/<name>.svg`（应用自有与 Bern 内置 SVG） |
| **依赖与构建隔离** | 仅链接 `bern-gpui` 及其 `DefaultKit`（零 `gpui-kit-material` / `gpui-component` 依赖），产物目录为 `target/bern-glue-gpui` | 额外链接独立套件 crate `bern-gpui-md3e`（`Md3eKit`），产物目录为 `target/bern-glue-gpui-md3e`，与默认变体构建缓存互不干扰 |
| **运行时、IPC 与 `NativeView`** | 完整 GPUI 运行时、CLI/Skill、`StatusItem`、`MenuBar`、`WebPage`、`Video`、`NativeView(gpui:)`、`bern eject`、`bern package` | 完全共享同一套运行时、系统集成、媒体/`WebPage` 宿主、CLI/Skill、`NativeView(gpui:)`、`bern eject` 与 `bern package` |

## 环境准备

- **Rust 1.100+**（`rustup update`）。
- 目标桌面宿主机的 GPU 与窗口构建依赖：
  - **macOS**：标准 Xcode Command Line Tools 即可（内置 `runtime_shaders` 运行时编译着色器，无需额外安装 Metal 编译器工具链）；`WebKit`、`AVFoundation`、`CoreMedia` 与 `ServiceManagement` 均为系统内置框架。
  - **Windows**：Visual Studio C++ 构建工具、Windows 11 SDK（含 `rc.exe` / `fxc.exe`）与 Rust `stable-msvc`。`WebPage` 复用系统已安装的 Microsoft Edge WebView2 Runtime，内置视频播放使用 Windows Media Foundation（`IMFMediaEngine`）。
  - **Linux**：X11/Wayland、字体与图形开发头文件，以及 Vulkan / OpenGL ES 驱动（或 Mesa 软件渲染）。运行时 `WebPage` 动态加载 WebKitGTK（`libwebkit2gtk-4.1.so.0` + `libgtk-3.so.0`），内置媒体播放动态加载 GStreamer（`libgstreamer-1.0.so.0` + `libgstapp-1.0.so.0`），未使用时零链接期依赖：

```bash
# Debian / Ubuntu
sudo apt install pkg-config libxkbcommon-dev libxkbcommon-x11-dev \
  libwayland-dev libxcb1-dev libfontconfig1-dev libfreetype6-dev libssl-dev
```

## `Bern.toml` 配置

按桌面操作系统分别配置 `ui = "gpui"`（Bern `bern-surface` 视觉体系）或 `ui = "gpui-md3e"`（基于 `gpui-kit-material` 的 Material 3 Expressive）目标：

```toml
[targets.gpui_macos]
platform = "macos"
ui = "gpui"

[targets.gpui_windows]
platform = "windows"
ui = "gpui"

[targets.gpui_linux]
platform = "linux"
ui = "gpui"
```

若要为三端桌面启用 Material 3 Expressive 视觉风格：

```toml
[targets.gpui_md3e_macos]
platform = "macos"
ui = "gpui-md3e"

[targets.gpui_md3e_windows]
platform = "windows"
ui = "gpui-md3e"

[targets.gpui_md3e_linux]
platform = "linux"
ui = "gpui-md3e"
```

`ui = "gpui"` 与 `ui = "gpui-md3e"` 目标均可与默认的系统原生目标（`swiftui`、`winui3`、`gtk`）共存于同一份 `Bern.toml`，构建和运行时用 `--target` 指定即可。如需通过 `[kits.<name>]` 与 `kit = "<name>"` 接入第三方 Rust GPUI 视觉套件，请参阅 [GPUI UI 套件](../Topics/GPUI-Kits.md) 与 [后端与 GPUI 套件全量审计](../Topics/Backend-Audit.md)。

## 构建、运行与调试

```bash
# 检查 GPUI 或 Material 3 Expressive 目标的能力覆盖情况
bern check --target gpui_macos
bern check --target gpui_md3e_macos

# 构建 GPUI 程序、配套应用 CLI 与 Skill
bern build --target gpui_macos
bern build --target gpui_md3e_macos

# 构建并启动 GPUI 应用
bern run --target gpui_macos
bern run --target gpui_md3e_macos
```

默认 `ui = "gpui"` 构建输出在 `target/bern-glue-gpui` 并使用 `bern_gpui::kit::DefaultKit`，而 `ui = "gpui-md3e"`（或 `ui = "gpui"` 搭配 `kit = "md3e"`）链接独立的 `bern-gpui-md3e` crate 并构建在 `target/bern-glue-gpui-md3e`——在不同套件之间切换时不会互相失效对方的编译缓存。

`ui = "gpui"` 与 `ui = "gpui-md3e"` 均在进程内链接 `bern-gpui` 与同一份 Rust 引擎，并暴露相同的本地 IPC 通道，因此配套应用 CLI、全部 UI 会话命令（`back`、`focus`、`set_file`、`window.*`、关闭确认协议）、`BERN_TRACE` 界面线程追踪打点与 Skill 的用法与原生桌面目标完全一致：

```bash
target/bern/gpui_macos/bin/tasks --help
target/bern/gpui_macos/bin/tasks window screenshot --output gpui.png
```

常用调试环境变量：

| 环境变量 | 作用 |
| --- | --- |
| `BERN_WINDOW_OFFSCREEN=1` | 将新打开的 GPUI 窗口移到屏幕外，便于在正在使用的电脑上执行自动化 UI/CLI 检查而不抢占焦点。 |
| `BERN_APPEARANCE=light\|dark` | 覆盖系统浅色/深色外观。 |
| `BERN_MOTION=reduce\|slow` | 关闭弹簧动画或放慢 10 倍以逐帧检查。 |
| `BERN_MOTION_LOG=1` | 向标准错误输出当前活跃的弹簧动画日志。 |
| `BERN_MEDIA_LOG=1` | 输出视频帧向内核传递的诊断信息。 |
| `BERN_TRACE=<rules>` | 开启性能追踪（也可使用 `bern run --trace ...`）。 |
| `BERN_GPUI_UNCAPPED=0\|1` | 覆盖 Linux Wayland 下的无帧回调限制调度（在 `niri` 下默认对活跃、可见且非交互式缩放的窗口启用；设为 `0` 可强制走标准 `wl_surface::frame` 回调，设为 `1` 可在其他 Wayland 合成器上显式启用）。 |
| `BERN_GPUI_FRAME_PACING=0\|1` | 覆盖无帧回调限制模式下的 Wayland 刷新间隔 `calloop` 定时器节拍（`ui = "gpui"` 默认关闭，`ui = "gpui-md3e"` 在 Linux 上默认开启）。 |
| `BERN_GPUI_UNCAPPED_PIN=0\|1` | 控制 `ui = "gpui-md3e"` 在 Linux 混合架构 CPU 上是否将 UI 主线程绑定至性能核（设为 `0`/`false`/`off`/`no` 可关闭）。 |
| `BERN_GPUI_PROFILE=0\|1` | 每 120 次绘制向标准错误输出一次 GPUI 布局/预绘/绘制/输入/呈现阶段周期均值。 |
| `BERN_WGPU_BACKEND=auto\|gl\|vulkan\|vulkan-first` | 覆盖 Linux（使用 `gpui-pre-wgpu` 的目标）的 wgpu 后端选择（`ui = "gpui-md3e"` 在 Linux 上默认 `vulkan-first`，且始终将硬件 GPU 排在软件渲染器之前）。 |
| `BERN_WGPU_ASYNC_PRESENT=0\|1` | 控制非 OpenGL 后端是否启用异步离屏 wgpu 呈现（`ui = "gpui-md3e"` 在 Linux 上默认开启）。 |
| `BERN_WGPU_PRESENT_MODE=<list>` | 以逗号分隔的 wgpu 呈现模式偏好列表（`immediate`、`mailbox`、`fifo_relaxed`、`fifo`）。 |
| `BERN_WGPU_FRAME_LATENCY=<n>` | 覆盖 wgpu 表面的 `desired_maximum_frame_latency`（最小钳制为 `1`，默认 `2`）。 |
| `BERN_WGPU_TIMING=0\|1` / `BERN_WGPU_INFO=0\|1` | 向标准错误输出每 120 帧的同步 wgpu 获取/渲染/呈现耗时均值，或初始表面呈现模式能力信息。 |

## 平台行为与适配要点

- **关闭确认**：在所有桌面端 GPUI 平台（macOS、Windows、Linux 与 FreeBSD）上，`Window(confirm_close:)` 确认提示统一显示在窗口内模态框上方，激活期间隔离键盘与输入法（IME）焦点并抑制下层瞬态浮层。窗口内模态框遮罩覆盖整个窗口（含统一/内联标题栏内容）并阻断点击穿透，同时保持窗口控制按钮位于遮罩之上，点击标题栏关闭按钮可直接请求确认而不关闭当前模态框。按 Tab 或 Shift+Tab 在确认按钮间无抖动切换并高亮，按 Escape 取消关闭请求（初始未选中按钮时直接按 Enter 或空格也默认触发取消），取消后下层模态框保持打开并恢复焦点。
- **完整桌面 IR 能力对齐**：覆盖桌面端全部组件、特性、样式与动效能力——包括 `Table`/`TableColumn`/`TableMenu`、`List`、`Inspector`、`Marquee`、`WindowButtons`、`Slot`、`Sidebar(fallback:)`、`Drop(opens:)`、`WindowRole::Settings` 与 `WindowRole::Dialog`（含模态阻塞）、`Window(confirm_close:)`、`WindowSet(palette:)`、`Text(lit*)`、`TextInput(current:)`、`paste:`、`Rail(overhang:)`、`idle_area`、`glow_opacity`、`Stack` 边框与悬停态、纯 Rust 动态 `Svg`（`BSVG`）以及进程内 `javascript = true`。
- **统一视觉体系（`ui = "gpui"`，`bern-surface`）**：基于 `bern-surface` 与 `BernTheme`（与 Web 目标共享同一自绘 IR）渲染全量自绘控件，在 macOS、Windows、Linux 与 Web 上呈现一致的高对比度中性色板、半透明表面、白色竖向胶囊滑块、运行时语义调色板覆盖、间距、圆角与弹簧物理曲线。
- **Material 3 Expressive 视觉体系（`ui = "gpui-md3e"`，`gpui-kit-material`）**：
  - **组件覆盖**：通过 `gpui-kit-material` 与 `gpui-component` 以 Material 3 Expressive 风格渲染桌面端按钮、开关、复选框、选择器/组合框、横向与竖向滑块（含连续受控拖拽与悬停上报）、线性与环形进度条、文本/数值/日期/时间/快捷键/颜色输入框、表单、分栏、页签、工具栏、搜索框与命令面板、菜单、浮层、弹窗、模态框、底部抽屉、表格、列表、树形视图、可排序列表、横幅、折叠区、提示框、徽章、头像、骨架图、查询状态以及视频播放控制栏。
  - **动态取色与运行时色板**：从 `[theme].brand_seed` 经 Material HCT 动态取色算法（`Spec2025`、`TonalSpot`）生成深浅色角色，未配置种子色时回退至 Material Baseline 方案，并支持在其上叠加 `WindowSet(palette:)` 运行时 JSON 色板覆写（覆盖强调/主色、表面容器层级、文字/图标角色、边框分隔线、状态色与遮罩色）。在 Linux 上，`[theme].dynamic_color = true` 或运行时开关 `WindowSet(dynamic_color: <bool>)`（绑定后会自动启动监听并直接覆盖编译期默认值）会在运行时跟随系统动态配色种子——优先读取 DankMaterialShell `dms-colors.json`，其次回退至 XDG 门户 `accent-color`——并在种子变化时自动重绘已打开窗口；显式 `WindowSet(palette:)` 强调色或 `WindowSet(accent:)` 仍优先于系统动态种子。
  - **动效与图标**：默认启用 `MotionScheme::Expressive`（系统开启“减少动态效果”时自动切换为 `MotionScheme::Standard`）并与 `style!` 弹簧协同；图标优先将 Bern 语义图标名映射至内嵌 Rounded Material Symbols，未映射项经 `CompositeAssets` 自动回退至 `icons/<name>.svg`（应用自有与 Bern 内置 SVG）。
  - **共享运行时对齐**：底层完整复用 `ui = "gpui"` 的运行时、IPC/CLI/Skill、原生系统集成、原生 `WebPage`、内置媒体执行器、`NativeView(gpui: "...")`、`bern eject` 与 `bern package` 管线。
- **原生系统集成**：
  - **菜单栏**：`platform = "macos"` 时原生呈现 macOS `MenuBar`。
  - **系统托盘（`StatusItem`）**：三端均提供原生托盘图标与动态菜单（macOS `NSStatusBar`、Windows `Shell_NotifyIconW`、Linux D-Bus `StatusNotifierItem` + `com.canonical.dbusmenu`），支持关窗常驻与 `--at-login` 静默启动。
  - **开机自启（`Switch(login_item: true)`）**：macOS `SMAppService`（非 bundle 场景回退 LaunchAgent）、Windows `HKCU\...\Run` 注册表与 Linux XDG Autostart `.desktop`。
  - **桌面悬浮窗（`bern::overlay`）**：在 Linux 上，GPUI 自动注册原生悬浮窗宿主（`bern::overlay::supported()` 返回 `true`），在支持 `wlr-layer-shell` 的 Wayland 合成器上使用 `Layer::Overlay`（不支持时自动回退为透明浮动窗），在 X11 上启用 `_NET_WM_STATE_ABOVE` 与 `ShapeInput` 精准点击穿透，完整支持 `TextEffect`、注音、`lit`/`route` 逐字点亮、拖拽位置记忆与 `Window(overlay:)` 贴边定位。
- **原生内嵌 `WebPage`**：三端使用系统原生 WebView（macOS `WKWebView`、Windows `WebView2`、Linux `WebKitGTK`），支持 `cookies_file`、`cookie_domain`、`user_agent`、`close_on` 与 `init_script`，并在 macOS 上支持 WebKit 原生 `content_mode`（Windows 与 Linux 与 WinUI 3 / GTK 一致，保留引擎默认模式并在构建时提示警告）。在 Linux X11 下通过子窗口重挂内嵌；在纯 Wayland 会话下通过进程内 Wayland `wl_shm` 桥接将网页帧直接绘制于 GPUI 视图内并转发指针、滚轮与键盘事件，不再弹出独立顶层窗口。
- **媒体播放（`Video`）**：三端内置原生媒体执行器（macOS `AVFoundation`、Windows `IMFMediaEngine`、Linux `GStreamer`）并提供 GPUI 标准 `Video(controls:)` 播放控制栏；若应用注册了自定义 `MediaKernel`，仍会自动优先使用应用内核。
- **原生视图**：`ui = "gpui"` 与 `ui = "gpui-md3e"` 均通过 `NativeView(gpui: "...")` 直接嵌入同仓 GPUI 视图（同时保留 `Fallback` 给其他目标）。详见 [原生视图](../Topics/Native-Views.md)。

## 打包与签名

`bern package` 已支持为 `ui = "gpui"` 与 `ui = "gpui-md3e"` 两种模式下的全部三个桌面目标生成可分发安装包，输出到 `target/bern/dist/`：

```bash
# macOS：签名（并支持公证）的 .dmg 磁盘镜像（同样适用于 gpui_md3e_macos）
bern package --target gpui_macos

# Windows：便携 .zip（设置 BERN_WINDOWS_CERTIFICATE 时经 signtool 签名）
bern package --target gpui_windows

# Linux：便携 .tar.gz 及 .deb 安装包（宿主机存在 dpkg-deb 时自动生成）
bern package --target gpui_linux
```

签名与公证环境变量（`BERN_MACOS_DEV_SIGNING_IDENTITY`、`BERN_MACOS_SIGNING_IDENTITY`、`BERN_MACOS_NOTARY_PROFILE`、`BERN_WINDOWS_CERTIFICATE`、`BERN_WINDOWS_PASSWORD`、`BERN_WINDOWS_TIMESTAMP`）与系统原生桌面目标一致。

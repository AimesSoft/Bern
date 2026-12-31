[English](../../Platforms/Windows.md) · **简体中文**

# Windows

Bern 将 Windows 目标（`platform = "windows"`）编译为原生的 **C++/WinRT** 可执行文件，在进程内链接 Rust 引擎，最低支持 **Windows 10 2004（Build 19041）**，无需 .NET，且自动在程序目录附带微软官方签名的 App-Local VC++ 运行库 DLL 实现开箱即用。Windows 目标必须在 Windows 上构建。

默认情况下，Bern 生成**双前端可执行文件**：当用户机器安装了 **Windows App Runtime 2** 时，使用 **WinUI 3**（Fluent 2 与 Mica 背景材质）绘制；未安装时则在启动瞬间无缝回退到系统内置的 **XAML Islands** 前端。

## 环境准备

- **Windows 10/11 宿主机**（x64 或 arm64）。
- **Rust 1.100+** 且使用 MSVC 工具链（`rustup default stable-msvc`）。
- **Visual Studio 2022 或更新版本**，勾选 **“使用 C++ 的桌面开发”** 工作负载（仅安装 Visual Studio Build Tools 即可）。
- **Windows 11 SDK**（包含 `cppwinrt.exe`），可在 Visual Studio Installer 中勾选安装。

构建前先运行环境自检：

```powershell
bern doctor
```

## `Bern.toml` 配置

```toml
[app]
id = "tasks"
bundle_id = "com.example.tasks"
version = "0.1.0"
name = "Tasks"
publisher = "Example Inc"

[app.icon]
default = "assets/icon.png"
windows = "assets/app.ico"   # 可选：PNG 或多尺寸 .ico
titlebar = "assets/brand-mark.svg"  # 可选：窗口标题栏左上角专用图标（单色 SVG、方形 PNG 或 .ico）

[app.icon.dark]
default = "assets/icon-dark.png"
windows = "assets/app-dark.ico"  # 可选：深色模式标题栏与窗口图标
# titlebar = "assets/titlebar-dark.ico"  # 可选：覆盖深色标题栏图标（单色 SVG 自动适配浅深色）

[targets.windows]
platform = "windows"
ui = "winui3"
# 默认启用双前端；仅在需要单一前端时显式指定：
# frontends = ["winui3", "xaml-islands"]
# 默认生成标准用户级 Windows Installer（.msi）；设为 "exe" 可切回单窗口 Direct2D 安装器：
# installer = "msi"
```

### 前端策略（`frontends`）

| `frontends` | 运行时依赖 | 运行行为 |
| --- | --- | --- |
| `["winui3", "xaml-islands"]` *（默认）* | 无（Windows 10 2004+ 开箱即用） | 系统存在 Windows App Runtime 2 时启用 WinUI 3，否则无缝回退至系统内置 XAML Islands。 |
| `["winui3"]` | Windows App Runtime 2 | 体积更小；若目标机器缺失运行时则引导用户安装 Windows App Runtime。 |
| `["xaml-islands"]` | 无（系统内置 Windows 10 2004+） | 始终使用系统 XAML Islands，不链接 WinUI 3 头文件。 |

## 构建、运行与调试

```powershell
# 构建原生程序、配套应用 CLI 与 Skill
bern build --target windows

# 构建并直接启动应用
bern run --target windows
```

构建 WinUI 3 时可设置 `BERN_WINDOWS_STARTUP=auto`，让 XAML 初始化合成器的同时创建页面和菜单，布局完成后再激活窗口。每次渲染回调都带有低优先级的调度回退，合成暂停时也能显示窗口。此顺序仅用于常规启动时单独打开的统一标题栏主窗口。再次打开、文件激活、托盘、声明了对话框的应用、附属窗口和自定义图标保留原顺序。

设置 `BERN_WINDOWS_STARTUP=parallel` 后，WinUI 3 初始化期间还可由 COM 多线程单元中的工作线程创建引擎。仅在引擎构造过程不依赖界面线程服务、同步剪贴板请求或特定线程持有的资源时选用。界面线程可在等待引擎时创建首个主窗口，完成初始快照、回调和窗口挂载后才处理发往界面线程的回调与激活消息。线程或 COM 初始化失败时按常规流程构造，引擎自身的启动错误只报告一次。该模式和 `auto` 适用相同的窗口条件，系统 XAML 启动顺序保持不变。

WinUI 3 使用统一菜单栏时，首个外层 `SplitPane` 立即创建两个面板。原生标题栏接入菜单后，根节点在 `Loading` 期间按原顺序挂载两个面板。首帧合成后，窗口在下一次 `Rendering` 回调中激活，让面板先按新的客户区高度完成布局。调度回退也会在激活前完成挂载。期间发生窗口命令时可同步完成挂载。嵌套分栏及后续挂载均沿用通常顺序。页面在挂载时请求 `default_focus` 的情况下，窗口会在焦点计时器运行前同步挂载面板并激活。

原生视图可在 `#if BERN_WINUI && BERN_FIRST_FRAME` 中注册静态 `bern::Host::WinUIStartup` 回调，在进程取得单实例所有权后开始独立准备设备。回调必须立即返回，不得访问 XAML 或引擎，并须保留设备不可用时的回退路径。未注册回调的视图不会额外创建设备。

在内存有限的构建机上，可为构建进程设置 `CARGO_BUILD_JOBS=1`，让 Windows 的每个 C++ 源文件单独编译。编译器处理完一个文件就释放内存，较大的界面会按完整组件分组编译，每组使用一条独立编译命令。链接器从响应文件读取各组的对象文件名。每个所选前端的样式、原生视图和窗口均只定义一次，编译选项和前端选择保持不变。

Windows 将全屏窗口报告为 `FullScreen`。还原时回到先前的普通或最大化窗口。最小化窗口先回到最小化前的状态。两种 Windows 前端在窗口已最小化或未激活时退出全屏，都会等窗口重新激活后再恢复先前的最大化状态。异步保存完成时，如果窗口已重新打开或草稿已有新修改，窗口会保持打开。WinUI 3 还会在切换窗口模式时保留普通窗口的位置和大小。确认关闭后，窗口先退出全屏再释放标题栏输入区域。取消关闭则保留全屏。请求退出应用时，宿主等待当前窗口的关闭确认或保存完成。取消、草稿变更、保存失败或窗口还原失败都会中止退出。窗口状态操作的超时只作用于当前命令和对应的窗口实例。退出全屏时恢复固定尺寸和无边框窗口的限制。原生确认框无法显示时取消该次请求，窗口保持打开。对话框窗口使用自身的原生按钮确认关闭，无需在同一 XAML 根上再打开一个对话框。同一所属窗口保留已打开的对话框，并拒绝第二个对话框。

如果子对话框有需要确认的修改、尚未作出的关闭决定或正在进行的保存，直接关闭父窗口会被拒绝。父窗口自身需要弹出确认框时，也请先关闭子对话框。退出应用时，宿主会先处理子对话框，等系统完成关闭后再询问是否关闭父窗口。保存期间再次编辑会使原关闭决定失效，已开始的保存会继续执行。如果对话框草稿已修改，但原生对话框未能显示，等窗口可以显示对话框后，重新打开或激活它即可重试并保留原有内容。

确认关闭时，原生对话框会暂停鼠标和键盘编辑。取消后，如果原输入框仍可用，焦点会回到该输入框。保留的对话框在重新显示前报告为隐藏且未聚焦，期间仍会同步语言和外观变化。

**首次构建说明**：首次编译时，Bern 会调用 `cppwinrt.exe` 在 `target/bern-winrt/` 下生成 C++/WinRT 投影头文件并编译预编译头（每个构建配置约占 2.4 GB 磁盘空间）。后续增量构建会直接复用预编译头，通常数秒即可完成。

应用启动后可通过 `target/bern/windows/bin/` 中的配套 CLI 进行控制：

```powershell
target\bern\windows\bin\tasks.exe --help
target\bern\windows\bin\tasks.exe window screenshot --output win.png
```

常用调试环境变量：

| 环境变量 | 作用 |
| --- | --- |
| `BERN_FORCE_ISLANDS=1` | 在已安装 Windows App Runtime 2 的机器上强制走 XAML Islands 回退前端，便于验证兼容性。 |
| `BERN_APP_RUNTIME=installed\|inbox\|none` | 限制启动时探测运行时的来源，用于测试回退路径。 |
| `BERN_APPEARANCE=light\|dark` | 覆盖系统浅色/深色主题。 |
| `BERN_FRAME_RATE=1` | 在所有窗口上显示 WinUI XAML 帧率计数器。 |
| `BERN_TRACE=<rules>` | 开启性能追踪（也可通过 `bern run --trace` 传入）。 |
| `BERN_SNAPSHOT_DIR=<dir>` | 将窗口截图输出到 `<dir>`。 |

## 平台行为与适配要点

- **标题栏与侧边栏**：Fluent 自定义标题栏已展示应用图标（取自 `.ico` 位图）与标题，因此 `SidebarHeader(role: title)` 在 Windows 上会自动省略，避免重复。
- **系统托盘与开机自启**：`StatusItem` 在 Windows 通知区域创建托盘图标与系统弹出菜单，关闭全部窗口后进程继续常驻托盘。`Switch(login_item: true)` 直接管理当前用户的开机启动项。
- **自定义媒体内核**：当引擎注册自定义 `MediaKernel` 时，`Video` 会提供 `SwapChainPanel` 与垂直同步（vblank）帧时钟。
- **网页视图**：在目标中开启 `webview = true` 后，`WebPage` 使用系统 WebView2。
- **行内 Markdown**：`Text(markdown)` 在 Windows 上会去除标记并以纯文本显示。
- **菜单栏**：`MenuBar` 在主标准窗口上渲染为原生 WinUI 3 / XAML Islands `MenuBar`（次级、对话框、工具与设置窗口不挂载）。在 WinUI 3 下，主窗口声明 `chrome: unified` 时会将原生 `MenuBar` 直接融合进 `TitleBar` 单层显示，与图标、页面工具、拖拽区和系统窗口按钮并排；其余情况与 XAML Islands 仍在内容区上方独立显示菜单栏行。
- **凭据存储**：`bern::secrets` 使用当前用户级 Windows DPAPI（`CryptProtectData`，并通过 `OptionalEntropy` 绑定应用标识与键名）加密每条凭据，再原子写入 `%LOCALAPPDATA%\<bundle_id>\bern-credentials\`。这样既不弹窗、仍绑定本机当前 Windows 用户，又彻底解除 Windows 凭据管理器 2560 字节的体积上限（便于保存长 Cookie 或多账号凭据）；历史写入 Windows 凭据管理器的旧条目会在读取时自动懒迁移并清理，写入与删除时也会同步清理旧条目。
- **原生视图**：可通过 `NativeView(windows: "...")` 挂载同仓的 WinUI 3 / C++ 视图。详见 [原生视图](../Topics/Native-Views.md)。

## 打包与签名

```powershell
bern package --target windows
```

`bern package --target windows` 会执行 Release 构建，并在 `target\bern\dist\` 下生成两份分发包：

- `<app>-<version>-windows-<arch>.msi` *（默认）* — 标准用户级 Windows Installer 安装包（无需管理员权限或 UAC 弹窗；使用 Windows 内置 `makecab.exe` 与 `msi.lib` 构建，无需额外安装 WiX；纯声明式数据表、不含自定义执行体；自带原生安装目录选择向导，并在升级旧版 `.msi` 或历史 `-setup.exe` 时自动记住用户自定义的旧安装路径；自动填充 PE `File.Version` 与 `MsiFileHash` 并清理遗留的 `uninstall.exe` 与旧卸载注册表项；支持 `msiexec /i <pkg>.msi INSTALLDIR="D:\Apps\MyApp" /qn` 静默安装与系统“设置 > 应用”原生卸载）。在 `[targets.windows]` 设置 `installer = "exe"` 可切换生成单窗口 Direct2D 安装程序 `<app>-<version>-windows-<arch>-setup.exe`。
- `<app>-<version>-windows-<arch>.zip` — 绿色便携压缩包，内含主程序、App-Local CRT 运行库 DLL、配套 CLI 与 Skill。

当 `Bern.toml` 声明了自定义 Windows 目标名（例如按单前端拆分 `[targets.windows-win11]` 与 `[targets.windows-win10]`）时，产物文件名会自动使用目标名替代 `windows`（`<app>-<version>-<target>-<arch>.msi`、`-setup.exe`、`.zip`），避免多个 Windows 目标在 `target\bern\dist\` 中互相覆盖。

未签名时 Windows SmartScreen 会对新程序弹出警告。可通过配置用户证书存储区的 SHA-1 指纹或 `.pfx` 证书路径，让 Bern 自动对主程序与安装包执行带时间戳的 SHA-256 签名：

```powershell
# 使用当前用户证书存储区中已安装的证书
$env:BERN_WINDOWS_CERTIFICATE = "0123456789ABCDEF..."
bern package --target windows

# 或使用 .pfx 证书文件
$env:BERN_WINDOWS_CERTIFICATE = "C:\certs\release.pfx"
$env:BERN_WINDOWS_CERTIFICATE_PASSWORD = "your-password"
bern package --target windows
```

如果你的 Bern 应用是公开开源项目并通过 GitHub Actions 发布，也可以直接向 [SignPath Foundation](https://signpath.org/) 申请免费的 Windows 公共信任 Authenticode 代码签名，无需自行购买商业证书。

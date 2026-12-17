[English](../Compare.md) · **简体中文**

# 跨平台框架对比

<p align="center">
<a href="https://github.com/zed-industries/zed/tree/main/crates/gpui"><img alt="GPUI" src="https://img.shields.io/badge/GPUI-084CCF?style=for-the-badge&logo=zedindustries&logoColor=white"></a>
<a href="https://dioxuslabs.com"><img alt="Dioxus" src="https://img.shields.io/badge/Dioxus-4A5568?style=for-the-badge"></a>
<a href="https://flutter.dev"><img alt="Flutter" src="https://img.shields.io/badge/Flutter-02569B?style=for-the-badge&logo=flutter&logoColor=white"></a>
<a href="https://reactnative.dev"><img alt="React Native" src="https://img.shields.io/badge/React%20Native-20232A?style=for-the-badge&logo=react&logoColor=61DAFB"></a>
<a href="https://uniapp.dcloud.net.cn"><img alt="uni-app" src="https://img.shields.io/badge/uni--app-4A5568?style=for-the-badge"></a>
<br>
<a href="https://nsh.dev"><img alt="NSH" src="https://img.shields.io/badge/NSH-0D9488?style=for-the-badge"></a>
<a href="https://exact.expo.dev"><img alt="Exact" src="https://img.shields.io/badge/Exact-4630EB?style=for-the-badge"></a>
<a href="https://www.electronjs.org"><img alt="Electron" src="https://img.shields.io/badge/Electron-47848F?style=for-the-badge&logo=electron&logoColor=white"></a>
<a href="https://tauri.app"><img alt="Tauri" src="https://img.shields.io/badge/Tauri-24C8D8?style=for-the-badge&logo=tauri&logoColor=white"></a>
<a href="https://avaloniaui.net"><img alt="Avalonia" src="https://img.shields.io/badge/Avalonia-8B44AC?style=for-the-badge&logo=avaloniaui&logoColor=white"></a>
<a href="https://www.qt.io"><img alt="Qt" src="https://img.shields.io/badge/Qt-41CD52?style=for-the-badge&logo=qt&logoColor=white"></a>
</p>

每个跨平台 UI 框架都在回答同一个问题：一份代码，怎样变成各平台上的界面。回答不同，取舍也不同。以下内容依据各项目的官方文档整理，侧重架构与结构上的差异；Bern 自身的展示应用实测数据见 [README](../../README.zh-CN.md#实测数据)，编译器与内部架构说明见[架构总览](Architecture.md)。

## 什么是“真原生”：系统原生控件 vs. 自绘渲染引擎

在跨平台 UI 讨论中，“原生”这个词常常被混用：把 Rust、C++ 或 Dart 代码编译成原生机器码，并**不等于**界面本身是原生的——如果框架只是打开一块 GPU、Skia 或 Canvas 画布，在里面自己画按钮、输入框、滚动条和菜单，它依然是**自绘 UI**，而不是操作系统原生界面。

| 对比维度 | 真系统原生 UI（Bern 默认） | 自绘引擎（GPU / Skia / Canvas） | WebView / 内嵌浏览器 |
| --- | --- | --- | --- |
| **控件来源** | 构建期直接生成各平台第一方原生界面代码（SwiftUI、WinUI 3 / 系统 XAML、GTK 4、Qt 6 Quick、Jetpack Compose） | 框架自己在 GPU / Skia / Canvas 画布上逐像素绘制控件外观 | 在浏览器内核中渲染 HTML / CSS / JS |
| **文字排版、中文输入法与无障碍** | 完全由操作系统原生提供（VoiceOver、讲述人、TalkBack、Orca、系统拼写检查与 IME 组合态） | 需要框架按平台重新实现，边界交互与系统细节容易滞后 | 由浏览器内核提供，遵循网页而非系统桌面/移动控件惯例 |
| **系统改版与原生材质** | 随操作系统升级自动获得（Liquid Glass、Mica / Acrylic、libadwaita、Material You、动态字体） | 每次系统改版都需要框架或开发者手动重画主题、追赶模仿 | 需要靠自定义 CSS 样式去模拟各系统外观 |
| **可验证的无框架锁定** | `bern eject` 随时导出标准 `.xcodeproj`、Visual Studio `.sln`、Gradle、Qt 6 CMake 工程，后续维护无需依赖 Bern CLI、编译器或任何自绘渲染器 | 深度绑定在框架自有的渲染器与控件树上 | 绑定在 WebView 桥接层与前端技术栈上 |
| **统一 GPU 渲染能力** | 作为显式可选后端提供（`ui = "gpui"`、`ui = "gpui-md3e"` 或第三方 GPUI 套件），绝不混淆为系统原生 | 始终为自绘，无法切换为真实系统原生工具链 | 仅限网页渲染 |

## 四条技术路线

<picture>
<source media="(prefers-color-scheme: dark)" srcset="../Assets/compare/routes-dark.svg">
<img alt="四条技术路线：构建时生成原生界面代码（Bern）、运行时协调原生视图（React Native、uni-app x、NSH、Exact）、自带渲染引擎（Flutter、GPUI、Avalonia、Qt）、网页技术（Electron、Tauri、Dioxus、uni-app）" src="../Assets/compare/routes-light.svg" width="100%">
</picture>

前两条路线得到的是**真正的系统原生控件**：外观、无障碍、中文输入法、字形渲染、滚动手感和深浅色全部由操作系统直接负责，代价是各平台控件遵循各自的系统规范而不完全一致。后两条路线则是在每个平台上自己画出一套界面（哪怕二进制是原生编译的，GPU / Skia / Canvas 绘制的控件依然属于自绘 UI）或携带浏览器内核——代价是要自己重新实现并长期追赶各平台的设计规范与交互细节。

## 界面来源与随应用携带的运行时

<picture>
<source media="(prefers-color-scheme: dark)" srcset="../Assets/compare/landscape-dark.svg">
<img alt="界面来源与随应用携带的运行时：Bern 在系统原生控件、携带最少的一角" src="../Assets/compare/landscape-light.svg" width="100%">
</picture>

上图按架构示意，不代表优劣：横轴是界面元素来自系统控件还是框架自绘、网页；纵轴是应用要随身携带多少运行时（浏览器内核、JS 引擎、渲染引擎、语言运行时）。

## 编译期原生源码生成 vs. 运行时布局与 Plan 虚拟机

同样是“Rust 核心搭配原生平台视图”，不同框架在编译期与运行时的职责划分仍有明显差别：

- **Bern（编译期生成原生界面代码）**：在构建期把 `ui!` 声明降级为共享 IR，直接生成各平台自己的原生 UI 代码（SwiftUI、WinUI 3 / 系统 XAML、GTK 4 + libadwaita、Qt 6 Quick、Jetpack Compose，以及可选 GPUI `ui = "gpui"` / Material 3 Expressive `ui = "gpui-md3e"` 与 Web DOM/WASM）。在系统原生目标上，布局、主题、无障碍与标准控件全部交由系统框架负责，默认不携带布局引擎或 JS 运行时，且随时可通过 `bern eject` 导出独立原生 IDE 工程。
- **NSH（运行时 Taffy 布局 + 原生/自绘混合）**：跨平台保留 Rust 引擎与 Taffy 统一布局计算；在 macOS、iOS、Android 与 Linux 上挂载原生视图容器与少量原生控件（文本输入、滚动、WebView、移动端底栏等），常用控件由 `nsh/base` 提供无样式层交由应用或 Tailwind 自定样式；Windows 端采用 Win32 + Direct2D/DirectWrite 全自绘。默认 TSX 模式在原生端内嵌 QuickJS-NG（纯 Rust 与 Web 模式不含 QuickJS），并支持 `.nshpkg` 动态沙箱插件。
- **Exact（Contract DSL → 静态 Plan 字节码 + Rust 虚拟机）**：将 `.contract` 声明编译为静态 Plan 字节码，原生端由 Rust `runner` VM 与补丁版 Taffy 执行布局（使用 TypeScript 逻辑时附带首帧后延迟加载的 Hermes；纯 Rust 或声明式 HTTP 源零 JS 引擎；Web 端约 20 KB DOM 运行时）。Apple 端（AppKit/UIKit，不用 SwiftUI）与 Web 映射原生控件，Android 主体通过 HWUI Canvas 自绘 Material 3 并混搭原生输入框/弹窗，Linux（Wayland/DRM-KMS + Vello/tiny-skia）与 Windows（早期 DX11/CPU）完全自绘。

## 技术路线

<picture>
<source media="(prefers-color-scheme: dark)" srcset="../Assets/tables/technology-dark.svg">
<img alt="十二个框架的技术路线：写界面与业务逻辑的语言、界面怎么画、随应用携带什么、许可证" src="../Assets/tables/technology-light.svg" width="100%">
</picture>

## 平台与能力

<picture>
<source media="(prefers-color-scheme: dark)" srcset="../Assets/tables/capabilities-dark.svg">
<img alt="平台与能力：各框架对 macOS、Windows、Linux、移动端、Web 的支持，以及原生外观、Skills + CLI 与编译期检查；Bern 全平台支持且三项能力都具备" src="../Assets/tables/capabilities-light.svg" width="100%">
</picture>

- **移动端**：iOS / iPadOS 与 Android（并覆盖 watchOS、Wear OS、tvOS 与 Android 电视）。React Native 的桌面版本由微软维护，uni-app 另覆盖小程序与鸿蒙；Bern 覆盖的桌面、手机、平板、手表与电视目标均已在真机实际测试通过，并支持打包 `.ipa` 与 `.apk`。
- **原生外观**：控件就是平台自己的控件，外观、无障碍与输入法由系统提供。Qt Widgets、uni-app x、NSH（`nsh/base` 无样式基础控件与 Windows Direct2D 自绘）以及 Exact（Apple 与 Web 为原生，Android 主体自绘、Linux / Windows 全自绘）记为部分。
- **Skills + CLI**：Bern 从同一份命令目录生成应用领域命令 CLI 和 `SKILL.md`，人和 Agent 使用相同的命令。Exact 内置面向 AI 代理的确定性界面驱动接口（`tree` / `tap` / `screenshot` / `clock`），记为部分。其他框架可以借助无障碍接口或 Playwright、Flutter Driver 等测试工具从外部自动化。
- **编译期检查**：翻译缺失、功能在某个布局没有入口、入口没有登记功能，都由编译器直接报错（见[为 AI 而建](../../README.zh-CN.md#为-ai-而建)）。其他框架多借助 lint、翻译工具或测试发现这类问题。
- **成熟度**：Electron 与 Qt 非常成熟；Flutter、React Native、uni-app、Tauri 与 Avalonia 成熟；Dioxus 发展中；GPUI 支撑着 Zed 编辑器，通用组件仍在早期；NSH 持续公开发布、仍在演进；Exact 处于 pre-1.0 实验阶段（每日变更）；Bern 是早期预览。

## 性能与资源

界面层和逻辑层用什么语言、怎样执行，决定了运行时的开销上限：原生编译且没有垃圾回收的语言最省，JIT 与字节码解释的语言需要携带引擎、占用更多内存。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="../Assets/compare/languages-dark.svg">
<img alt="前后端语言与执行方式：Bern 的界面层是各平台原生 UI 代码（Swift、C++、Rust），逻辑层是 Rust，同进程经 C ABI 调用，没有垃圾回收" src="../Assets/compare/languages-light.svg" width="100%">
</picture>

同样一个只显示一行字的窗口，各框架的包体、启动时间与内存差别很大。下图在同一台 CI 虚拟机（GitHub 托管的 Apple M1）上实测：各框架用自己的工具打 release 包，测量时轮流启动，每个 10 次取中位数。脚本在 [benchmarks/](../../benchmarks/) 中，可以在 Actions 里重新运行 Benchmarks 工作流。

<picture>
<source media="(prefers-color-scheme: dark)" srcset="../Assets/compare/resources-dark.svg">
<img alt="Hello World 的资源占用（11 框架同机实测）：Bern 包体 6.1 MB、启动 0.46 秒、内存 19 MB；Exact 16 MB、0.58 秒、19 MB；NSH 21 MB、0.45 秒、19 MB；GPUI 4.3 MB、0.36 秒、27 MB；Electron 301 MB、1.22 秒、78 MB" src="../Assets/compare/resources-light.svg" width="100%">
</picture>

## 怎么选

<picture>
<source media="(prefers-color-scheme: dark)" srcset="../Assets/tables/choose-dark.svg">
<img alt="怎么选：Electron、Tauri、Flutter、React Native、Avalonia、Qt、GPUI、Dioxus、uni-app、NSH、Exact 与 Bern 各自适合的场景和代价" src="../Assets/tables/choose-light.svg" width="100%">
</picture>

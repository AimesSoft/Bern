# Bern GPUI 补丁

此处保留 crates.io 发布源码中的 `gpui-pre`、`gpui-pre-apple`、`gpui-pre-linux`、
`gpui-pre-wgpu`、`gpui-pre-windows` **0.3.16**。包元数据标明上游快照为 Zed
`344bcda`。各包的原作者声明与 `LICENSE-APACHE` 均保留。上游为
https://github.com/zed-industries/zed 中的 `crates/gpui`、`crates/gpui_apple`、
`crates/gpui_linux`、`crates/gpui_wgpu`、`crates/gpui_windows`。

修改仅限定在输入派发、实时背景模糊与 Wayland 帧调度范围：

- 核心（`gpui-pre`）：识别前派发原始 `TouchEvent`，监听器可等越过阈值才认领；认领时取消原识别器，不生成误点击或惯性。
- 核心（`gpui-pre`）：新增 `PlatformInput::Stylus` 及 `StylusEvent`、`StylusPhase`、`StylusDevice`。触控笔输入转换为常规鼠标事件（笔尖与笔杆按键、点击计数）参与命中测试、捕获与拖拽，`Window::stylus_sample` 提供压力、倾斜、旋转与悬停距离，下一次非笔指针输入时重置。
- 核心（`gpui-pre`）：更新 `InputModality` 时忽略长按自动重复的 `KeyDown { is_held: true }`，避免鼠标或触控笔交互期间反复切换输入模式导致整窗重绘；新增 `PlatformWindow::presented_fps` / `Window::presented_fps`（Linux Wayland 下由 `wp_presentation` 提供，其余平台返回 `None`）与按需开启的周期性阶段耗时统计（`BERN_GPUI_PROFILE`）。
- Wayland（`gpui-pre-linux`）：绑定 `wl_touch`，保留触点起始 surface，派发精确逻辑坐标，seat 或设备失效时取消。
- Wayland（`gpui-pre-linux`）：绑定 tablet-v2，按帧把工具事件派发为触控笔事件：笔杆按键映射为右键、中键，按下时记录弹层 grab 所需 serial，用 cursor-shape 设置笔光标，离开感应范围时释放仍按住的按键；跟踪快捷键面板及其 group、ring、strip、dial，移除时一并销毁。
- Wayland（`gpui-pre-linux`）：为活跃、可见且非交互式缩放的窗口支持可配置及 niri 自动识别的无帧回调限制调度（`BERN_GPUI_UNCAPPED`），同时保留 `FramePacer` 跳过绘制时的定时器退避、隐藏/失焦/缩放/提交失败时的 `wl_surface::frame` 回落，以及仅对真正不透明且无 CSD 阴影与圆角的表面启用不透明区域优化；绑定 `wp_presentation` 提供基于硬件时间戳的 `presented_fps()` 与可选的刷新间隔 `calloop` 定时器节拍（`BERN_GPUI_FRAME_PACING` 或套件默认策略）。
- X11（`gpui-pre-linux`）：接收 XI 2.2 直接触屏事件，跟踪触点并去除其兼容鼠标重复事件，不拦截触控板。
- X11（`gpui-pre-linux`）：将已启用的 XInput2 数位板触控笔设备映射为 `PlatformInput::Stylus` 事件，支持压力、距离、倾斜、旋转、笔杆按键、未映射滚轮透传，以及离开感应区、Grab、窗口销毁和设备移除时的按键释放。
- Windows（`gpui-pre-windows`）：派发 `WM_POINTER` 触屏联系点，维持触点身份，丢失捕获或窗口时取消，并去除兼容鼠标重复事件。
- Apple Metal 渲染器（`gpui-pre-apple`）：引入用于 macOS 上的元素级实时 `BackdropBlur` 渲染管线。
- wgpu 渲染器（`gpui-pre-wgpu`）：引入用于 Linux 与 Windows 上的元素级实时 `BackdropBlur` 渲染管线，并支持按需后端选择（`BERN_WGPU_BACKEND`，含优先硬件 Vulkan 且始终将硬件 GPU 排在软件渲染器之前的 `vulkan-first`）、呈现模式/帧延迟/耗时诊断（`BERN_WGPU_PRESENT_MODE`、`BERN_WGPU_FRAME_LATENCY`、`BERN_WGPU_INFO`、`BERN_WGPU_TIMING`）以及非 OpenGL 后端的可选异步离屏呈现（`BERN_WGPU_ASYNC_PRESENT`，含同步停止与 swapchain 重配置恢复）。

Bern 运行时及生成应用的根 manifest 都写入对应 patch；Cargo 不会自动采用依赖 manifest 内的 patch。
不改 Cargo registry 缓存；本目录不保留构建输出、Cargo.lock、registry 缓存元数据或 Git 元数据。

[English](../../Platforms/Android.md) · **简体中文**

# Android 与 Wear OS

Bern 将 Android 目标（`platform = "android"`）编译为原生的 **Jetpack Compose（Material 3）** 应用，最低支持 **Android 8.0（API 26）**，覆盖手机、平板与 Android TV；将 Wear OS 目标（`platform = "wearos"`）编译为 **Wear Compose Material 3** 应用，默认同样最低支持 **Android 8.0（API 26）**（可通过 `android.min_sdk` 自定义，例如上架 Google Play 的 Wear OS 3.0+ 应用可设为 `30`）。两者均可在 macOS、Linux 或 Windows 上构建。

## 环境准备

- **Rust 1.100+**（`rustup update`）。
- **Android Studio** 及 **Android SDK**、**Android NDK**（通过 SDK Manager → SDK Tools 安装）。若安装在非默认路径，请设置 `ANDROID_HOME`（或 `ANDROID_SDK_ROOT`）。
- **Gradle 9.4 或更新版本**位于 `PATH` 中（也可通过 `BERN_GRADLE` 指定路径，通过 `BERN_JAVA_HOME` 指定 JDK）。
- 安装与目标 ABI 匹配的 Rust 编译目标：

```bash
# 默认必需 ABI（arm64-v8a）
rustup target add aarch64-linux-android

# Wear OS 默认发布打包所需（32 位 armeabi-v7a），Android 目标按需安装
rustup target add armv7-linux-androideabi

# 若在 `abis = [...]` 中声明了 x86_64，请一并安装
rustup target add x86_64-linux-android

bern doctor
```

## `Bern.toml` 配置

```toml
[app]
id = "tasks"
bundle_id = "com.example.tasks"
version = "0.1.0"
name = "Tasks"
cleartext_http = false       # 允许明文 HTTP（自动写入 networkSecurityConfig）
background_audio = false     # 开启前台媒体播放服务
overlays = false             # 启用 SYSTEM_ALERT_WINDOW 悬浮层权限

[app.icon]
default = "assets/icon.png"
android = "assets/android/res"  # 可选：PNG 或 Android res/ mipmap 目录

[targets.android]
platform = "android"
ui = "compose"
abis = ["arm64-v8a"]            # 可选值："arm64-v8a"、"armeabi-v7a"、"x86_64"
android = { network = true, multicast = false, audio_settings = false, all_files_access = false, install_packages = false, cxx_runtime = false, min_sdk = 26 }

[targets.wearos]
platform = "wearos"
ui = "compose"
# 省略 `abis` 时，Wear OS 发布打包默认同时输出 64 位与 32 位（`["arm64-v8a", "armeabi-v7a"]`）
abis = ["arm64-v8a", "armeabi-v7a"]
# 默认 `min_sdk = 26`（Android 8.0）；上架 Google Play 的 Wear OS 应用可提高至 `30`（Wear OS 3.0）或更高
android = { standalone = true, min_sdk = 26 }
```

### Android 目标选项（`android = { ... }`）

| 选项 | 适用目标 | 用途 |
| --- | --- | --- |
| `network` | Android / Wear OS | 声明 `INTERNET` 与 `ACCESS_NETWORK_STATE` 权限。 |
| `multicast` | Android / Wear OS | 声明 `CHANGE_WIFI_MULTICAST_STATE`，用于局域网设备发现（mDNS/SSDP）。 |
| `audio_settings` | Android / Wear OS | 声明 `MODIFY_AUDIO_SETTINGS` 权限。 |
| `all_files_access` | Android | 声明 `MANAGE_EXTERNAL_STORAGE`（运行时调用 `bern::platform::ask_all_files` 引导授权）。 |
| `install_packages` | Android | 声明 `REQUEST_INSTALL_PACKAGES`，允许应用通过 `bern::platform::open_path` 拉起系统安装器安装本地 APK。 |
| `cxx_runtime` | Android / Wear OS | 当原生 C++ 依赖需要时，从 NDK 打包 `libc++_shared.so`。 |
| `standalone` | Wear OS | 写入 `com.google.android.wearable.standalone` 元数据（默认 `true`）。 |
| `min_sdk` | Android / Wear OS | 设置 Gradle 的 `minSdk` 与 NDK 目标 API 级别（范围 `26`–`36`，Android 与 Wear OS 默认均为 `26`；上架 Google Play 的 Wear OS 应用可设为 `30` 或更高）。 |

## 构建、运行与调试

```bash
# 检查声明（Wear OS 会强制检查 B401 Layout(size: watch) 覆盖）
bern check --target android
bern check --target wearos

# 构建 APK 与 Gradle 工程
bern build --target android
bern build --target wearos

# 安装并启动到已连接的 USB 真机或模拟器，同时建立 adb IPC 转发
bern run --target android
bern run --target wearos
```

`bern run` 会通过 `adb` 安装并启动应用，并自动建立 `adb forward` 通道，开发机可直接通过配套应用 CLI 操控手机、平板、电视或手表上的运行实例：

```bash
# 操控运行中的 Android 应用
target/bern/android/bin/tasks window screenshot --output android.png

# 单独操控运行中的 Wear OS 应用
target/bern/wearos/bin/tasks --engine wearos window screenshot --output wear.png
```

## 平台行为与适配要点

- **Material 3 与动态取色**：遵循 Material 3 设计语言，自动适配 Android 12+ 与 Wear OS 系统动态取色与深浅色切换。绑定 `WindowSet(dynamic_color: <bool>)` 可在运行时开关系统动态取色：为 `false` 时禁用 `dynamicDarkColorScheme` / `dynamicLightColorScheme`（以及 Wear OS 的 `dynamicColorScheme`），回退至 `[theme].brand_seed` 或标准 Material 3 配色方案。
- **存储访问框架（`content://`）与系统相册**：文件选择器返回 SAF `content://` URI，`files: "photo"` 会调用 Android 系统照片选择器（`PickVisualMedia` / `PickMultipleVisualMedia`）。可直接把返回的 URI 传给 `MediaSource`，或用 `bern::files::list` / `bern::files::walk` 遍历目录——Bern 内部自动桥接 SAF 文件描述符，无需拷贝文件。
- **应用专属外部目录**：`bern::platform::external_files_dir()` 调用 `Context.getExternalFilesDir(null)`，首次调用时由系统自动创建 `<共享存储>/Android/data/<包名>/files` 且无需运行时存储权限；外部存储不可用或只读时返回 `None`。
- **动态切换应用图标**：`[app.alternate_icons]` 自动生成 `<activity-alias>`，运行时通过 `WindowSet(icon:)` 切换桌面入口图标。
- **横竖屏锁定**：`Window(landscape: true)` 可在手机与平板上将 Activity 锁定为横屏。
- **Android TV**：运行时根据系统 TV 模式或 leanback 特性自动识别，启用 `Layout(size: tv)`、`window.tv`、`font(tv:)`、带 `TabAccessory` 的浮层侧边导航抽屉、方向键焦点（`default_focus: true`、列表行/开关/导航项焦点高亮以及 `Slider` 方向键步进）与遥控器 `Shortcut`（`escape` 对应返回，`space` 对应播放/暂停，方向键在焦点边缘触发）。
- **Wear OS**：所有可达的 `Adaptive` 块必须包含 `Layout(size: watch)`（`B401`），非手表分支在编译期裁剪。支持旋钮滚动、右滑返回、纯 Rust 动态 `Svg`（`BSVG`）与进程内 `javascript = true`。
- **低内存设备与自适应图片缓存**：启动时读取 `ActivityManager.isLowRamDevice`（暴露为 `window.low_ram`）与 `ActivityManager.memoryClass`，按设备可用堆内存动态决定图片内存缓存上限，并在低内存手机、电视与手表上采用更克制的缓存策略。在低内存或启用 `reduce_motion` 时，图片解码与展示也会优先降低内存占用并跳过高开销的模糊与淡入淡出过渡。
- **原生视图**：可通过 `NativeView(android: "...")`（或 `wearos: "..."`）挂载同仓的 Jetpack Compose / Android 视图。详见 [原生视图](../Topics/Native-Views.md)。
- **不适用能力**：`MenuBar`、`StatusItem` 与 `Switch(login_item: true)` 会被安全视作不适用而不报错。

## 打包与签名

```bash
bern package --target android
bern package --target wearos
```

`bern package` 会在 `target/bern/dist/` 下同时生成 Release 版 **`.apk`**（用于直装测试）与 **`.aab`**（用于上架 Google Play）。当发布构建包含多个 ABI 时（`wearos` 默认同时构建 `arm64-v8a` 与 `armeabi-v7a`），会按架构分别写出 `<应用>-<版本>-<平台>-<架构>.apk`，同时生成一个包含全部架构的 `.aab`。调试用的 `bern build` 与 `bern run` 仍仅编译列表中的第一个 ABI。

未设置签名环境变量时，产物使用调试密钥签名（仅限本机测试，应用商店会拒绝）。发布签名请配置以下环境变量：

```bash
export BERN_ANDROID_KEYSTORE="/path/to/release.jks"
export BERN_ANDROID_KEYSTORE_PASSWORD="store-password"
export BERN_ANDROID_KEY_ALIAS="release"
# 可选：省略时默认与 BERN_ANDROID_KEYSTORE_PASSWORD 相同
export BERN_ANDROID_KEY_PASSWORD="key-password"

bern package --target android
```

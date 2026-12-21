[English](../../Reference/Logs.md) · **简体中文**

# 运行日志

Bern 提供进程级运行日志子系统（`bern::logs`），在**发布版本（Release）**与调试版本中均默认可用。应用可以按条件读取环形缓冲区中的结构化日志、订阅节流更新、在运行时免重启调整日志级别、导出纯文本，并按需开启异步落盘轮转——无需终端或调试器即可在七端前端制作应用内置的「运行日志」界面。

## 日志来源

每条捕获的日志均包含单调递增序号 `seq`、UTC 毫秒时间戳 `timestamp_ms`、级别 `level`、来源 `source`、目标模块 `target` 与正文 `message`：

| 来源 | 说明 |
| --- | --- |
| `app` | 应用通过 `bern::logs::info!` / `warn!` / `error!` / `debug!` / `trace!`、`bern::logs::write` 或标准 `log` crate 桥接（`bern::logs::install_log_bridge`）写入的日志 |
| `runtime` | Bern 引擎宿主生命周期事件（`bern.host`）与失败命令错误（`bern.command`；绝不自动记录命令参数） |
| `frontend` | 七端原生宿主层通过 `bern_log` 回传的诊断信息（`bern.swiftui`、`bern.winui3`、`bern.qt`、`bern.gtk`、`bern.gpui`、`bern.compose`、`bern.web`） |
| `stdio` | 可选捕获的进程 `stderr` 与 `stdout` 输出行（`bern::logs::enable_stdio_capture`） |
| `panic` | 被捕获的命令/查询/唤醒 panic 以及链式进程 panic hook 记录 |

## 写入日志

应用引擎可直接写入结构化日志，也可桥接标准 `log` crate，使第三方 Rust 依赖的日志自动汇入同一缓冲区：

```rust
// 在引擎启动时桥接标准 `log` crate（幂等）。
let _ = bern::logs::install_log_bridge();

// 直接从应用代码写入日志。
bern::logs::info!("sync started");
bern::logs::warn!(target: "media.decoder", "retrying stream {}", id);
bern::logs::error!("failed to save workspace: {}", err);
```

内存环形缓冲默认以 `Level::Info` 级别常驻开启（默认保留最多 4,000 条或 4 MiB），可在运行时随时调整级别或容量：

```rust
bern::logs::set_level(bern::logs::Level::Debug);
bern::logs::configure(bern::logs::Config {
    level: bern::logs::Level::Info,
    max_entries: 5_000,
    max_bytes: 8 * 1024 * 1024,
});
```

## 在前端制作「运行日志」界面

为避免每次命令发布都全量拷贝大列表，建议在 `#[state]` 中仅维护一个轻量计数器 `log_revision: i64`，并通过只读 `#[queries]` 按前端筛选条件分页读取日志：

```rust
// 在引擎首次 `wake` 时订阅（默认 200 ms 节流合并突发日志）。
if self.log_sub.is_none() {
    if let Some(waker) = bern::wake::waker() {
        self.log_sub = Some(bern::logs::subscribe_waker(waker));
    }
}

// 按界面过滤条件查询最新 200 条日志。
let filter = bern::logs::LogQuery::tail(200)
    .min_level(bern::logs::Level::Info)
    .keyword(search_text);
let page = bern::logs::query(&filter);

// 导出带 UTC 时间戳的纯文本，用于剪贴板复制或保存文件。
let text = bern::logs::export_text(&filter);
```

## 可选落盘轮转与 stdio 捕获

磁盘持久化与 stdio 捕获均为按需开启，未启用时发布版本不会产生额外磁盘 I/O：

```rust
// 开启异步按大小轮转的文件日志（current.log + previous.log）。
let current_file = bern::logs::enable_file_logging(bern::logs::FileConfig::default())?;

// 读取上一次运行（例如崩溃前）的日志尾部，最多 256 KiB。
if let Some(previous) = bern::logs::read_previous_session(256 * 1024)? {
    // 在运行日志界面中展示上次运行诊断信息。
}

// 可选捕获 C/C++ 原生库向 stderr 打印的日志，同时保留向原终端的输出。
bern::logs::enable_stdio_capture(bern::logs::StdioCapture::stderr_only())?;
```

`bern::storage::logs_dir()` / `bern::logs::log_dir()` 在各平台的默认日志目录：

| 平台 | 默认日志目录 |
| --- | --- |
| macOS / iOS / watchOS | `~/Library/Logs/<bundle_id>` |
| tvOS | `~/Library/Caches/<bundle_id>/Logs` |
| Windows | `%LOCALAPPDATA%\<bundle_id>\Logs` |
| Linux | `$XDG_STATE_HOME/<bundle_id>/logs`（回退 `~/.local/state/<bundle_id>/logs`） |
| Android / Wear OS | `<filesDir>/<bundle_id>/logs` |
| Web | 仅内存缓冲（`None`；通过 `export_text` 复制或下载） |

## CLI 与会话命令

启用控制通道时，同一进程运行日志缓冲区也通过框架会话命令对外暴露：

| 命令 | 用途 |
| --- | --- |
| `logs.read` | 按条件读取 `LogPage`（`--after-seq`、`--min-level`、`--source`、`--target`、`--keyword`、`--limit`） |
| `logs.level` | 读取或动态修改当前最低日志级别（`--level trace\|debug\|info\|warn\|error`） |
| `logs.clear` | 清空当前内存日志缓冲区（保持单调递增序号不回退） |

## 前端 C 接口

原生前端通过以下 C 接口将宿主层诊断信息回传至同一缓冲区：

| 函数 | 用途 |
| --- | --- |
| `bern_log_level() -> u8` | 当前最低级别（`0` trace、`1` debug、`2` info、`3` warn、`4` error） |
| `bern_log(level, target, target_len, message, message_len)` | 写入一条来源为 `frontend` 的 UTF-8 日志 |

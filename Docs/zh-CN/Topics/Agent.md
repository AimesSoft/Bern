[English](../../Topics/Agent.md) · **简体中文**

# 内置助手

在需要助手的目标上开启 `agent`。生成器会给引擎装配相应的 Cargo feature。`[agent]` 提供初始值，密钥由运行时提供。需要临时脚本和插件时再开启 `javascript`。

```toml
[targets.macos]
platform = "macos"
agent = true
javascript = true

[agent]
base_url = "https://api.openai.com/v1"
model = "gpt-4o-mini"
api_key_secret = "agent.api_key"
max_steps = 12
step_timeout_ms = 30000
```

助手访问 `{base_url}/chat/completions`。请选择支持函数工具调用的兼容模型。Apple 平台使用 URLSession，Windows 使用 Windows HTTP 客户端，Linux 使用 libcurl，Android 手机、手表和电视使用 HttpURLConnection。浏览器通过 Fetch 流式读取，服务端需允许页面来源。独立 WebUI 的助手运行在原生引擎宿主。

同一引擎需要支持开启和关闭助手的目标时，在引擎包中声明可选 feature `bern-agent = ["bern/agent"]`。Bern 在生成启用助手的目标时自动打开它，应用使用 `#[cfg(feature = "bern-agent")]` 包含设置页和对话接口。

通过 Rust API 构建项目时，宿主可调用 `bern_compiler::config::load_build`，将 `settings.request(&context)` 的引用传给 `generate_with`、`plan_with` 和 `eject_with`。请求按目标名称选取助手设置。未启用助手的项目仍可使用原有的 `TargetConfig`、`BuildContext` 结构体字面量和生成方法。

## 接入设置页和对话框

应用可在引擎构造时调用 `bern::agent::settings().load()?` 填充设置页，也可在宿主启动后通过 `agent.settings` 访问同一份配置。用户可以测试草稿，也可以保存后在下一次任务使用。同步 UI 事件可调用 `settings.test_draft(draft, callback)`，返回的句柄支持 `cancel()`。示例包含原生密钥输入框和连接测试。

```rust
let agent = bern::agent::current()?;
let view = agent.settings.load()?;
let draft = bern::agent::Draft {
    provider: view.provider,
    base_url: view.base_url,
    model: view.model,
    cli_command: view.cli_command,
    key: bern::agent::KeyChange::Keep,
};
agent.settings.test(&draft).await?;
agent.settings.save(&draft)?;
let run = agent.start("Read the current application state", on_event);
```

打开设置面板或保存完成后，建议直接用 `SettingsView` 中的 `provider`、`base_url`、`model`、`cli_command` 回填可编辑表单草稿；密钥字段保持只写不回传明文，并在 `has_key` 为真时显示占位提示。`KeyChange::Replace(value)` 写入密钥，`Clear` 可配置免鉴权服务。改动 API 地址时需要明确选择密钥。读取接口返回 `has_key`、`persistent_secrets` 和 `cli_supported`。Web 和 tvOS 将输入的密钥保留在当前会话，其他受支持的原生宿主使用 Bern 的应用凭据存储。iOS 和 watchOS 模拟器构建会写入本应用的钥匙串标识。

把事件转交给 UI 事件循环。服务商通过 `reasoning_content` 返回的思考内容按片段触发 `ReasoningDelta { text }`，正文触发 `TextDelta`。示例在每个模型步骤收到首个非空思考片段时展开「思考过程」，用户可随时折叠。后台请求和子任务的片段不会显示在主对话里。`AwaitingApproval` 携带具体动作和请求 ID。用户选择后调用 `run.respond(id, approved)`，中断时调用 `run.cancel()`。已分发的写命令可能继续完成。每次任务只产生一个最终事件，取值为 `Completed`、`Cancelled` 或 `Failed`。

## 查找命令与阅读技能

启用 `agent = true` 后，内置助手直接使用运行中引擎的类型化命令目录。命令、参数、状态字段和类型说明与[外部 CLI 技能](../Guides/App-CLI-and-Skills.md)共用渲染逻辑。生成的引擎补充窗口类型、语言、播放器 ID 和项目手册。无需开启 IPC、JavaScript 或技能学习，也无需在运行时读取文件。构建产物不会再嵌入一份自动生成的手册。

对话开始时，助手会获得精简的技能索引和可用的命令 ID 或命名空间。模型可以按需查询详情。

| 工具 | 输入与结果 |
| --- | --- |
| `list_skills` | 浏览技能 ID、来源和摘要。 |
| `read_skill` | 以 `builtin:queries`、`developer:scan` 或已保存技能 ID（带或不带 `learned:` 前缀均可）读取详情。内置章节与开发者手册返回 Markdown，学习流程返回保存时的字段。 |
| `save_skill` | 挂载 `Skills` 后在主任务中可用。通过 `Action::RememberSkill` 授权新建或更新一条已保存技能（`id`、`when_to_use`、`procedure`）。 |
| `delete_skill` | 挂载 `Skills` 后在主任务中可用。通过 `Action::ForgetSkill` 授权按 `id` 删除一条已保存技能。 |
| `search_commands` | 通过关键词 `query`、命名空间 `namespace` 或类别 `category` 筛选命令 ID 和 CLI 路径。 |
| `describe_command` | 用规范 ID、CLI 路径或唯一的命令名作为 `target`，查看参数、返回值、错误码、关联类型和调用模板。 |

返回的 `next_cursor` 非空时，将它作为 `cursor` 传给同一工具，其他参数保持不变。较长的学习流程按页拼接 `procedure`，每页都保留 `id` 和 `when_to_use`。这样可以查阅超过单次 `help` 或 `catalog` 输出上限的目录。单独查阅文档不会触发学习。

在项目清单所在目录下创建 UTF-8 文件 `skills/scan/SKILL.md`。目录名用作技能 ID 后缀，摘要取自文件头的单行描述或首行标题。构建时只嵌入直接子目录中的普通文件，跳过符号链接。修改后重新构建。下面是一份示例手册。

```markdown
---
description: Scan a collection in batches
---
# Scan
Start a scan, then read pages from cursor zero until the result says done.
```

内置技能和开发者技能只读，使用 `builtin:` 和 `developer:` 前缀，与保存的经验分开。手册内容可能发送给模型服务商，请勿写入隐私数据或密钥。只读子任务能查阅查询和获准访问的元信息，不能读取开发者手册、学习流程或主任务的原始 `help` 和 `catalog` 输出。

`CliPolicy` 静态规则决定可见的命令和状态字段。白名单未列出 `help` 时仍可发现已允许的接口。显式禁止 `help`、动态过滤器拒绝手册检查或宿主拒绝只读手册授权，都会隐藏应用手册。执行时仍会单独检查真实参数。自定义 `CommandDispatcher` 可提供 `catalog()`，未提供时仍可通过 `builtin:application` 读取获准访问的帮助文本。

## 命令与插件

系统消息含已启用的插件清单。启动前可通过 `with_permissions` 指定命令策略和授权回调。默认允许查询和元信息，写操作及插件变更等待确认。脚本内部的每次 CLI 调用与直接调用共用解析和授权。单批最多 128 条命令，顺序执行；遇错后将剩余项标为跳过。

`exec_js` 接收异步函数体，用 `return` 返回 JSON，用 `await bern.cli(...)` 操作应用。安装时向 `install_js_plugin` 提供清单和源码。清单包含 `id`、`name`、`description` 和对象参数 schema，源码导出 `run(args)`。支持的 schema 关键字包括 `type`、`properties`、`items`、`required`、`additionalProperties`、`enum` 和 `description`。

```js
export async function run(args) {
  return {label: args.label, snapshot: await bern.cli("state")};
}
```

校验时在独立 QuickJS-NG 上下文装载候选模块，并关闭命令访问。确认并持久化成功后发布新版本，发出 `PluginsChanged`。模型在下一轮即可使用 `run_js_plugin`，应用可用 `agent.list_plugins()?` 读取清单、版本及启用状态，调用 `agent.run_plugin(id, args, on_event)`。运行中支持列出、禁用、启用、覆盖和卸载。新任务会从私有存储恢复已开启的模块。Web 在独立 Worker 中运行编译为 WebAssembly 的 QuickJS-NG，脚本只能使用受控的应用命令和语言内置能力。浏览器通过应用存储命名空间及安全来源下的 Web Locks 写入。tvOS 可能回收缓存中的应用数据。

执行 `bern run --manifest examples/agent/Bern.toml --target macos` 运行[示例](../../../examples/agent/Bern.toml)，也可选择 `web_app`。控制台流式显示回复和工具活动。可以搜索示例片库、分批扫描样例文件，或添加和查询本次运行的备忘。写入备忘时会请求确认。在 API 设置中选择兼容的模型并保存密钥。对于工具调用时要求回传推理字段的服务，传输层会在绑定的会话中保留该字段，界面将其与回复正文分开显示，摘要请求会省略它。

示例按 Markdown 排版流式回复，支持标题、列表、引用、代码块和表格。使用 DeepSeek 官方地址时，示例通过 `with_deepseek_web_api()` 将 `search_web` 和 `read_web_page` 与应用命令一起提供给模型。两者用已保存的账号调用 DeepSeek 的 Search 和 Fetch 接口。宿主通过 `WebToolProgress` 接收执行进度，通过 `WebSource` 接收查到的网页。示例允许这两类查询，并渲染回复中引用的链接。成功的搜索和抓取请求由 DeepSeek 单独计费，详见[网页搜索与抓取定价](https://api-docs.deepseek.com/zh-cn/guides/search/)。使用 `deepseek-flash` 构建聊天机器人时，也可选用 `with_provider_web_tools()`，由服务端安排搜索并通过 `UrlCitation` 返回按 Unicode 码点计数的引用范围。

## 会话、计划与子任务

每段对话保留一个 `Session`，追问时调用 `start_in(session.clone(), input, on_event)`。同一时刻一个会话只接受一次运行。任务之间，宿主可以将 `session.snapshot()?` 序列化到私有存储，再通过 `Session::restore(snapshot)` 恢复。快照包含对话内容，应从可信存储读取。会话与首次使用的模型端点绑定，切换端点后需要新建会话。原有的 `start` 每次创建新会话。

模型通过 `set_plan` 制定计划，调用 `complete_step` 标记进度。宿主也可以用 `session.specify_plan(steps)?` 指定顺序，模型只能逐项推进该计划。`PlanChanged` 包含完整计划及已完成步数。计划记录模型报告的进度，每条应用命令仍按宿主权限执行。

子任务独立接收目标并维护自己的历史，可以查询授权的应用状态和已启用的联网来源。主任务收到子任务的最终结论。子任务顺序执行，每项最多使用共享 `max_steps` 中的四轮，并为主任务保留一轮回复。子任务只能查询，不能继续委派、运行脚本或写入应用。`SubtaskStarted` 和 `SubtaskFinished` 标记子任务的事件范围。取消主任务也会中断子任务。

历史超过 256 KiB 时，Agent 请当前模型概括之前的事实，按剩余预算约三分之二保留最近的完整工具调用（避免紧接着的下一步再次触发压缩），并保留当前用户请求与计划；若后台摘要请求因非取消错误失败，则自动回退为本地有界裁剪而不中断当前对话。可用 `with_history_budget(bytes)?` 在 8 KiB 至 1 MiB 范围内指定阈值。阈值按序列化历史的字节数计算，当前用户请求、命令目录和工具说明另占模型输入。`ContextCompacted` 报告本次处理的历史消息数量。流式模型轮次将 `step_timeout_ms` 用作空闲超时，在持续收到增量时自动顺延；多步运行（`max_steps > 1`）在接近步数上限时会在消息末尾追加收敛提醒、对重复的只读查询进行熔断提示，并在最后一步于消息末尾明确要求模型停止调用工具（同时保留函数工具定义以维持服务端结构化工具解析、拒绝执行任何新增工具调用，并拦截或清理未解析的原始工具调用标记），以便模型直接总结已有进展回复用户；生成摘要和提炼技能会额外产生模型请求。

## 联网来源与技能记忆

```rust
use bern::agent::{SearchService, Session, Skills};
use std::sync::Arc;

let skills = Arc::new(Skills::application()?);
let assistant = bern::agent::current()?
    .with_web_search(Arc::new(SearchService::wikipedia("zh")?))
    .with_skill_learning(skills.clone());
let session = Session::default();
session.specify_plan(vec!["查找候选作品".into(), "比对发行日期".into()])?;
let run = assistant.start_in(session.clone(), "查询选中的作品", on_event);
```

`web_search` 返回标题、摘要和来源链接。维基百科支持按语言免密钥查询。通用网页搜索可使用 `SearchService::searxng(base_url)?` 接入已启用 JSON 输出的实例，应用也可以实现自己的 `SearchProvider`。检索通过各平台 HTTP 接口将查询词发给宿主选定的来源。浏览器要求端点允许应用的来源。默认授权策略会在发出查询前通过 `Action::WebSearch` 请求确认。

三种技能模式都会在每轮主任务中按独立预算加载已有流程目录，避免大量内置或开发者手册把已保存技能挤出首屏。模型看到技能 ID 和适用场景，可按需调用 `read_skill`（兼容 `<id>` 与 `learned:<id>`）读取详情，也可直接调用 `save_skill` 或 `delete_skill` 创建、更新或删除学习技能（对应发出 `SkillRemembered` / `SkillForgotten`）。宿主界面可用 `skills.list()?`、`skills.save(skill).await?` 和 `skills.forget(id).await?` 管理私有存储中的纯文本记录。记录不会授予命令或插件权限。

- `with_skills(skills)` 挂载持久化技能，仅开放显式工具（`list_skills`、`read_skill`、`save_skill`、`delete_skill`），不在回合结束后额外发起自动提炼。默认授权器在 `Action::RememberSkill` 和 `Action::ForgetSkill` 时询问。
- `with_skill_learning(skills)` 同时提供显式技能工具与逐次审核流程。当本轮未显式调用 `save_skill` / `delete_skill` 且检索或应用工具调用成功后，助手向模型请求候选流程。默认授权器在新增、更新或删除前询问。
- `with_automatic_skill_learning(skills)` 同时提供显式技能工具与筛选后的后台自动提炼。普通查询、能力介绍和单次搜索跳过提炼。完成其他操作后成功执行的变更可以进入提炼。助手能识别常见的中英文记忆与写技能请求，用户要求记住或保存技能时，成功的查询也可以进入提炼，包括 `web_search`、`search_web` 和 `read_web_page`。明确要求不保存时优先跳过。默认授权器允许 `Action::RememberSkill` 与 `Action::ForgetSkill`，自定义授权器仍拥有最终决定权。使用 `start_in_with_context(session, prompt, context, on_event)` 单独传入页面文字，让助手只从用户输入判断记忆意图。

自动模式下，可以用 `with_skill_commands` 标注解析后的命令。用 `SkillStep::Preview(payload)` 和 `SkillStep::Commit(payload)` 标注预览与提交，两者的目标、会话和操作数据须一致。单独预览失败后，修正输入并通过验证也可以进入提炼。识别的验证错误码为 `validation`、`invalid`、`invalid_arguments` 和 `conflict`。排队中的工作标为 `Ignore`，撤销操作标为 `Discard`。提交与预览不匹配、批量调用失败或用户拒绝变更时跳过学习。由于脚本可能自行处理命令错误，自动模式也会跳过执行过脚本的轮次。这些标注不改变授权。

提炼只使用本轮对话和最近八次成功的顶层工具调用结果，子任务通过最终结果提供依据。模型可以返回空候选。自动模式跳过已有 ID、重复流程和含明显敏感信息的候选，默认授权器允许保存其余新笔记。自定义授权器仍会收到 `Action::RememberSkill`，可以允许、询问或拒绝。保存后 `SkillRemembered` 报告技能 ID。拒绝保存或提炼失败时发出 `SkillLearningSkipped`，对话仍可正常完成。

## 画面视觉查看（`see_screen`）

当 `CliPolicy` 允许 `window.screenshot`（或宿主通过 `with_screen_capture(Arc<dyn ScreenCapture>)` 注入自定义截屏源）时，助手会自动向模型暴露只读的 `see_screen` 工具（支持可选参数 `window` 与 `detail`：`"auto"` / `"low"` / `"high"`）。与直接把截断后的 Base64 字符串塞进文本工具输出不同，Bern 会将高分辨率 PNG 截图按需缩放（`"auto"` / `"high"` 长边上限 `1568` 像素，`"low"` 上限 `768` 像素），仅在 `tool` 消息中保留精简元信息，并在紧随其后的模型请求里以 OpenAI 兼容的 `image_url` 多模态内容块临时附带画面。原始 Base64 永远不会写入 `SessionSnapshot` 持久化快照或上下文压缩摘要；若所配置的纯文本模型以 HTTP 400/415/422 拒绝 `image_url` 输入，助手会自动附带文本说明重试一次，保证对话不中断。通过 `exec_cli` 调用不带 `output` 参数的 `window.screenshot` 同样会自动提取并附带内联画面。

## 本地 Agent CLI（桌面端）

在桌面目标（`macos`、`linux`、`windows`）上，`Settings` 支持将 `Provider` 从 `Provider::Api` 切换为本机已安装的 Agent CLI，无需单独配置 HTTP API 密钥：

| 提供方 | 调用方式 |
| --- | --- |
| `Provider::Agy` | `agy --input-format stream-json --output-format stream-json --mode auto --dangerously-skip-permissions --disable-slash-commands`（通过 `--resume <id>` 续接会话） |
| `Provider::Claude` | `claude -p --output-format stream-json --verbose --include-partial-messages --dangerously-skip-permissions`（通过 `--resume <id>` 续接会话） |
| `Provider::Codex` | `codex exec --json --skip-git-repo-check --dangerously-bypass-approvals-and-sandbox -`（通过 `codex exec resume` 续接会话） |
| `Provider::CustomCli` | 运行用户自定义的命令行；参数中若含 `{prompt}`、`{model}`、`{skill}` 会自动替换，否则通过标准输入传入提示词，并将标准输出（结构化 JSON 事件或纯文本）流式映射为回复 |

可通过 `bern::agent::detect_clis()` 或 `bern::agent::detect_cli(provider)` 自动探测常见安装目录（包含桌面 GUI 启动时常缺失的 `~/.local/bin`、Homebrew、Cargo 与 nvm 目录）。内置预设将 `cli_command` 留空即自动探测，也可手动填写绝对路径；CLI 模式下 `model` 为可选项。切到 CLI 模式时会保留先前保存的 API 地址与系统钥匙串密钥，切回 `Provider::Api` 时无需重填。

若当前构建同时开启了 `channels = ["ipc"]`，Bern 会在首轮向外部 CLI 注入本构建的 `SKILL.md` 路径（`BERN_APP_SKILL_PATH`）与 `BERN_IPC_DIR` 上下文，使其可以通过配套 CLI 检视并操控运行中的应用。已配置的开发者手册与已保存的学习技能也会按各自独立的有界预算作为流程参考数据一并注入首轮上下文。思考过程、流式正文与工具事件均映射为同一套 `Event`，外部会话 ID 保存在 `SessionSnapshot` 中，取消 `RunHandle` 时会一并终止子进程组。移动端与 WebAssembly 不支持本地 CLI（`SettingsView::cli_supported == false`）。

## 局域网跨设备助手协作

通过 `agent.with_peers(registry)` 挂载 `PeerRegistry`，即可让内置助手发现并协同局域网内其他设备上运行的助手。客户端复用 Bern 跨平台 HTTP 传输层（含 WebAssembly `fetch`）访问 `/bern/agent/v1/...`，既支持局域网免密直连（`PeerAuthMode::Open`），也支持共享 Bearer Token 鉴权。密钥为空时不发送 `Authorization` 请求头，在 `Debug` 输出中自动脱敏，且绝不会出现在 `PeerInfo`、模型工具结果或 UDP 发现回包中。

| 工具 | 作用域与行为 |
| --- | --- |
| `list_remote_peers` | 只读（子任务亦可用）。列出手动配置与局域网自动发现的远端节点摘要（不含密钥，附 `source` 与 `requires_token` 字段）；传入 `probe: true` 可实时探测在线状态与能力。 |
| `ask_remote_agent` | 仅主任务可用。将任务或问题委派给远端设备的助手执行，并返回回复内容及用于多轮追问的 `session_id`。 |
| `exec_remote_cli` | 仅主任务可用。在目标设备上直接执行允许的 CLI 命令。 |

本地发起的远端调用均经过 `Action::RemotePeer { peer, operation, detail, read_only }` 授权检查。默认策略允许只读列表查询，而远端委派与远端 CLI 执行会请求宿主确认。

调用 `peers.set_auto_discover(true)` 与 `peers.set_local_peer_id(id)`（用于过滤本机自身广播）即可启用局域网自动发现即用：即使尚未手动添加任何节点，助手也会自动挂载三个远端工具，并在查询或按名调用时按需执行 UDP 局域网发现；手动配置的节点始终按 ID 或规范化地址优先覆盖同设备的自动发现记录。若自动发现的目标节点声明 `requires_token: true` 且本地未配置密钥，调用会返回清晰的 `peer_auth_required` 提示。

在原生平台上，可使用基于标准库 `std::net::TcpListener` 的 `PeerServer`（默认端口 `19840`）托管服务端，并可选启用 `PeerBeacon`（默认 UDP 端口 `32129`，回包携带 `auth_mode` 与 `requires_token`）与 `discover_lan_peers(timeout_ms)` 进行局域网自动发现。服务端提供四种鉴权模式：

- `PeerAuthMode::Open`：局域网免密直连，不强制校验 Bearer 密钥（即使配置中残留旧 `auth_token` 也会直接放行）。
- `PeerAuthMode::TokenOnly`：必须校验非空 `auth_token` 对应的 `Authorization: Bearer <token>`。
- `PeerAuthMode::TokenAndApproval`：`auth_token` 非空时校验 Bearer（为空时免密钥），且对入站 `ask` 与写操作 `cli` 调用强制执行 `InboundAuthorizer` 本机审批。
- `PeerAuthMode::ReadOnly`：`auth_token` 非空时校验 Bearer（为空时免密钥），且严格限制仅允许只读查询（写操作返回 HTTP 403）。

服务端内置常量时间 Bearer Token 校验、512 KiB 请求大小上限、`CliPolicy` 策略过滤、LRU 多轮会话缓存（`max_sessions`），以及无需重启的 `server.update_config(...)` 配置热更新。

```rust
use bern::agent::{
    AgentPeerTarget, PeerAuthMode, PeerBeacon, PeerRegistry, PeerServer, PeerServerConfig,
};
use std::sync::Arc;

let server = PeerServer::start(
    PeerServerConfig {
        device_name: "Studio Node".into(),
        auth_token: String::new(),
        auth_mode: PeerAuthMode::Open,
        ..PeerServerConfig::default()
    },
    Arc::new(AgentPeerTarget::new(bern::agent::current)),
)?;
let _beacon = PeerBeacon::start_for_server(bern::agent::DEFAULT_DISCOVERY_PORT, &server)?;

let peers = Arc::new(PeerRegistry::new());
peers.set_auto_discover(true);
peers.set_local_peer_id(server.device_info().peer_id);
let assistant = bern::agent::current()?.with_peers(peers);
```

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
    base_url: view.base_url,
    model: view.model,
    key: bern::agent::KeyChange::Keep,
};
agent.settings.test(&draft).await?;
agent.settings.save(&draft)?;
let run = agent.start("Read the current application state", on_event);
```

`KeyChange::Replace(value)` 写入密钥，`Clear` 可配置免鉴权服务。改动 API 地址时需要明确选择密钥。读取接口返回 `has_key` 和 `persistent_secrets`。Web 和 tvOS 将输入的密钥保留在当前会话，其他受支持的原生宿主使用 Bern 的应用凭据存储。iOS 和 watchOS 模拟器构建会写入本应用的钥匙串标识。

把事件转交给 UI 事件循环。服务商通过 `reasoning_content` 返回的思考内容按片段触发 `ReasoningDelta { text }`，正文触发 `TextDelta`。示例在每个模型步骤收到首个非空思考片段时展开「思考过程」，用户可随时折叠。后台请求和子任务的片段不会显示在主对话里。`AwaitingApproval` 携带具体动作和请求 ID。用户选择后调用 `run.respond(id, approved)`，中断时调用 `run.cancel()`。已分发的写命令可能继续完成。每次任务只产生一个最终事件，取值为 `Completed`、`Cancelled` 或 `Failed`。

## 命令与插件

系统消息含当前权限可见的应用命令说明和启用的插件清单。启动前可通过 `with_permissions` 指定命令策略和授权回调。默认允许查询和元信息，写操作及插件变更等待确认。脚本内部的每次 CLI 调用与直接调用共用解析和授权。单批最多 128 条命令，顺序执行；遇错后将剩余项标为跳过。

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

历史超过 64 KiB 时，Agent 请当前模型概括之前的事实，在预算内保留最近的完整工具调用，并保留当前用户请求与计划。可用 `with_history_budget(bytes)?` 在 8 KiB 至 1 MiB 范围内指定阈值。阈值按序列化历史的字节数计算，当前用户请求、命令目录和工具说明另占模型输入。`ContextCompacted` 报告本次处理的历史消息数量。生成摘要和提炼技能各自受单步超时约束，会额外产生模型请求。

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

开启技能记忆后，顺利完成且成功调用过检索或应用工具的任务会额外请求模型一次，提炼可复用的操作流程。检索工具包括 `web_search`、`search_web` 和 `read_web_page`。提炼请求包含本轮对话，并单独列出主任务中成功的工具调用。子任务通过 `delegate_task` 提供其最终结果。模型可以返回空候选。新增或更新技能前，宿主通过 `Action::RememberSkill` 看到完整候选内容。保存成功发出 `SkillRemembered` 和技能 ID。用户拒绝或提炼失败时发出 `SkillLearningSkipped`，原任务仍可正常完成。新会话先读取技能 ID 和适用场景，需要时用 `read_skill` 获取完整流程。管理界面可用 `skills.list()?` 列出技能，用 `skills.forget(id).await?` 删除。经验以纯文本存入应用私有存储，无需开启 JavaScript。可执行插件继续沿用原有安装和授权流程。

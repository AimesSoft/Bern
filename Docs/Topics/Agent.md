**English** · [简体中文](../zh-CN/Topics/Agent.md)

# Built-in assistant

Enable the assistant on each target that uses it. The generated engine selects the Cargo features. The settings table provides initial values. Credentials are supplied at runtime. Add the JavaScript switch to expose script and plugin tools.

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

The assistant sends chat completions to `{base_url}/chat/completions`. Choose a compatible model that supports function tools. The native transport uses URLSession on Apple platforms, the Windows HTTP client on Windows, libcurl on Linux, and HttpURLConnection on Android devices, watches and televisions. The browser uses streaming Fetch and needs an endpoint that permits its origin. In standalone WebUI mode the assistant belongs to the native engine host.

For shared engine code that supports both enabled and disabled targets, declare an optional `bern-agent = ["bern/agent"]` feature in the engine package. Bern enables it when generating that target. Gate the settings and chat integration with `#[cfg(feature = "bern-agent")]`.

Build hosts that use the Rust API can call `bern_compiler::config::load_build` and pass `settings.request(&context)` by reference to `generate_with`, `plan_with` and `eject_with`. The request selects the assistant settings for the named target. Existing `TargetConfig` and `BuildContext` literals and the plain generation methods continue to work for builds without an assistant.

## Host UI

Call `bern::agent::settings().load()?` during engine construction to populate the form. Once the host has started, `agent.settings` shares the same settings. Load the public values, let the user edit them, then test the draft or save it. A saved profile takes effect on the next run. A synchronous UI handler can use `settings.test_draft(draft, callback)` and cancel the request through the returned handle. The example includes a native secure text input and a connection test.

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

Populate editable form drafts (`provider`, `base_url`, `model`, `cli_command`) directly from the loaded `SettingsView` whenever the settings UI opens or saves, while keeping `api_key` write-only and showing a placeholder hint when `has_key` is true. Use `KeyChange::Replace(value)` to supply a key and `Clear` for a keyless endpoint. Changing the base URL requires an explicit key choice. The view reports `has_key`, `persistent_secrets`, and `cli_supported`. Web and tvOS retain entered credentials for the current session. Other supported native hosts use Bern's app-scoped credential store. iOS and watchOS simulator builds embed the app’s Keychain identifier.

Forward events to the UI event loop. `ReasoningDelta { text }` carries the provider’s displayable `reasoning_content` fragments, and `TextDelta` carries the answer. The example opens a collapsible thinking section when the first nonempty fragment arrives in each model step. Background requests and delegated tasks do not stream into these sections. `AwaitingApproval` includes the exact action and request ID. Call `run.respond(id, approved)` with the user's decision or `run.cancel()` to stop. Already dispatched mutations can finish. A run ends once with `Completed`, `Cancelled` or `Failed`.

## Finding commands and reading skills

With `agent = true` the built-in assistant uses the running engine’s typed command catalog. It shares the command, parameter, state and type renderers with the [external CLI skill](../Guides/App-CLI-and-Skills.md). The generated engine supplies window kinds, languages, player IDs and any project guides. This works without IPC, JavaScript, skill learning or runtime file access. The build embeds no second copy of the generated manual.

Each conversation receives a compact skill index and the available command IDs or namespaces. The model can request more detail.

| Tool | Input and result |
| --- | --- |
| `list_skills` | Browse IDs, sources and summaries. |
| `read_skill` | Pass an `id` such as `builtin:queries`, `developer:scan`, or a saved skill ID (with or without the `learned:` prefix) to read details. Built-in chapters and developer guides return Markdown; learned procedures return their saved fields. |
| `save_skill` | Available on main turns when `Skills` is attached. Create or update a learned skill (`id`, `when_to_use`, `procedure`) via `Action::RememberSkill` authorization. |
| `delete_skill` | Available on main turns when `Skills` is attached. Remove a learned skill by `id` via `Action::ForgetSkill` authorization. |
| `search_commands` | Filter by `query`, `namespace` or `category` to find command IDs and CLI paths. |
| `describe_command` | Pass a canonical `target`, CLI path, or unique command name to read parameters, results, errors, related types and a call template. |

When a response contains a non-null `next_cursor`, repeat the same request with that value as `cursor`. Keep the other arguments unchanged. For long learned procedures, concatenate each page’s `procedure` in order. Each page repeats `id` and `when_to_use`. These tools let the model browse catalogs larger than a single `help` or `catalog` result. Reading documentation alone does not trigger learning.

Place a UTF-8 guide at `skills/scan/SKILL.md` beside the project manifest. The folder name gives the ID suffix. A single-line front matter description or the first heading summarizes it. Only regular files in direct, non-symlink folders are embedded. Rebuild after editing. A guide can look like this.

```markdown
---
description: Scan a collection in batches
---
# Scan
Start a scan, then read pages from cursor zero until the result says done.
```

Built-in and developer skills are read-only. Their `builtin:` and `developer:` prefixes keep them separate from saved procedures. The provider can receive guide text, so keep private data and credentials out of it. A read-only child sees the query and allowed metadata sections. It cannot read developer guides, learned procedures or the parent's raw `help` and `catalog` results.

Static `CliPolicy` rules select visible commands and state fields. Omitting `help` from an allowlist still permits discovery of allowed entries. Explicitly denying `help`, rejecting its dynamic filter check or declining the host’s read-only manual authorization hides the application manual. Execution always checks the real arguments separately. Custom `CommandDispatcher` implementations may supply `catalog()`. Without one, authorized help remains available under `builtin:application`.

## Commands and plugins

The system message includes the enabled plugin catalog. Pass a CLI policy and an authorizer to `with_permissions` before starting a run. Queries and metadata are allowed by default. Mutations and plugin changes wait for approval. Script calls go through the same resolver and authorization as direct calls. A CLI batch has at most 128 commands, runs in order, and marks the remaining items skipped after an error.

`exec_js` takes an async function body. Return a JSON value and await `bern.cli` for application access. To install a reusable module, supply `install_js_plugin` with a manifest containing `id`, `name`, `description` and an object parameter schema, plus source exporting `run(args)`. Supported schema keywords are `type`, `properties`, `items`, `required`, `additionalProperties`, `enum` and `description`.

```js
export async function run(args) {
  return {label: args.label, snapshot: await bern.cli("state")};
}
```

Validation loads the candidate in an isolated QuickJS-NG context with command access disabled. After confirmation a successful store commit publishes the revision and emits `PluginsChanged`. The next model turn can use `run_js_plugin`; an app can read manifests, versions and enabled flags via `agent.list_plugins()?` and invoke `agent.run_plugin(id, args, on_event)`. List, disable, enable, replace or remove plugins at runtime. A new run restores enabled modules from private storage. Browser automation uses QuickJS-NG compiled to WebAssembly inside a disposable Worker. The guest has no browser networking, filesystem or system shell. Browser writes use the app storage namespace and Web Locks on a secure origin. tvOS can reclaim its cache-backed data directory.

Run the [example](../../examples/agent/Bern.toml) with `bern run --manifest examples/agent/Bern.toml --target macos` or choose `web_app`. The console renders streamed replies as Markdown, including headings, lists, block quotes, code and tables. It also displays tool activity from a small sample catalog. The example uses `with_deepseek_web_api()` to expose `search_web` and `read_web_page` alongside app commands on the official DeepSeek endpoint. Both call the provider’s Search and Fetch APIs using the saved account. The host receives `WebToolProgress` and `WebSource` events. These sources are lookup results. The example authorizes those lookups and renders the links the model cites in its answer. DeepSeek bills successful Search and Fetch requests separately under its [Search and Fetch pricing](https://api-docs.deepseek.com/guides/search/). For provider-managed chatbot search on `deepseek-flash`, use `with_provider_web_tools()` instead. This mode also reports `UrlCitation` with Unicode code-point ranges. Try searching for titles, starting a paginated filename scan, or adding and listing session notes. Writing a note requests confirmation. Use API settings to choose a compatible model and save its key. For providers that require reasoning metadata when replaying tool calls, the transport preserves that field in the bound session and keeps it separate from the answer and omits it from summary requests.

## Sessions, plans and delegated research

Keep a `Session` per conversation and call `start_in(session.clone(), input, on_event)` for each follow-up. Only one run can own a session at a time. Between runs the host can serialize `session.snapshot()?` to private storage and reopen it with `Session::restore(snapshot)`. Snapshots include conversation content and should be restored only from trusted storage. A session is bound to its first model endpoint. Start a new session after switching endpoints. The existing `start` entry point creates a fresh session.

The model can call `set_plan` and `complete_step`. A host can supply its own sequence using `session.specify_plan(steps)?`. The model can advance that sequence one step at a time. `PlanChanged` carries the full plan and its completed count. The plan records progress reported by the model. Application confirmations still govern individual commands.

A delegated task starts with its own prompt and history. It can read authorized application state and search an enabled online source. The parent receives its final findings. Tasks run sequentially. Each child uses up to four of the shared `max_steps` turns and reserves one for the parent's response. Children cannot delegate, run scripts or write to the application. `SubtaskStarted` and `SubtaskFinished` bracket the child's events. Cancelling the main handle stops the child as well.

When conversation history exceeds 256 KiB, the agent asks the configured model for a factual summary, keeps recent complete tool exchanges within roughly two-thirds of the remaining budget to avoid back-to-back compactions, and preserves the current user request and plan. If background summarization fails with a non-cancellation error, the agent falls back to local bounded trimming so the active turn can continue. Use `with_history_budget(bytes)?` to choose 8 KiB–1 MiB. The threshold counts serialized history bytes. The current user request, command catalog and tool schemas are additional model input. A `ContextCompacted` event reports how many earlier messages were processed. Streaming model turns use `step_timeout_ms` as an idle deadline that extends while deltas arrive; on multi-step runs (`max_steps > 1`), the agent appends a trailing notice as the step budget runs low, breaks repeated identical read-only lookup loops, and instructs the model on the final step to stop calling tools (keeping tool schemas attached so providers keep structured tool-call parsing active, rejecting any extra tool calls, and retrying or scrubbing unparsed raw tool-call markup) so it can synthesize its progress into a reply instead of aborting. Summary and skill-extraction requests are additional to the reasoning turn budget.

## Online sources and learned skills

```rust
use bern::agent::{SearchService, Session, Skills};
use std::sync::Arc;

let skills = Arc::new(Skills::application()?);
let assistant = bern::agent::current()?
    .with_web_search(Arc::new(SearchService::wikipedia("en")?))
    .with_skill_learning(skills.clone());
let session = Session::default();
session.specify_plan(vec!["Find candidate titles".into(), "Compare release dates".into()])?;
let run = assistant.start_in(session.clone(), "Look up the selected title", on_event);
```

`web_search` returns titles, snippets and source URLs. Use a Wikipedia language edition for keyless lookup or `SearchService::searxng(base_url)?` for general web search through an instance with JSON output enabled. Applications can also implement `SearchProvider`. A search sends the query to the host-selected endpoint, using the platform HTTP transport. Browser endpoints must allow the app origin. The default authorizer asks with `Action::WebSearch` before sending the query.

All skill modes load the saved procedure catalog on every main turn on a dedicated budget separate from built-in and developer guides, so large manuals cannot crowd out saved skills. The model sees IDs and triggers, can call `read_skill` (accepting either `<id>` or `learned:<id>`) for details, and can call `save_skill` or `delete_skill` directly to create, update, or remove learned procedures (emitting `SkillRemembered` / `SkillForgotten`). Use `skills.list()?`, `skills.save(skill).await?`, and `skills.forget(id).await?` to manage these plain-text, application-scoped records from host UI. They grant no command or plugin permissions.

- `with_skills(skills)` attaches persistent skills for explicit `list_skills`, `read_skill`, `save_skill`, and `delete_skill` tool calls without background end-of-turn extraction. The default authorizer asks on `Action::RememberSkill` and `Action::ForgetSkill`.
- `with_skill_learning(skills)` keeps explicit skill tools and the end-of-turn review flow. After a successful research or application tool call (when the turn did not already call `save_skill` / `delete_skill`) it requests a candidate from the model. The default authorizer asks before adding, updating, or deleting a procedure.
- `with_automatic_skill_learning(skills)` keeps explicit skill tools and filters background extraction before making an extra request. Ordinary lookups, capability questions and standalone searches skip extraction. A successful change following another operation can qualify. Common English and Chinese requests to remember or save a skill can qualify a successful lookup, including `web_search`, `search_web` and `read_web_page`. A recognized request to skip saving takes priority. The default authorizer permits `Action::RememberSkill` and `Action::ForgetSkill`; a custom authorizer still has the final say. Pass page text separately through `start_in_with_context(session, prompt, context, on_event)` so only the user prompt is checked for intent.

In automatic mode, use `with_skill_commands` to describe resolved commands. Mark a validation and its matching change with `SkillStep::Preview(payload)` and `SkillStep::Commit(payload)`. They must share the same target, session and payload. A corrected input that passes a previously failed standalone validation can also qualify. Recognized validation errors are `validation`, `invalid`, `invalid_arguments` and `conflict`. Mark queued work as `Ignore` and undo operations as `Discard`. A mismatched commit, a failed batch or a denied change suppresses learning. Automatic mode skips turns that execute scripts because they can handle command errors internally. These hints do not change authorization.

Extraction uses the current turn and up to eight successful top-level tool results. A delegated task contributes its final result. The model can return no candidate. Automatic mode skips existing IDs, duplicate procedures and obvious sensitive strings, and the default authorizer permits eligible new notes. A custom authorizer still receives `Action::RememberSkill` and can allow, ask or deny. `SkillRemembered` reports the committed ID. A declined or failed extraction emits `SkillLearningSkipped` without failing the conversation.

## Visual inspection (`see_screen`)

When `window.screenshot` is permitted by `CliPolicy` (or the host registers a custom capture provider with `with_screen_capture(Arc<dyn ScreenCapture>)`), the assistant exposes a read-only `see_screen` tool (`window` and `detail`: `"auto"` | `"low"` | `"high"`). Instead of passing truncated base64 strings through text tool output, Bern decodes and downscales large PNG captures (up to `1568` px on the long edge for `"auto"` / `"high"`, `768` px for `"low"`), records only compact metadata in the `tool` message, and attaches the image ephemerally as an OpenAI-compatible `image_url` content part in the immediately following model request. Images are never stored as raw base64 in `SessionSnapshot` or sent to compaction summaries, and if a text-only model endpoint rejects `image_url` with HTTP 400/415/422, the assistant automatically retries once with a text notice so the conversation continues. Calling `window.screenshot` via `exec_cli` without `output` also extracts and attaches the inline image automatically.

## Local agent CLIs (desktop)

On desktop targets (`macos`, `linux`, `windows`), `Settings` can switch `Provider` from `Provider::Api` to a locally installed agent CLI without configuring an HTTP API key:

| Provider | Invocation |
| --- | --- |
| `Provider::Agy` | `agy --input-format stream-json --output-format stream-json --mode auto --dangerously-skip-permissions --disable-slash-commands` (resumes via `--resume <id>`) |
| `Provider::Claude` | `claude -p --output-format stream-json --verbose --include-partial-messages --dangerously-skip-permissions` (resumes via `--resume <id>`) |
| `Provider::Codex` | `codex exec --json --skip-git-repo-check --dangerously-bypass-approvals-and-sandbox -` (resumes via `codex exec resume`) |
| `Provider::CustomCli` | Runs a user-supplied command line; replaces `{prompt}`, `{model}`, and `{skill}` if present, or pipes the prompt over stdin and streams stdout lines (structured JSON events or plain text) |

Use `bern::agent::detect_clis()` or `bern::agent::detect_cli(provider)` to probe standard installation directories (including locations omitted from GUI app `PATH` such as `~/.local/bin`, Homebrew, Cargo, and nvm). Leave `cli_command` empty on built-in presets to auto-detect, or set an explicit binary path. `model` is optional for CLI providers. Switching to a CLI provider preserves any previously saved API URL and Keychain secret so switching back to `Provider::Api` requires no re-entry.

When the target also enables `channels = ["ipc"]`, Bern injects the running build's `SKILL.md` path (`BERN_APP_SKILL_PATH`) and `BERN_IPC_DIR` context on the first turn so the external CLI can inspect and control the live application through its companion CLI. Configured developer guides and saved learned skills are also attached to the first-turn context on separate bounded budgets as procedural reference data. Streaming reasoning, text, and tool events map onto the same `Event` stream, provider session IDs persist inside `SessionSnapshot`, and cancelling a `RunHandle` terminates the child process group. Local CLI providers are disabled on mobile and WebAssembly (`SettingsView::cli_supported == false`).

## LAN peer assistants

Attach a `PeerRegistry` via `agent.with_peers(registry)` to let an assistant discover and collaborate with assistants running on other devices on the local network. Client requests reuse Bern's cross-platform HTTP transport (including WebAssembly `fetch`) against `/bern/agent/v1/...`, supporting both direct token-free LAN connections (`PeerAuthMode::Open`) and shared Bearer token authentication. Tokens are omitted from request headers when blank, redacted in `Debug` output, and never exposed in `PeerInfo`, model tool outputs, or UDP discovery replies.

| Tool | Scope and behavior |
| --- | --- |
| `list_remote_peers` | Read-only (also available to subtasks). Lists manually configured and auto-discovered peers without tokens (tagged with `source` and `requires_token`); set `probe: true` to check live online status and capabilities. |
| `ask_remote_agent` | Parent only. Delegates a prompt to a remote peer assistant and returns its reply and `session_id` for multi-turn follow-ups. |
| `exec_remote_cli` | Parent only. Runs one permitted CLI command directly on the target peer device. |

Local calls pass through `Action::RemotePeer { peer, operation, detail, read_only }`. Under the default policy, read-only listing is allowed while remote delegation and remote CLI calls ask for host confirmation.

Enable zero-configuration LAN discovery on the registry with `peers.set_auto_discover(true)` and `peers.set_local_peer_id(id)` (to filter out self-announcements). When auto-discovery is enabled, the assistant automatically mounts all remote peer tools even before any manual peer is added, refreshes LAN discovery on demand via UDP, and always lets manually configured peers override discovered entries sharing the same ID or normalized URL. If an auto-discovered peer advertises `requires_token: true` and no local token is configured, delegation and remote CLI calls return a `peer_auth_required` error guiding the user to configure the token.

On native targets, host an endpoint with `PeerServer` (pure `std::net::TcpListener`, default port `19840`) and optional UDP discovery via `PeerBeacon` (default port `32129`, advertising `auth_mode` and `requires_token`) and `discover_lan_peers(timeout_ms)`. Choose one of four authentication modes:

- `PeerAuthMode::Open`: Direct LAN access without requiring a Bearer token (even if a stale `auth_token` string remains in config).
- `PeerAuthMode::TokenOnly`: Requires a non-empty `auth_token` matching `Authorization: Bearer <token>`.
- `PeerAuthMode::TokenAndApproval`: Enforces Bearer authentication when `auth_token` is non-empty (or skips token check when blank) and requires host `InboundAuthorizer` approval for inbound `ask` and mutating `cli` calls.
- `PeerAuthMode::ReadOnly`: Enforces Bearer authentication when `auth_token` is non-empty (or skips token check when blank) and strictly limits callers to read-only queries (rejecting write commands with HTTP 403).

The server enforces constant-time Bearer token checks, a 512 KiB request cap, target `CliPolicy`, bounded LRU remote sessions (`max_sessions`), and live hot-reloading via `server.update_config(...)`.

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

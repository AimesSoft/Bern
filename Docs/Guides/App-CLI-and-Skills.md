**English** · [简体中文](../zh-CN/Guides/App-CLI-and-Skills.md)

# App CLI & AI Skills (`SKILL.md`)

Because every UI action and business operation in Bern goes through a single typed command catalog, enabling the control channel gives you both a companion **app CLI** and a generated **`SKILL.md`** for AI agents and automated testing.

## 1. Enabling the control channel

Add `channels = ["ipc"]` to any target in `Bern.toml`:

```toml
[targets.macos]
platform = "macos"
channels = ["ipc"]
```

When built (`bern build` / `bern run` / `bern package`), Bern outputs:

- **App CLI**: `target/bern/<target>/bin/<app>` (and inside the shipped bundle on desktop, such as `Contents/Helpers/<app>` on macOS).
- **Agent skill**: `target/bern/<target>/skills/<app>/SKILL.md` documenting every built-in UI/window/media command and every business command/query from your protocol.

For the [built-in assistant](../Topics/Agent.md), enable `agent = true`. It reads the same protocol metadata in process and generates authorized documentation on demand, even when the target has no control channel.

## 2. Inspecting and driving mounted controls

Always use the CLI from the same build as the running app. Agents and scripts inspect mounted controls by semantic target name rather than brittle screen coordinates:

```sh
# List every currently mounted control, its role, label, value, and enabled state
my_app ui inspect

# Operate controls through the exact same code path as a user click or input
my_app ui activate --target tasks_view.add
my_app ui set-bool --target tasks_view.only_open --value true
my_app ui edit --target tasks_view.new_task --value "Ship v1.0"
my_app ui submit --target tasks_view.new_task
my_app ui select --target main_window.pages --option Settings
my_app ui set-language --language en
```

If a control is disabled, covered by a modal dialog, or not currently mounted, the CLI returns a structured error code (`target_unavailable`, `blocked_by_modal`, `target_ambiguous`, etc.) instead of silently failing.

## 3. Window management and screenshots

Built-in window commands query actual OS window state, test close confirmation flows, and capture window screenshots directly without full-screen recording:

```sh
my_app window list
my_app window open --kind settings
my_app window screenshot --output shot.png

# Trigger and respond to close confirmation protocols
my_app window close --window settings#1
my_app window confirm-close --window settings#1 --confirmation settings#1:c1 --decision Save
```

## 4. Calling engine commands, queries, and state directly

Every `#[commands]` and `#[queries]` method declared in your protocol becomes a typed subcommand under your protocol namespace:

```sh
my_app catalog                              # Print the full command & query catalog
my_app state                                # Read the live engine state snapshot
my_app state tasks                          # Filter state by module prefix, field, or dotted path
my_app state --fields tasks.items,route     # Select multiple state paths in one call
my_app tasks add --title "Review PR"        # Execute a protocol command
my_app tasks search --text "Review"         # Run a protocol query
```

## 5. Multi-engine targeting, mobile & SSH

- **Multiple running instances**: if the same bundle id is running on macOS and in the iOS simulator simultaneously, pass `--engine ios` or `--engine macos` (or `--engine watchos` / `--engine tvos` / `--engine wearos`).
- **Custom IPC directory**: set `BERN_IPC_DIR=/path/to/dir` on both the app and the CLI to isolate test runs. On Apple simulators, `bern run` forwards this automatically via `SIMCTL_CHILD_BERN_IPC_DIR`.
- **Android / Wear OS**: run the CLI on your development machine (never on the phone/watch); `bern run` automatically sets up `adb forward`.
- **Web (`web_app` / `web_ui`)**: for `web_app` with `channels = ["ipc"]`, `bern run` starts a local bridge to the open browser tab; static production web archives exclude the local CLI and `SKILL.md`.
- **Remote control over SSH**: run the CLI on the remote host under the account owning the IPC socket — no extra network port is needed:

```sh
ssh HOST /path/to/my_app state
```

## 6. In-process scripting (`bern.cli`)

If you want user scripts or plugins inside the application process to call the same command catalog with host-enforced allowlists and denylists, see [JavaScript & `bern.cli`](../Topics/JavaScript.md).

## 7. Handing off to an external AI (`bern::external_ai`)

When a desktop or local `web_ui` build enables `channels = ["ipc"]`, application code can expose a one-click copy action (for example in an About dialog or settings page) so users can hand control of the running app to any external AI assistant:

```rust
if bern::external_ai::available() {
    // Returns a localized prompt pointing the assistant to this build's absolute SKILL.md path.
    if let Some(prompt) = bern::external_ai::prompt() {
        bern::platform::copy_text(&prompt)?;
    }
    // Or copy directly in one call:
    bern::external_ai::copy_prompt()?;
}
```

- `bern::external_ai::available()` returns `true` only when this build enabled `channels = ["ipc"]` and the generated `SKILL.md` exists beside the running application (returns `false` on mobile sandboxes, static web bundles, and builds without IPC).
- `bern::external_ai::skill_path()` resolves the absolute on-disk path of the running build's `SKILL.md`.
- `bern::external_ai::prompt()` and `bern::external_ai::prompt_for(language)` generate a localized prompt following `bern::platform::ui_language()` (falling back to the app's default language and then English) with the localized application name and absolute `SKILL.md` path. In `web_ui` mode where the engine runs in a separate host process, `prompt()` uses the app's default language unless you call `prompt_for(language)`.
- `bern::external_ai::copy_prompt()` and `bern::external_ai::copy_prompt_for(language)` copy the prompt to the system clipboard and return `skill_unavailable` when no local `SKILL.md` is present.

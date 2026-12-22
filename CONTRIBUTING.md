**English** · [简体中文](CONTRIBUTING.zh-CN.md)

# Contributing

## Checks before submitting

CI ([`.github/workflows/ci.yml`](.github/workflows/ci.yml)) runs the following checks on every pull request; run them locally before submitting:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo test -p bern-agent --features javascript,bern-script/quickjs
node --test crates/bern-script/tests/*.test.mjs crates/bern-backend-web/tests/*.test.mjs
node --test scripts/bern-watchdog.test.mjs
node scripts/bern-watchdog.mjs audit
```

For assistant learning changes, use a scripted model and in-memory storage. Check the number of model requests as well as approvals and saved procedures. For discovery changes, exercise the in-process CLI with a large catalog, a restricted policy, a read-only child and no IPC. Check that all seven generators (including `bern-backend-qt`) embed each developer guide once per enabled engine and omit generated CLI Markdown.

The GTK runtime `crates/bern-gtk` is not a workspace member and is checked separately. It needs the development packages for GTK 4.14, libadwaita 1.5, libsoup 3 and WebKitGTK 6 (on Debian and Ubuntu, `libgtk-4-dev libadwaita-1-dev libsoup-3.0-dev libwebkitgtk-6.0-dev`):

```sh
cd crates/bern-gtk
cargo fmt --check
cargo clippy --all-features --all-targets -- -D warnings
cargo test --all-features
```

With GTK 4 and libadwaita installed, the `bern-backend-gtk` tests also type-check the generated Linux app.

The GPUI runtime `crates/bern-gpui` is also outside the root workspace and is checked separately (replace `macos` with `linux` or `windows` on your host OS; add `,md3e` to verify the Material 3 Expressive `ui = "gpui-md3e"` feature, and `,test-support` to compile and run the headless `#[gpui::test]` suites):

```sh
cd crates/bern-gpui
cargo fmt --check
cargo clippy --features macos,test-support --all-targets -- -D warnings
cargo test --features macos,test-support
cargo clippy --features macos,md3e,test-support --all-targets -- -D warnings
cargo test --features macos,md3e,test-support
```

## Regression watchdog

`scripts/bern-watchdog.mjs` scans diffs for high-risk framework regressions—such as unisolated changes to shared backdrop or presenter defaults, overlay header margins, window/fullscreen/title-bar drag regions, focus and scroll dispatch, native control boundaries, and accidental leaks of application names or local paths. Run it against working-tree changes or a commit range before submitting:

```sh
node scripts/bern-watchdog.mjs audit
node scripts/bern-watchdog.mjs audit --range origin/master...HEAD
```

AI coding agents and automated contributors must also follow [`AGENTS.md`](AGENTS.md) and complete the 6-dimension blind audit SOP in [`.agents/skills/bern-regression-guard/SKILL.md`](.agents/skills/bern-regression-guard/SKILL.md) before finishing, committing, or opening a pull request.

## Tests

The Compose picture retry and scroll tests share a JVM test project configuration. On GitHub Actions, Gradle checks the Google-hosted Maven Central mirror before the primary endpoint for plugins and dependencies. Generated Android projects keep their own repository settings.

- Tests must give the same result on any computer. Parts that need Xcode, the Android SDK or the Windows SDK check only what they can when the toolchain is missing, and must not fail because of it. Where only tool paths are needed, give the test an empty set of tool directories, as `crates/bern-cli/tests/svg_targets.rs` does.
- For generator changes, prefer tests that check the generated code; for targets whose generated output can be compiled on the local machine, the tests compile it as well.
- For changes to generated Windows sources, verify that both parallel and single-job builds compile and link every selected front end exactly once.
- For Qt Quick window changes, check both the first quit request and a repeated request with a pending confirmation. Use the activation API that `QQuickWindow` inherits from `QWindow`.
- When changing Windows startup, check first display, reopening, keyboard focus, window icons, nested split views, early window commands and gesture teardown in both frontends with and without `BERN_WINDOWS_STARTUP`.

## Runtime strings

Text that a runtime displays on its own is declared only once, in `FRAMEWORK_TEXTS` in [`crates/bern-target-api/src/texts.rs`](crates/bern-target-api/src/texts.rs), and must cover every framework language. Tests check that every language has a translation, and that every `bern.*` key used by the runtimes and generators is declared.

## Commit messages

Follow the style already used in the repository:

```text
<type>(<scope>): <one-sentence summary in lowercase English>

<body: why the change was made, what behavior changed, and, where needed, what did not change>
```

- `type` is `feat`, `fix`, `refactor`, `test`, `docs`, `ci` or `style`; `scope` is the part the change is in, for example `swiftui`, `gtk`, `qt`, `compiler`, `targets`, and may be omitted when the change spans a lot.
- The summary says what the commit does, so that a reader understands it without opening the diff. Messages like `1` or `macos适配` say nothing about what changed.
- One commit does one thing; formatting, refactoring and behavior changes go in separate commits.

## Documentation

When components, properties or platform capabilities change, update the reference documents and acceptance records according to [the update rules in Docs/README.md](Docs/README.md#update-rules).

The documentation is in English and Simplified Chinese; a change to one page changes both languages in the same commit, and `cargo test -p bern --test docs` checks that they correspond.

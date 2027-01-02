//! Generate the showcase for `winui3 + windows` and, on Windows with the
//! Visual Studio C++ tools installed, compile the generated sources for both
//! front ends, so generator mistakes fail here rather than in `bern build`.

use bern_backend_winui3::{WinUi3Windows, product_name};
use bern_ir::Application;
use bern_target_api::{BuildContext, BuildStep, Framework, Registry, Target, TargetConfig};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    // Without the verbatim prefix Windows gives canonical paths.
    match root.to_string_lossy().strip_prefix(r"\\?\") {
        Some(plain) => PathBuf::from(plain),
        None => root,
    }
}

fn showcase() -> (bern_compiler::Config, bern_compiler::Compiled) {
    let root = workspace();
    let config = bern_compiler::config::load(&root.join("examples/showcase/Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    (config, compiled)
}

fn windows_target(config: &bern_compiler::Config) -> TargetConfig {
    config
        .targets
        .iter()
        .find(|target| target.platform == "windows")
        .expect("the showcase declares a Windows target")
        .clone()
}

#[test]
fn windows_resolves_to_winui3_by_default() {
    let mut registry = Registry::new();
    registry.register(Box::new(WinUi3Windows));
    let config = TargetConfig {
        name: "windows".into(),
        platform: "windows".into(),
        ..TargetConfig::default()
    };
    assert_eq!(
        registry.resolve(&config).unwrap().descriptor().id,
        "winui3-windows"
    );
}

#[test]
fn languages_without_runtime_texts_are_rejected() {
    let (config, compiled) = showcase();
    let mut app: Application = compiled.app;
    // Use a reserved private-use language so adding translations cannot
    // turn this unsupported-language case into a supported one.
    app.languages.supported.push("qaa".into());
    let problems = WinUi3Windows.check(&app, &windows_target(&config));
    assert!(
        problems
            .iter()
            .any(|problem| problem.message.contains("no `qaa` translation")),
        "{problems:?}"
    );
}

#[test]
fn showcase_generates_a_winui3_application() {
    let root = workspace();
    let (config, compiled) = showcase();
    let target_config = windows_target(&config);
    let problems = WinUi3Windows.check(&compiled.app, &target_config);
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(product_name(&compiled.app), "Showcase");
    let output = root.join("target/bern-test/winui3");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: target_config,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }

    // The engine library learns the declared resource names and the
    // channel, and exports the start function.
    let lib = std::fs::read_to_string(output.join("glue/src/lib.rs")).unwrap();
    assert!(
        lib.contains(
            r#"resources: vec!["images/bern.png".into(), "images/hdr-gainmap.jpg".into(), "images/hdr-pq.png".into(), "images/landscape.jpg".into(), "media/aurora.mp4".into(), "media/broken.mp4".into(), "media/tides.mp4".into()]"#
        ),
        "{lib}"
    );
    assert!(lib.contains("ipc: true"), "{lib}");
    assert!(
        lib.contains("pub unsafe extern \"C\" fn bern_app_start("),
        "{lib}"
    );
    let cargo = std::fs::read_to_string(output.join("glue/Cargo.toml")).unwrap();
    assert!(cargo.contains(r#"crate-type = ["staticlib"]"#), "{cargo}");
    assert!(!cargo.contains("bern-adapter-cli"), "{cargo}");
    let cargo_config = std::fs::read_to_string(output.join("glue/.cargo/config.toml")).unwrap();
    assert!(!cargo_config.contains("+crt-static"), "{cargo_config}");
    let tools_cargo = std::fs::read_to_string(output.join("tools/Cargo.toml")).unwrap();
    assert!(tools_cargo.contains("bern-adapter-cli"), "{tools_cargo}");
    assert!(tools_cargo.contains("embed-resource"), "{tools_cargo}");
    assert!(tools_cargo.contains("strip = \"none\""), "{tools_cargo}");
    assert!(tools_cargo.contains("opt-level = 3"), "{tools_cargo}");
    let tools_config = std::fs::read_to_string(output.join("tools/.cargo/config.toml")).unwrap();
    assert!(!tools_config.contains("+crt-static"), "{tools_config}");
    let tools_rc = std::fs::read_to_string(output.join("tools/cli.rc")).unwrap();
    assert!(tools_rc.contains(r#"VALUE "CompanyName""#), "{tools_rc}");
    assert!(
        tools_rc.contains(r#"VALUE "OriginalFilename""#),
        "{tools_rc}"
    );
    let tools_manifest = std::fs::read_to_string(output.join("tools/cli.manifest")).unwrap();
    assert!(
        tools_manifest.contains(r#"level="asInvoker""#),
        "{tools_manifest}"
    );
    assert!(
        !cargo.contains(r"\\?\") && !cargo.contains("//?/"),
        "{cargo}"
    );
    let manifest = std::fs::read_to_string(output.join("build.json")).unwrap();
    for expected in [
        r#""ui": "winui3""#,
        r#""backend": "windows-mediaengine""#,
        r#""media/tides.mp4""#,
    ] {
        assert!(manifest.contains(expected), "{manifest}");
    }
    for expected in [r#""ui_bridge": "cpp""#, r#""xaml-islands""#] {
        assert!(manifest.contains(expected), "{manifest}");
    }
    let script = std::fs::read_to_string(output.join("app/build.bat")).unwrap();
    for expected in [
        "vcvarsall.bat",
        "cppwinrt.exe",
        "microsoft.windowsappsdk.winui 2.3.9",
        "Microsoft.WindowsAppRuntime.Bootstrap.dll",
        "set \"EXE=showcase\"",
        "bern_app.lib",
        // The precompiled header is made once per profile and reused.
        "set \"OBJ=%APP%\\obj\\debug\"",
        "/Yc\"bern_pch.h\"",
        "/Yu\"bern_pch.h\"",
        "pch.key",
    ] {
        assert!(script.contains(expected), "missing `{expected}`");
    }
    assert!(
        script.contains("\r\n") && !script.contains("\r\r"),
        "CRLF lines"
    );
    // Without `[app].icon` the executable carries the Bern logo.
    let ico = std::fs::read(output.join("app/app.ico")).unwrap();
    assert_eq!(&ico[..4], &[0, 0, 1, 0]);
    let resource = std::fs::read_to_string(output.join("app/app.rc")).unwrap();
    assert!(resource.contains("1 ICON \"app.ico\""), "{resource}");
    assert!(
        resource.contains("VALUE \"ProductName\", \"Bern 控件展示\""),
        "{resource}"
    );
    let identity = std::fs::read_to_string(output.join("app/app_id.h")).unwrap();
    assert!(
        identity.contains("#define BERN_BUNDLE_ID \"dev.bern.showcase\""),
        "{identity}"
    );
    let manifest = std::fs::read_to_string(output.join("app/app.manifest")).unwrap();
    // Windows 10 cannot start XAML Islands with a newer version here.
    assert!(
        manifest.contains(&format!(
            r#"maxversiontested Id="{}""#,
            bern_backend_winui3::MINIMUM_WINDOWS
        )),
        "{manifest}"
    );
    for runtime in [
        "runtime/bern_base.h",
        "runtime/bern_main.cpp",
        "runtime/bern_pch.h",
        "runtime/bern_winui.cpp",
        "runtime/bern_islands.cpp",
        "runtime/bern_ui_windows.inl",
    ] {
        assert!(output.join("app").join(runtime).is_file(), "{runtime}");
    }

    // Every component is realized; without style overrides, colors come
    // from the system theme.
    let ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    assert!(!ui.contains("unsupported"), "{ui}");
    // The tool strip: in the flow, a spacer takes the rest of its line and
    // the chips are items (the runtime adds them to the flow's parent).
    let strip = &ui[ui.find("B::Flow(p, c, {.gap = B::Len(10.0)}").unwrap()..];
    let spacer = strip.find("B::Spacer(p);").unwrap();
    let chips = strip.find("{.id = \"strip_filter\"").unwrap();
    assert!(spacer < chips, "{strip}");
    assert!(
        strip[chips..].contains(".style = \"chips\", .labelHidden = true"),
        "{strip}"
    );
    for forbidden in ["ColorHelper", "Colors::", "SolidColorBrush"] {
        assert!(
            !ui.contains(forbidden),
            "generated code without style overrides uses `{forbidden}`"
        );
    }
    for expected in [
        "B::SplitView(p, c, {.id = \"pages\", .selection = Field{0, 0}",
        "B::Navigation(p, c, \"library\"",
        "B::Query(p, c, {.id = \"library_results\"",
        "B::SkeletonHost(p, c,",
        "B::Skeleton(p, c, {",
        "B::Adaptive(p, c, \"clip_choice\",",
        "B::Tabs(p, c, {.id = \"tabs\"",
        "B::Video(p, c, {.id = \"preview\", .player = \"preview\"",
        "static CloseCheck close_settings(Ctx const& c) {",
        "static std::vector<WindowDef> Windows() {",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`");
    }
    let catalog = std::fs::read_to_string(output.join("app/app_catalog.cpp")).unwrap();
    for expected in [
        "Catalog BernCatalog() {",
        "c.bundleId = \"dev.bern.showcase\";",
        "L\"Bern 控件展示\"",
    ] {
        assert!(catalog.contains(expected), "missing `{expected}`");
    }

    // The plan builds the engine library and standalone CLI, then the application,
    // ships the resources next to the executable and copies the CLI.
    let plan = WinUi3Windows.plan(&compiled.app, &context).unwrap();
    let programs: Vec<&str> = plan
        .steps
        .iter()
        .filter_map(|step| match step {
            BuildStep::Run { program, .. } => Some(program.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(programs, ["cargo", "cargo", "cmd"]);
    let mirror = plan
        .steps
        .iter()
        .find_map(|step| match step {
            BuildStep::Mirror { dir, files, .. } => Some((dir, files)),
            _ => None,
        })
        .expect("a mirror step");
    assert_eq!(mirror.0, &output.join("Showcase/resources"));
    assert!(mirror.1.contains(&(
        config.dir.join("media/aurora.mp4"),
        PathBuf::from("media/aurora.mp4")
    )));
    assert_eq!(
        plan.products,
        [
            output.join("Showcase/showcase.exe"),
            output.join("bin/showcase.exe"),
            output.join("skills/showcase/SKILL.md"),
        ]
    );
    // The agent skill spells the CLI path as Windows does.
    let skill = plan
        .steps
        .iter()
        .find_map(|step| match step {
            BuildStep::Write { path, contents } if path.ends_with("skills/showcase/SKILL.md") => {
                Some(String::from_utf8(contents.clone()).unwrap())
            }
            _ => None,
        })
        .expect("the plan writes the skill");
    assert!(
        skill.contains("Relative to this file: `..\\..\\bin\\showcase.exe`."),
        "{skill}"
    );
    assert!(skill.contains("at `%LOCALAPPDATA%\\Programs\\Showcase\\bin\\showcase.exe`"));

    compile(&output);
}

/// A target may build one front end alone: the system XAML without the
/// bootstrapper, or WinUI 3 that offers the runtime's installer.
#[test]
fn a_target_can_build_one_front_end() {
    let root = workspace();
    let (config, compiled) = showcase();
    let generate = |frontends: &[&str]| {
        let target = TargetConfig {
            frontends: frontends.iter().map(|name| name.to_string()).collect(),
            ..windows_target(&config)
        };
        let context = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: root.join("target/bern-test/winui3-frontends"),
            target,
            protocol_package: config.protocol_package.name.clone(),
            protocol_path: config.protocol_package.dir.clone(),
            protocol_module: compiled.protocol_module.clone(),
            engine_package: config.engine_package.name.clone(),
            engine_path: config.engine_package.dir.clone(),
            engine_type: config.engine_type.clone(),
            modules: Vec::new(),
            framework: Framework::Path(root.join("crates")),
            release: false,
        };
        let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
        let text = |name: &str| {
            files
                .iter()
                .find(|file| file.path == Path::new(name))
                .map(|file| String::from_utf8(file.contents.clone()).unwrap())
                .unwrap()
        };
        (
            text("app/build.bat"),
            text("build.json"),
            text("app/app_id.h"),
        )
    };

    let (script, manifest, _) = generate(&["xaml-islands"]);
    assert!(script.contains("/DBERN_WITH_WINUI=0 /DBERN_WITH_ISLANDS=1"));
    assert!(!script.contains("bern_winui.cpp") && script.contains("bern_islands.cpp"));
    assert!(!script.contains("Bootstrap.lib"), "no bootstrapper to link");
    assert!(script.contains(r#"del /q "%OUT%\Microsoft.WindowsAppRuntime.Bootstrap.dll""#));
    assert!(
        manifest.contains(
            r#""frontends": [
    "xaml-islands"
  ]"#
        ),
        "{manifest}"
    );

    let (script, manifest, identity) = generate(&["winui3"]);
    assert!(script.contains("/DBERN_WITH_WINUI=1 /DBERN_WITH_ISLANDS=0"));
    assert!(script.contains("bern_winui.cpp") && !script.contains("bern_islands.cpp"));
    assert!(script.contains("Microsoft.WindowsAppRuntime.Bootstrap.lib"));
    assert!(manifest.contains(r#""winui3""#) && !manifest.contains(r#""xaml-islands""#));
    assert!(
        identity.contains(r#"#define BERN_RUNTIME_INSTALLER L"https://aka.ms/windowsappsdk/2.5/latest/windowsappruntimeinstall-"#),
        "{identity}"
    );

    // Each choice has its own precompiled header.
    let (both, _, _) = generate(&[]);
    // Each input should have its own compiler process under a single-job
    // budget. Both paths must use exactly the same translation units.
    for script in [&both, &script, &generate(&["xaml-islands"]).0] {
        let (_, parallel) = script
            .split_once(r#"if not "%CARGO_BUILD_JOBS%"=="1" goto compile_parallel"#)
            .expect("honor the caller's one-job build budget");
        let (serial, parallel) = parallel.split_once(":compile_parallel").unwrap();
        let files = serial
            .split_once("for %%u in (")
            .unwrap()
            .1
            .split_once(") do (")
            .unwrap()
            .0;
        assert!(serial.contains(r#"cl %CFLAGS% /Yu"bern_pch.h" %PCH% "%%~u" || goto failed"#));
        assert!(serial.contains("goto sources_done"));
        assert!(!serial.contains("/MP"));
        let (parallel, rest) = parallel.split_once(":sources_done").unwrap();
        let sources = parallel
            .split_once(r#"cl %CFLAGS% /MP /Yu"bern_pch.h" %PCH% "#)
            .unwrap()
            .1
            .split_once(" || goto failed")
            .unwrap()
            .0;
        assert_eq!(files, sources);
        assert!(rest.contains(r#"if /i "%~1"=="compile" exit /b 0"#));
    }
    let key = |script: &str| {
        script
            .lines()
            .find(|line| line.starts_with("set \"KEY="))
            .unwrap()
            .to_string()
    };
    assert_ne!(key(&both), key(&script));
}

/// Keep the process-wide build setting local to this test.
#[test]
fn serial_components_are_built_once_for_each_selected_front_end() {
    if std::env::var("CARGO_BUILD_JOBS").as_deref() != Ok("1") {
        let result = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "serial_components_are_built_once_for_each_selected_front_end",
            ])
            .env("CARGO_BUILD_JOBS", "1")
            .output()
            .unwrap();
        assert!(
            result.status.success() && String::from_utf8_lossy(&result.stdout).contains("1 passed"),
            "{result:?}"
        );
        return;
    }

    let (config, compiled) = showcase();
    let root = workspace();
    let mut app = bern_target_api::svg::prepare(&compiled.app, &windows_target(&config));
    // Enlarge reachable components. Unreferenced copies would be pruned.
    for component in &mut app.components {
        if let bern_ir::Node::Element(root) = &mut component.body
            && root.kind == "Form"
        {
            for _ in 0..5 {
                root.children.extend_from_within(..);
            }
        }
    }
    let plain = bern_backend_winui3::Generator::new(&app).interface();
    assert!(plain.contains("static void c_"));
    assert!(!plain.contains("app_components.inl"));
    for frontends in [vec![], vec!["winui3"], vec!["xaml-islands"]] {
        let context = BuildContext {
            project_dir: config.dir.clone(),
            workspace_dir: root.clone(),
            output_dir: root.join("target/bern-test/winui3-serial"),
            target: TargetConfig {
                frontends: frontends.iter().map(|name| name.to_string()).collect(),
                ..windows_target(&config)
            },
            protocol_package: config.protocol_package.name.clone(),
            protocol_path: config.protocol_package.dir.clone(),
            protocol_module: compiled.protocol_module.clone(),
            engine_package: config.engine_package.name.clone(),
            engine_path: config.engine_package.dir.clone(),
            engine_type: config.engine_type.clone(),
            modules: Vec::new(),
            framework: Framework::Path(root.join("crates")),
            release: true,
        };
        let files = WinUi3Windows.generate(&app, &context).unwrap();
        let read = |name: &str| {
            files
                .iter()
                .find(|file| file.path == Path::new(name))
                .map(|file| std::str::from_utf8(&file.contents).unwrap())
        };
        let script = read("app/build.bat").unwrap();
        let header = read("app/app_components.inl").unwrap();
        let objects = read("app/app_components.rsp").unwrap();
        assert!(script.contains(r#"pushd "%OBJ%" || goto failed"#));
        assert!(script.contains(r#"@"%APP%\app_components.rsp""#));
        assert!(script.contains("|| (popd & goto failed)\r\npopd\r\n"));
        let entry = read("app/app_ui.inl").unwrap();
        assert!(entry.contains("#include \"app_components.inl\""));
        assert!(entry.contains("B::Motion const M_press{"));
        assert!(header.contains("extern B::Motion const M_press;"));
        assert!(!header.contains("static void c_"));
        assert_eq!(
            entry.split_once("// Windows.").unwrap().1,
            plain.split_once("// Windows.").unwrap().1
        );
        let mut bodies = entry.to_owned();
        let mut groups = 0;
        while let Some(group) = read(&format!("app/app_views_{groups}.inl")) {
            assert!(!group.contains("#include") && !group.contains("B::Motion const"));
            bodies.push_str(group);
            for (name, frontend) in [("winui", "winui3"), ("islands", "xaml-islands")] {
                let stem = format!("bern_{name}_{groups}");
                let enabled = frontends.is_empty() || frontends.contains(&frontend);
                let source = read(&format!("app/runtime/{stem}.cpp"));
                assert_eq!(source.is_some(), enabled);
                assert_eq!(
                    script.matches(&format!("{stem}.cpp\"")).count(),
                    usize::from(enabled)
                );
                assert_eq!(
                    objects
                        .lines()
                        .filter(|s| *s == format!("{stem}.obj"))
                        .count(),
                    usize::from(enabled)
                );
                if let Some(source) = source {
                    assert!(source.contains(&format!("namespace bern::{name} {{")));
                    assert!(source.contains("#include \"app_components.inl\""));
                    assert!(source.contains(&format!("#include \"app_views_{groups}.inl\"")));
                }
            }
            groups += 1;
        }
        assert!(groups >= 2);
        assert_eq!(
            objects.lines().count(),
            groups * if frontends.is_empty() { 2 } else { 1 }
        );
        for component in &app.components {
            let function = format!("void c_{}(Parent const& p, Ctx const& c)", component.name);
            assert_eq!(header.matches(&format!("{function};")).count(), 1);
            assert_eq!(bodies.matches(&format!("{function} {{")).count(), 1);
        }
    }
}

/// Compile the generated sources on Windows where the Visual Studio C++
/// tools are installed. Linking needs the engine library, which `bern
/// build` makes; compiling both front ends checks the generator.
#[cfg(windows)]
fn compile(output: &Path) {
    use std::process::Command;
    let vswhere = Path::new(&std::env::var("ProgramFiles(x86)").unwrap_or_default())
        .join("Microsoft Visual Studio/Installer/vswhere.exe");
    if !vswhere.is_file() {
        eprintln!("the Visual Studio C++ tools are not installed; skipping the compile check");
        return;
    }
    let result = Command::new("cmd")
        .args(["/d", "/c"])
        .arg(output.join("app/build.bat"))
        .arg("compile")
        .current_dir(output.join("app"))
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "the C++ compiler rejected the generated application:\n{}",
        String::from_utf8_lossy(&result.stdout)
    );
}

#[cfg(not(windows))]
fn compile(_: &Path) {
    eprintln!("not on Windows; skipping the compile check");
}

/// Compile an example, check it for Windows and generate its sources into
/// `target/bern-test/winui3-<name>`.
fn generate_example(name: &str) -> (Application, PathBuf) {
    let root = workspace();
    let config =
        bern_compiler::config::load(&root.join(format!("examples/{name}/Bern.toml"))).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let target_config = windows_target(&config);
    let problems: Vec<_> = WinUi3Windows
        .check(&compiled.app, &target_config)
        .into_iter()
        .filter(|problem| problem.severity != bern_target_api::Severity::Note)
        .collect();
    assert!(problems.is_empty(), "{name}: {problems:#?}");
    let output = root.join(format!("target/bern-test/winui3-{name}"));
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: target_config,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    (compiled.app, output)
}

/// `chrome: unified` reaches the runtime, which then puts the page header in
/// WinUI 3's title bar; the system XAML has no such title bar.
#[test]
fn a_unified_window_keeps_its_page_header_in_the_title_bar() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let start = windows
        .find("inline bool UnifiedHeader(Win const& win)")
        .expect("the runtime reads `unified`");
    for part in [
        "win.Def().unified",
        "bool hasContent = !hidden && page->HasHeaderContent();",
        "bool hasTrailing = !hidden && page->HasTools();",
        "bar.Content(content)",
        "bar.RightHeader(trailing)",
        "double minHeight = covered && hasHeader ? barHeight : 0.0;",
        "bar.AutoRefreshDragRegions(shown);",
        "TitleBarHeightOption::Tall",
        "win.unifiedTall.Peek()",
        "if (unified) PlaceUnifiedHeader(*win, header, page);",
        "if (raw->header) controls::Canvas::SetZIndex(raw->header",
    ] {
        assert!(windows[start..].contains(part), "{part}");
    }
    assert!(core.contains("static bool HasVisibleTools(controls::Panel const& panel)"));
    let (_, output) = generate_example("planner");
    let generated = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    assert!(generated.contains("w.unified = true;"));

    // Also verify code generation for a split-less `chrome: unified` window
    // with a leading toolbar `Text`, trailing toolbar button, and a dark
    // `under_bars` layer.
    let protocol = r#"
#[bern::protocol(namespace = "unified_bar", version = 1)]
pub mod unified_bar {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
    }

    #[commands]
    pub trait Commands {
        fn bump(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use unified_bar_protocol::unified_bar;

#[component]
pub fn app(app: unified_bar::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Unified" }, initial: open, chrome: unified) {
                Stack {
                    Stack(under_bars: true, appearance: dark) {
                        Text(content: tr! { "en" => "Hero" })
                    }
                    Column {
                        Toolbar {
                            Text(content: tr! { "en" => "Brand" })
                            Spacer
                            Button(id: add, label: tr! { "en" => "Add" }) => app.bump()
                        }
                        Text(content: tr! { "en" => "Body" })
                    }
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-unified-bar-src");
    let out_dir = root.join("target/bern-test/winui3-unified-bar");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out_dir);
    for (package, source) in [
        ("unified-bar-protocol", protocol),
        ("unified-bar-ui", ui),
        ("unified-bar-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"unified_bar\"\nbundle_id = \"dev.bern.unifiedbar\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Unified\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"unified-bar-protocol\"\nsource = \"unified-bar-protocol/src/lib.rs\"\n[engine]\npackage = \"unified-bar-core\"\ntype = \"unified_bar_core::Engine\"\n[ui]\npackage = \"unified-bar-ui\"\nsources = [\"unified-bar-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = windows_target(&config);
    let problems = WinUi3Windows.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: out_dir.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    let app_ui = files
        .iter()
        .find(|f| f.path == Path::new("app/app_ui.inl"))
        .map(|f| std::str::from_utf8(&f.contents).unwrap())
        .unwrap();
    for expected in [
        "w.unified = true;",
        "B::LeadingToolbar(p, c,",
        "B::Toolbar(p, c,",
        ".appearance = \"dark\"",
        ".underBars = true",
    ] {
        assert!(app_ui.contains(expected), "missing `{expected}`:\n{app_ui}");
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out_dir);
}

/// The title bar that holds the page header follows what it stands on: the
/// appearance of a layer under the bars, and a text that names the window.
#[test]
fn a_unified_title_bar_follows_what_it_stands_on() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    for part in [
        "inline std::string UnifiedLook(Win const& win)",
        "!win.unifiedHasHeader.Peek()",
        "else if (std::string under = UnifiedLook(win); !under.empty())",
        "if (!covered && win.titleBar.RequestedTheme() != wantedTheme)",
        "if (content && !page->Back())",
        "prev.Margin(namedText->original);",
        "bar.IconSource(names ? nullptr : raw->titleIcon);",
    ] {
        assert!(windows.contains(part), "{part}");
    }
    assert!(widgets.contains("if (!covers && !ctx.appearance.empty())"));
    assert!(widgets.contains("win->barAppearances.emplace_back(token, ctx.appearance);"));
    assert!(widgets.contains("inline Parent ToolsParent("));
}

/// The caption buttons' insets are asked for again while there are none, as
/// the window leaves the full screen.
#[test]
fn missing_caption_insets_are_not_kept() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    for part in [
        "if (left + right <= 0)",
        "if (win.titleBar) win.titleBar.InvalidateMeasure();",
        "if (!hide) {",
        "RestoreTitleBar(win);",
        "FitCaptionHeight(win);",
        "if (current->titleBarInsets != before) PlaceHeader(*current);",
    ] {
        assert!(windows.contains(part), "{part}");
    }
}

/// A view that only scrolls across leaves the mouse wheel to the page,
/// unless `wheel: cross` maps vertical wheel turns to horizontal scrolling.
#[test]
fn a_wheel_over_a_horizontal_view_scrolls_the_page() {
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    for part in [
        "struct WheelTarget : winrt::implements<WheelTarget, IInspectable>",
        "inline void PassWheel(controls::ScrollViewer const& scroller, bool crossWheel = false)",
        "GetKeyState(VK_CONTROL) < 0",
        "if (properties.IsHorizontalMouseWheel()) return;",
        "if (crossWheel && viewer.ScrollableWidth() > 0) {",
        "winrt::get_self<WheelHook>(resources.Lookup(wheelKey))",
        "if (!page) return;",
        "if (horizontal) PassWheel(scroller, props.crossWheel);",
    ] {
        assert!(features.contains(part), "{part}");
    }
    assert!(
        !features.contains("if (viewer.ScrollableWidth() > 0) args.Handled(true);"),
        "PassWheel must not swallow wheel events when no outer vertical ScrollViewer can scroll"
    );
    assert!(widgets.contains("auto hook = winrt::make_self<WheelHook>();"));
}

/// A scroll view writes its position and browsing state after the layout that
/// moved it, when content that follows them may come or go, and its position
/// while it scrolls where nothing snaps.
#[test]
fn a_scroll_position_is_written_after_layout() {
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    for part in [
        "if (alive.expired() || *browseSeq != seq) return;",
        "scroller.AddHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(wheelBrowse), true);",
        "if (alive.expired() || *writeSeq != seq || travelling->get()) return;",
        "if (!viewer || !viewer.IsLoaded()) return;",
        "if (!item || R::KeyText(ctx.Peek(*position)) == item->first) return;",
        "if (!snaps && !travelling->get()) tell();",
        "snaps = props.snap != nullptr",
        "if (*telling) return 0;",
        "Reset reset{telling};",
    ] {
        assert!(features.contains(part), "{part}");
    }
}

/// A small application written here: `ui` is the interface source of the
/// root component `app` (client `inline_app::Client`), `toml` is added to
/// `Bern.toml`, `files` are written beside it. Checked for Windows, the
/// problems other than notes returned with the generated files.
fn generate_inline(
    name: &str,
    ui: &str,
    toml: &str,
    files: &[(&str, &str)],
) -> (
    Vec<bern_target_api::Diagnostic>,
    Vec<bern_target_api::GeneratedFile>,
) {
    let protocol = r#"
#[bern::protocol(namespace = "inline_app", version = 1)]
pub mod inline_app {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
        pub level: f64,
        pub fast: bool,
    }

    #[commands]
    pub trait Commands {
        fn bump(&mut self) -> Result<(), CommandError>;
        fn set_level(&mut self, level: f64) -> Result<(), CommandError>;
        fn set_fast(&mut self, fast: bool) -> Result<(), CommandError>;
    }
}
"#;
    let root = workspace();
    let dir = root.join(format!("target/bern-test/winui3-{name}-src"));
    let out_dir = root.join(format!("target/bern-test/winui3-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out_dir);
    for (package, source) in [
        ("inline-app-protocol", protocol),
        ("inline-app-ui", ui),
        ("inline-app-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    for (file, contents) in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        format!("[app]\nid = \"inline_app\"\nbundle_id = \"dev.bern.inlineapp\"\nversion = \"0.1.0\"\nname = {{ \"en\" = \"Inline\" }}\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"inline-app-protocol\"\nsource = \"inline-app-protocol/src/lib.rs\"\n[engine]\npackage = \"inline-app-core\"\ntype = \"inline_app_core::Engine\"\n[ui]\npackage = \"inline-app-ui\"\nsources = [\"inline-app-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n{toml}"),
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let target = windows_target(&config);
    let problems: Vec<_> = WinUi3Windows
        .check(&compiled.app, &target)
        .into_iter()
        .filter(|problem| problem.severity != bern_target_api::Severity::Note)
        .collect();
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: out_dir.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let generated = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out_dir);
    (problems, generated)
}

fn generated_text<'a>(files: &'a [bern_target_api::GeneratedFile], path: &str) -> &'a str {
    files
        .iter()
        .find(|file| file.path == Path::new(path))
        .map(|file| std::str::from_utf8(&file.contents).unwrap())
        .unwrap_or_else(|| panic!("no {path}"))
}

/// `icon: "play.svg"` names the application's own icon: its outline joins
/// the Fluent paths in the icon catalog, so every control draws it.
#[test]
fn an_app_icon_is_outlined_into_the_icon_catalog() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Icons" }, initial: open) {
                Row {
                    IconButton(id: play, icon: "icons/play.svg", label: tr! { "en" => "Play" }) => app.bump()
                    PopoverButton(id: more, icon: "icons/play.svg", label: tr! { "en" => "More" }) {
                        Text(content: tr! { "en" => "Inside" })
                    }
                }
            }
        }
    }
}
"#;
    let svg = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="3 3 18 18" fill="none" stroke="#fff" stroke-width="1.5" stroke-linecap="round"><path d="M8.5 6v12M15.5 6v12"/></svg>"##;
    let (problems, files) = generate_inline(
        "app-icon",
        ui,
        "[resources]\npaths = [\"icons/play.svg\"]\n",
        &[("icons/play.svg", svg)],
    );
    assert!(problems.is_empty(), "{problems:?}");
    let catalog = generated_text(&files, "app/app_catalog.cpp");
    let line = catalog
        .lines()
        .find(|line| line.contains("if (name == \"icons/play.svg\") return L\"F1 M0,0 L20,20 Z M"))
        .expect("the icon's outline is in the catalog");
    assert_eq!(line.matches('Z').count(), 3, "{line}");
}

/// A menu that opens from a region with an appearance of its own (a
/// player's dark bar) takes that appearance's text and material, as a
/// context menu there does.
#[test]
fn a_menu_takes_the_appearance_of_its_region() {
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let start = widgets
        .find("inline void ThemeMenu(")
        .expect("menus are themed in one place");
    let theme = &widgets[start..];
    assert!(theme.contains("RequestedThemeProperty()"));
    assert!(theme.contains("ThemedAcrylicBackdrop>(dark)"));
    assert!(theme.contains("flyout.ShouldConstrainToRootBounds(true);"));
    assert!(!widgets.contains("PresenterTheme(L\"MenuFlyoutPresenter\", ctx.appearance)"));
    let structure = include_str!("../templates/cpp/bern_ui_structure.inl");
    assert!(structure.contains("ThemeMenu(flyout, ctx.appearance, false, ctx.win);"));
}

/// Regression checks for PR #173 fixes: bound `Tooltip(keys:)`, `HoldKeys`
/// quiet/deactivation safety, `ClearImmersiveDrag` clearing `Caption`, and
/// `Stack` recognizing `bern-native`.
#[test]
fn player_control_fixes_are_wired_in_winui3() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[session(id = "main")]
pub struct Draft {
    pub fast: bool,
    pub key: String,
}

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Player" }, initial: open) {
                Column {
                    Shortcut(key: "right", hold: draft.fast, hold_after: 0.25, quiet: true) => app.bump()
                    Tooltip(content: tr! { "en" => "Play" }, keys: draft.key, placement: above) {
                        Button(id: play, label: tr! { "en" => "Play" }) => app.bump()
                    }
                }
            }
        }
    }
}
"#;
    let (problems, files) = generate_inline("player-fixes", ui, "", &[]);
    assert!(problems.is_empty(), "{problems:?}");
    let generated = generated_text(&files, "app/app_ui.inl");
    assert!(generated.contains(".boundKeys ="), "{generated}");
    assert!(generated.contains(".placement = \"above\""), "{generated}");
    assert!(generated.contains(".hold ="), "{generated}");
    assert!(generated.contains(".quiet = true"), "{generated}");

    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    assert!(windows.contains("ClearRegionRects(NonClientRegionKind::Caption)"));
    assert!(windows.contains("if (quiet->direct && quiet->key == args.Key()"));
    assert!(windows.contains("QueueImmersiveDrag"));
    assert!(windows.contains("win->onDeactivate"));

    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    assert!(widgets.contains("r == L\"bern-native\""));
    assert!(widgets.contains("WeightNamed(\"bold\")"));
}

/// A `quiet` shortcut's key is no input for `window.idle`: both the runtime
/// template hooks, generated `.quiet = true` code, and target capability
/// checking are verified end-to-end.
#[test]
fn a_quiet_shortcut_does_not_wake_the_window() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    for part in [
        "bool consumed = win->quietKeyConsumed && *win->quietKeyConsumed == args.Key();",
        "win->quietKeyConsumed.reset();",
        "if (consumed) return;",
        "if (modifier != VirtualKeyModifiers::None && !B::shortcutRecording && GetKeyState(VK_LWIN) >= 0 && GetKeyState(VK_RWIN) >= 0)",
        "if ((quiet->modifiers & modifier) != VirtualKeyModifiers::None && quiet->enabled()) return;",
    ] {
        assert!(windows.contains(part), "{part}");
    }
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    for part in [
        "auto quiet = props.quiet ? isEnabled : std::function<bool()>();",
        "win->quietKeyConsumed = targetKey;",
    ] {
        assert!(features.contains(part), "{part}");
    }

    let root = workspace();
    let dir = std::env::temp_dir().join(format!("bern-winui-quiet-{}", std::process::id()));
    let out_dir = root.join("target/bern-test/winui3-quiet");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out_dir);
    for (package, source) in [
        (
            "quiet-protocol",
            r#"
#[bern::protocol(namespace = "quiet", version = 1)]
pub mod quiet {
    #[value]
    pub struct Row {
        #[content]
        pub id: String,
    }
    #[state]
    pub struct State {
        pub active: bool,
        pub rows: Vec<Row>,
    }
    #[commands]
    pub trait Commands {
        fn seek(&mut self) -> Result<(), CommandError>;
    }
}
"#,
        ),
        (
            "quiet-ui",
            r#"
use bern::prelude::*;
use quiet_protocol::quiet;

#[bern::session]
pub struct ScrollDraft {
    pub current: String,
}

#[component]
pub fn app(app: quiet::Client, windows: AppWindows, #[session] scroll: ScrollDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Player" }, initial: open, idle_after: 3) {
                Column {
                    Shortcut(key: "right", enabled: app.active, quiet: true) => app.seek()
                    Shortcut(key: "cmd+left", quiet: true) => app.seek()
                    Shortcut(key: "space", quiet: false) => app.seek()
                    ScrollView(axis: vertical, position: scroll.current) {
                        Column {
                            ForEach(items: app.rows, key: id) |row| {
                                Text(content: row.id)
                            }
                        }
                    }
                }
            }
        }
    }
}
"#,
        ),
        ("quiet-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"quiet\"\nbundle_id = \"dev.bern.quiet\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Quiet\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"quiet-protocol\"\nsource = \"quiet-protocol/src/lib.rs\"\n[engine]\npackage = \"quiet-core\"\ntype = \"quiet_core::Engine\"\n[ui]\npackage = \"quiet-ui\"\nsources = [\"quiet-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = windows_target(&config);
    let problems = WinUi3Windows.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    struct NoQuietTarget;
    impl Target for NoQuietTarget {
        fn descriptor(&self) -> bern_target_api::TargetDescriptor {
            let mut d = WinUi3Windows.descriptor();
            static FEATS: std::sync::OnceLock<Vec<&'static str>> = std::sync::OnceLock::new();
            let base = d.features;
            d.features = FEATS.get_or_init(|| {
                base.iter()
                    .copied()
                    .filter(|f| *f != bern_target_api::feature::QUIET_SHORTCUTS)
                    .collect()
            });
            d
        }
        fn check(
            &self,
            app: &bern_ir::Application,
            _: &bern_target_api::TargetConfig,
        ) -> Vec<bern_target_api::Diagnostic> {
            bern_target_api::check_common(self, app)
        }
        fn generate(
            &self,
            _: &bern_ir::Application,
            _: &BuildContext,
        ) -> Result<Vec<bern_target_api::GeneratedFile>, Vec<bern_target_api::Diagnostic>> {
            Ok(vec![])
        }
        fn plan(
            &self,
            _: &bern_ir::Application,
            _: &BuildContext,
        ) -> Result<bern_target_api::BuildPlan, Vec<bern_target_api::Diagnostic>> {
            Ok(bern_target_api::BuildPlan::default())
        }
    }
    let warnings = NoQuietTarget.check(&compiled.app, &target);
    assert!(
        warnings.iter().any(|d| !d.is_error()
            && d.message
                .contains("ignores `quiet` of `Shortcut`: its key wakes a window at rest")),
        "expected quiet_shortcuts warning: {warnings:?}"
    );
    let files = WinUi3Windows
        .generate(
            &compiled.app,
            &BuildContext {
                project_dir: config.dir.clone(),
                workspace_dir: root.clone(),
                output_dir: out_dir.clone(),
                target,
                protocol_package: config.protocol_package.name.clone(),
                protocol_path: config.protocol_package.dir.clone(),
                protocol_module: compiled.protocol_module.clone(),
                engine_package: config.engine_package.name.clone(),
                engine_path: config.engine_package.dir.clone(),
                engine_type: config.engine_type.clone(),
                modules: Vec::new(),
                framework: Framework::Path(root.join("crates")),
                release: false,
            },
        )
        .unwrap();
    for file in &files {
        let path = out_dir.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let app_ui = std::fs::read_to_string(out_dir.join("app/app_ui.inl")).unwrap();
    assert!(
        app_ui.contains(".keys = \"right\"") && app_ui.contains(".quiet = true"),
        "{app_ui}"
    );
    assert!(
        app_ui.contains(".keys = \"cmd+left\"") && app_ui.matches(".quiet = true").count() == 2,
        "{app_ui}"
    );
    assert!(app_ui.contains(".keys = \"space\""), "{app_ui}");
    compile(&out_dir);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The planner: sidebar items that come and go, styled buttons and sidebar
/// items, a drawing with a pattern and series, a marked text, shared
/// elements, transitions and an immersive window that rests.
#[test]
fn planner_generates_without_warnings() {
    let (_, output) = generate_example("planner");
    let ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    assert!(!ui.contains("unsupported"), "{ui}");
    for expected in [
        "static B::StyleDef const S_sidebarItem = [] {",
        "static B::StyleDef const S_buttonHero = [] {",
        "static B::PatternDef const P_gingham{",
        "static B::Transition const X_pop_in{",
        "B::SidebarItem(p, c, {",
        ".style = &S_sidebarItem",
        "B::Canvas(p, c, {",
        "B::PatternOp{.pattern = &P_gingham",
        "B::SeriesOp{.values = R::Numbers(",
        // A dashed outline.
        ".dash = 4.5, .dashGap = 3.0",
        ".mark = \"accent\"",
        ".hero = \"title\"",
        ".appear = &X_pop_in, .disappear = &X_fade",
        "c.WindowFlag(\"idle\")",
        "w.idleAfter = 3.0;",
        "w.immersive = [](Ctx const& c)",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`");
    }
    compile(&output);
}

/// The gallery: every v0.29 feature and the four of v0.30.
/// The animated SVG example: its runtime is generated only for
/// applications declaring `Svg`, so no other test compiles it.
#[test]
fn svg_animation_generates_and_compiles() {
    let (_, output) = generate_example("svg-animation");
    let ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    assert!(ui.contains("B::Svg(p, c, {"), "{ui}");
    let svg = std::fs::read_to_string(output.join("app/runtime/bern_ui_svg.inl")).unwrap();
    assert!(svg.contains("namespace B {"));
    compile(&output);
}

#[test]
fn gallery_generates_without_warnings() {
    let (_, output) = generate_example("gallery");
    let ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    assert!(!ui.contains("unsupported"), "{ui}");
    for expected in [
        "B::Toast(p, c, {",
        "B::Inspector(p, c, {.presented = Field{",
        "B::SplitButton(p, c, {",
        // The caption's split button shows engine state and sets it.
        "B::SplitButton(p, c, {.id = \"caption\"",
        ".current = ",
        "B::PopoverButton(p, c, {",
        "B::Drop(p, c, {",
        "B::Pinch(p, c, {",
        "B::Swipe(p, c, {",
        "B::Rail(p, c, {",
        "B::Place(p, c, {.at = B::Len(Get(",
        "B::ContentButton(p, c, {",
        "B::Shortcut(c, \"cmd+o\", \"open_file\", \"activate\");",
        "B::Shortcut(c, \"cmd+k\", \"find\", \"focus\");",
        ".pick = Field{",
        ".files = \"video\"",
        "B::ScrollView(p, c, {.axis = \"horizontal\", .snap = \"center\", .position = Field{",
        ".scrollScale = 1.12, .scrollOpacity = 0.6",
        ".hideIndicators = true",
        ".stagger = 0.04",
        "c.Write(Field{",
        "B::Adaptive(p, c, \"film_controls\", std::array<Build, 4>{",
        "w.dialog = true;",
        "w.accent = ThemeAccent;",
        "w.appearance = ThemeAppearance;",
        ".reveal = true",
        ".appearance = \"dark\"",
        ".nudge = [](Ctx const& c)",
        // The record in the about window turns.
        ".spin = [](Ctx const& c)",
        ".spinPeriod = 12",
        // Its picture beneath, lit under the pointer inside its corner, with static preblur.
        ".glow = 1.0, .glowOpacity = 0.3, .glowCorner = 12.0",
        ".blur = 16.0",
        "R::Url(c.Engine(",
        "B::KeyShortcut(p, c, {.keys = \"escape\"",
        "B::DefaultFocus(c, ",
        "c.WindowFlag(\"tv\")",
        "R::Append(c.Peek(",
        "R::DropLast(c.Peek(",
        ".suggest = true",
        // The about window's first tab shows only its symbol.
        ".icon = \"info.circle\", .iconOnly = true, .build = ",
        // The details' keys follow state, and the user chooses them.
        "B::Shortcut(c, [](Ctx const& c) { return ",
        "B::ShortcutInput(p, c, {.id = \"details_key\"",
        // The table page: headings that sort, a row menu, a primary
        // action; a field whose edits rename; a button that pastes.
        "B::Table(p, c, {.id = \"swatch_table\"",
        "B::TableColumnDef{.title = ",
        ".width = 200.0, .sorted = [](Ctx const& c)",
        "B::MenuItemDef{.id = \"table_favorite\"",
        "B::TextInput(p, c, {.id = \"rename\"",
        ".paste = Field{",
        // Choosing a pattern opens it.
        "B::Watch(p, c, {.value = ",
        // The about window's note in the accent, and the login item.
        ".color = \"accent\"",
        ".current = StatusArea::LoginCurrent(), .change = StatusArea::LoginChange()",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`");
    }
    let catalog = std::fs::read_to_string(output.join("app/app_catalog.cpp")).unwrap();
    for expected in [
        "c.mediumBelow = 1024.0;",
        "c.fileKinds.push_back({\"video\", {\"mp4\"",
        "wchar_t const* IconGlyph(",
        "if (!OnWindows11()) {",
        "wchar_t const* IconPath(",
    ] {
        assert!(catalog.contains(expected), "missing `{expected}`");
    }
    for family in ["quote.bubble", "text.bubble", "captions.bubble"] {
        for suffix in ["", ".fill"] {
            let path = format!(r#"if (name == "{family}{suffix}") return L"F1 "#);
            assert!(
                catalog.contains(&path),
                "missing Fluent path for {family}{suffix}"
            );
        }
    }
    compile(&output);
}

/// The showcase with a `TabAccessory` in its first `Tabs`, shown while a
/// literal holds.
fn add_tab_accessory(app: &mut bern_ir::Application) {
    use bern_ir::{Element, Expr, ExprKind, Node, Prop, SourceLocation};
    fn into(node: &mut Node) -> bool {
        match node {
            Node::Element(element) if element.kind == "Tabs" => {
                element.children.push(Node::Element(Element {
                    kind: "TabAccessory".into(),
                    id: None,
                    path: "test.accessory".into(),
                    props: [(
                        "shown".into(),
                        Prop::Expr {
                            expr: Expr {
                                ty: bern_protocol::Type::Bool,
                                kind: ExprKind::Literal {
                                    value: bern_protocol::Value::Bool(true),
                                },
                            },
                        },
                    )]
                    .into(),
                    template: None,
                    children: vec![Node::Element(Element {
                        kind: "Spacer".into(),
                        id: None,
                        path: "test.accessory.0".into(),
                        props: Default::default(),
                        template: None,
                        children: vec![],
                        action: None,
                        skeleton: None,
                        source: SourceLocation {
                            file: "tabs.rs".into(),
                            line: 1,
                            column: 1,
                        },
                    })],
                    action: None,
                    skeleton: None,
                    source: SourceLocation {
                        file: "tabs.rs".into(),
                        line: 1,
                        column: 1,
                    },
                }));
                true
            }
            Node::Element(element) => element.children.iter_mut().any(into),
            Node::If(node) => {
                node.branches
                    .iter_mut()
                    .any(|(_, body)| body.iter_mut().any(into))
                    || node.otherwise.iter_mut().any(into)
            }
            _ => false,
        }
    }
    assert!(
        app.components
            .iter_mut()
            .any(|component| into(&mut component.body))
    );
}

#[test]
fn tab_accessory_is_a_card_under_the_pages() {
    let (config, mut compiled) = showcase();
    add_tab_accessory(&mut compiled.app);
    let root = workspace();
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/winui3-tab-accessory"),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    let source = files
        .iter()
        .map(|f| String::from_utf8_lossy(&f.contents).into_owned())
        .collect::<String>();
    assert!(
        source.contains("B::TabAccessory{.shown = [](Ctx const& c) { return "),
        "{source}"
    );
}

fn node(
    kind: &str,
    props: Vec<(&str, bern_ir::Prop)>,
    children: Vec<bern_ir::Node>,
) -> bern_ir::Node {
    bern_ir::Node::Element(bern_ir::Element {
        kind: kind.into(),
        id: matches!(kind, "Menu" | "SearchItem" | "Button")
            .then(|| format!("test_{}", kind.to_lowercase())),
        path: format!("test.{kind}"),
        props: props
            .into_iter()
            .map(|(name, prop)| (name.to_string(), prop))
            .collect(),
        template: None,
        children,
        action: None,
        skeleton: None,
        source: bern_ir::SourceLocation {
            file: "features.rs".into(),
            line: 1,
            column: 1,
        },
    })
}

fn number(value: f64) -> bern_ir::Prop {
    bern_ir::Prop::Number { value }
}

fn flag(value: bool) -> bern_ir::Prop {
    bern_ir::Prop::Expr {
        expr: bern_ir::Expr {
            ty: bern_protocol::Type::Bool,
            kind: bern_ir::ExprKind::Literal {
                value: bern_protocol::Value::Bool(value),
            },
        },
    }
}

fn word(value: &str) -> bern_ir::Prop {
    bern_ir::Prop::Keyword {
        value: value.into(),
    }
}

fn words(value: &str) -> bern_ir::Prop {
    bern_ir::Prop::Text {
        text: bern_ir::Text::Dynamic {
            expr: bern_ir::Expr {
                ty: bern_protocol::Type::Text,
                kind: bern_ir::ExprKind::Literal {
                    value: bern_protocol::Value::Text(value.into()),
                },
            },
        },
    }
}

fn icon(name: &str) -> bern_ir::Prop {
    bern_ir::Prop::Icon { name: name.into() }
}

/// The showcase with a scene and a layer that bleeds out of it, an
/// accordion, wrapping rows, a grid of cells, a modal, a form's layout,
/// icon-only labels and menus, capsule
/// controls, a search item, a layer under the window's bars and a capsule
/// button around its content at the end of its first component.
fn add_layout_features(app: &mut bern_ir::Application) {
    let text = || {
        node(
            "Text",
            vec![
                ("content", words("Text")),
                ("lines", number(2.0)),
                ("font_size", number(12.0)),
                ("line_height", number(16.0)),
            ],
            vec![],
        )
    };
    let features = node(
        "Column",
        vec![("padding_x", number(12.0)), ("padding_y", number(4.0))],
        vec![
            node(
                "ScaleBox",
                vec![("width", number(400.0)), ("height", number(300.0))],
                vec![
                    node(
                        "Positioned",
                        vec![
                            ("x", number(0.0)),
                            ("y", number(0.0)),
                            ("width", number(400.0)),
                            ("height", number(300.0)),
                            ("bleed", flag(true)),
                        ],
                        vec![],
                    ),
                    node(
                        "Positioned",
                        vec![
                            ("x", number(10.0)),
                            ("y", number(20.0)),
                            ("width", number(100.0)),
                            ("height", number(40.0)),
                            ("animate", word("smooth")),
                        ],
                        vec![node(
                            "Marquee",
                            vec![("duration", number(8.0)), ("phase", number(0.2))],
                            vec![text()],
                        )],
                    ),
                ],
            ),
            node(
                "Accordion",
                vec![
                    ("count", number(3.0)),
                    ("selected", number(1.0)),
                    ("collapsed_width", number(40.0)),
                    ("height", number(120.0)),
                    ("corner", number(12.0)),
                    ("animate", word("bouncy")),
                ],
                vec![text(), text(), text()],
            ),
            node(
                "Flow",
                vec![("gap", number(4.0))],
                vec![node(
                    "Label",
                    vec![
                        ("title", words("Star")),
                        ("icon", icon("star")),
                        ("display", word("icon")),
                    ],
                    vec![],
                )],
            ),
            node(
                "Grid",
                vec![
                    ("min_width", number(80.0)),
                    ("row_gap", number(6.0)),
                    ("cell_ratio", number(0.667)),
                    ("cell_extra", number(20.0)),
                ],
                vec![
                    node(
                        "Image",
                        vec![
                            (
                                "source",
                                bern_ir::Prop::Resource {
                                    name: "images/bern.png".into(),
                                },
                            ),
                            ("corner", number(8.0)),
                            ("rendering", word("template")),
                            ("aspect", number(1.5)),
                        ],
                        vec![],
                    ),
                    // A picture lowered from an SVG with colors per
                    // appearance: one for the dark one beside it.
                    node(
                        "Image",
                        vec![
                            (
                                "source",
                                bern_ir::Prop::Resource {
                                    name: "images/bern.png".into(),
                                },
                            ),
                            (
                                "dark_source",
                                bern_ir::Prop::Resource {
                                    name: "images/bern-dark.png".into(),
                                },
                            ),
                            ("width", number(24.0)),
                            ("height", number(24.0)),
                        ],
                        vec![],
                    ),
                    // Flying, it is drawn larger than its size on the way.
                    node(
                        "Image",
                        vec![
                            (
                                "source",
                                bern_ir::Prop::Resource {
                                    name: "images/bern.png".into(),
                                },
                            ),
                            ("width", number(48.0)),
                            ("height", number(27.0)),
                            ("hero", word("still")),
                        ],
                        vec![],
                    ),
                ],
            ),
            node(
                "Row",
                vec![("align", word("baseline"))],
                vec![
                    text(),
                    node("Spacer", vec![], vec![]),
                    node(
                        "Menu",
                        vec![
                            ("label", words("More")),
                            ("icon", icon("ellipsis")),
                            ("style", word("icon")),
                            ("shape", word("capsule")),
                            ("height", number(30.0)),
                        ],
                        vec![],
                    ),
                    node(
                        "ControlGroup",
                        vec![("height", number(32.0))],
                        vec![node(
                            "SearchItem",
                            vec![
                                ("label", words("Open")),
                                ("icon", icon("folder")),
                                ("detail", words("File")),
                                ("hint", words("⌘O")),
                            ],
                            vec![],
                        )],
                    ),
                ],
            ),
            node(
                "Form",
                vec![("gap", number(12.0)), ("row_height", number(44.0))],
                vec![node(
                    "Section",
                    vec![("style", word("plain")), ("padding_x", number(8.0))],
                    vec![text()],
                )],
            ),
            node(
                "Modal",
                vec![
                    ("width", number(300.0)),
                    ("height", number(200.0)),
                    ("cover", word("compact")),
                ],
                vec![text()],
            ),
            // As tall as its content.
            node("Modal", vec![("width", number(280.0))], vec![text()]),
            // A scene under the window's bars, and a capsule button around
            // its content.
            node("Stack", vec![("under_bars", word("true"))], vec![text()]),
            node(
                "Button",
                vec![
                    ("label", words("Continue")),
                    ("shape", word("capsule")),
                    ("height", number(32.0)),
                ],
                vec![node("Row", vec![], vec![text()])],
            ),
        ],
    );
    let component = app
        .components
        .iter_mut()
        .find(|component| {
            matches!(&component.body, bern_ir::Node::Element(body) if body.kind == "Form")
        })
        .expect("a component whose body is a form");
    let bern_ir::Node::Element(body) = &mut component.body else {
        unreachable!()
    };
    body.children.push(features);
}

/// The layout features of the scaled scenes, accordions, flows, cell
/// grids, modals and form layouts generate the runtime's calls; on Windows
/// with the C++ tools both front ends compile them.
#[test]
fn layout_features_generate_for_winui3() {
    let (config, mut compiled) = showcase();
    add_layout_features(&mut compiled.app);
    let problems = WinUi3Windows.check(&compiled.app, &windows_target(&config));
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    let root = workspace();
    let output = root.join("target/bern-test/winui3-layout-features");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    assert!(!ui.contains("unsupported"), "{ui}");
    for expected in [
        "B::Stack(p, c, {.axis = \"column\", .paddingX = B::Len(12.0), .paddingY = B::Len(4.0)}, ",
        "B::ScaleBox(p, c, {.width = B::Len(400.0), .height = B::Len(300.0)}, ",
        // The background bleeds past the scene's edges; the other layer
        // stays in the scene.
        "B::Positioned(p, c, {.x = B::Len(0.0), .y = B::Len(0.0), .width = B::Len(400.0), .height = B::Len(300.0), .bleed = [](Ctx const& c) { return Value::Bool(true); }}, ",
        "B::Positioned(p, c, {.x = B::Len(10.0), .y = B::Len(20.0), .width = B::Len(100.0), .height = B::Len(40.0), .animate = &M_smooth}, ",
        "B::Marquee(p, c, {.duration = B::Len(8.0), .phase = 0.2}, ",
        ".lines = 2.0, .fontSize = B::Len(12.0), .lineHeight = B::Len(16.0)}",
        "B::Accordion(p, c, {.count = B::Len(3.0), .selected = B::Len(1.0), .collapsedWidth = B::Len(40.0), .height = B::Len(120.0), .corner = B::Len(12.0), .animate = &M_bouncy}, ",
        "B::Flow(p, c, {.gap = B::Len(4.0)}, ",
        ".iconOnly = true}",
        ".rowGap = B::Len(6.0), .cellRatio = 0.667, .cellExtra = B::Len(20.0)}",
        ".corner = B::Len(8.0), .templated = true, .aspect = 1.5, .decodeMax = 168.0}",
        "B::Image(p, c, {.source = \"images/bern.png\", .darkSource = \"images/bern-dark.png\", .width = B::Len(24.0), .height = B::Len(24.0)});",
        "B::Image(p, c, {.source = \"images/bern.png\", .width = B::Len(48.0), .height = B::Len(27.0), .flies = true});",
        ".align = \"baseline\"",
        "B::MenuLook{.iconOnly = true, .shape = B::ControlShape{.capsule = true, .height = B::Len(30.0)}}",
        "B::ControlGroup(p, c, {.height = B::Len(32.0)}, ",
        "B::SearchItem(p, c, {.id = \"test_searchitem\"",
        "B::Form(p, c, nullptr, {.gap = 12.0, .rowHeight = 44.0}, ",
        "B::Section(p, c, nullptr, nullptr, {.plain = true, .paddingX = 8.0}, ",
        "B::Modal(p, c, {.width = B::Len(300.0), .height = B::Len(200.0), .cover = true}, ",
        "B::Modal(p, c, {.width = B::Len(280.0)}, ",
        ".underBars = true}",
        "B::ContentButton(p, c, {.id = \"test_button\"",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`");
    }
    compile(&output);
}

/// The showcase with a button around a picture whose progress runs along
/// its foot, in a column wider than the picture, and a vertical rail beside
/// a bar.
fn add_rails_in_stacks(app: &mut bern_ir::Application) {
    let bar = |size: &str, length: f64| {
        node(
            "Canvas",
            vec![
                ("from", number(0.0)),
                ("to", number(0.86)),
                (size, number(length)),
            ],
            vec![node(
                "Shape",
                vec![("kind", word("rect")), ("fill", word("accent"))],
                vec![],
            )],
        )
    };
    let column = node(
        "Column",
        vec![("width", number(296.0))],
        vec![
            node(
                "Button",
                vec![("label", words("Playing"))],
                vec![node(
                    "Stack",
                    vec![("align", word("bottom_leading"))],
                    vec![
                        node(
                            "Image",
                            vec![
                                (
                                    "source",
                                    bern_ir::Prop::Resource {
                                        name: "images/bern.png".into(),
                                    },
                                ),
                                ("width", number(208.0)),
                                ("height", number(117.0)),
                                ("corner", number(8.0)),
                            ],
                            vec![],
                        ),
                        node("Rail", vec![], vec![bar("height", 3.0)]),
                    ],
                )],
            ),
            node(
                "Stack",
                vec![("align", word("top_leading"))],
                vec![
                    node(
                        "Canvas",
                        vec![("width", number(40.0)), ("height", number(120.0))],
                        vec![node("Shape", vec![("kind", word("rect"))], vec![])],
                    ),
                    node(
                        "Rail",
                        vec![("axis", word("vertical"))],
                        vec![bar("width", 3.0)],
                    ),
                ],
            ),
        ],
    );
    let component = app
        .components
        .iter_mut()
        .find(|component| {
            matches!(&component.body, bern_ir::Node::Element(body) if body.kind == "Form")
        })
        .expect("a component whose body is a form");
    let bern_ir::Node::Element(body) = &mut component.body else {
        unreachable!()
    };
    body.children.push(column);
}

/// A rail among a stack's layers is their backdrop: the stack takes the
/// picture's size, not the column's width, and the rail along the
/// picture's foot (or beside the bar) is as long as it. The rail asks for
/// no length of its own where it is given one; a vertical rail fills only
/// along its axis, as a horizontal one does.
#[test]
fn a_rail_in_a_stack_takes_the_size_of_its_other_layers() {
    let (config, mut compiled) = showcase();
    add_rails_in_stacks(&mut compiled.app);
    let problems = WinUi3Windows.check(&compiled.app, &windows_target(&config));
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    let root = workspace();
    let output = root.join("target/bern-test/winui3-rails-in-stacks");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    assert!(!ui.contains("unsupported"), "{ui}");
    let order = [
        "B::Stack(p, c, {.axis = \"column\", .width = B::Len(296.0)}, ",
        "B::ContentButton(p, c, {.id = \"test_button\"",
        "B::Layers(p, c, {.align = \"bottom_leading\"}, ",
        ".width = B::Len(208.0), .height = B::Len(117.0)",
        "B::Rail(p, c, {}, ",
        "B::Place(p, c, {.from = B::Len(0.0), .to = B::Len(0.86)}, ",
        "B::Canvas(p, c, {.height = B::Len(3.0)}, ",
        "B::Layers(p, c, {.align = \"top_leading\"}, ",
        "B::Canvas(p, c, {.width = B::Len(40.0), .height = B::Len(120.0)}, ",
        "B::Rail(p, c, {.axis = \"vertical\"}, ",
        "B::Canvas(p, c, {.width = B::Len(3.0)}, ",
    ];
    let mut at = 0;
    for expected in order {
        let found = ui[at..]
            .find(expected)
            .unwrap_or_else(|| panic!("missing `{expected}` after the earlier parts"));
        at += found + expected.len();
    }
    // The runtime the calls go to: a rail is a backdrop among layers, asks
    // for no length where one is given, and a vertical one fills along its
    // axis only.
    let core = std::fs::read_to_string(output.join("app/runtime/bern_ui_core.inl")).unwrap();
    let motion = std::fs::read_to_string(output.join("app/runtime/bern_ui_motion.inl")).unwrap();
    for (runtime, expected) in [
        (
            &core,
            "return role.starts_with(L\"bern-rail\") || role == L\"bern-canvas\";",
        ),
        (
            &core,
            "role == L\"bern-rail-h\" || role == L\"bern-rail-wh\")",
        ),
        (&motion, "float main = std::isinf(length) ? longest : 0;"),
        (
            &motion,
            "impl->vertical ? L\"bern-rail-h\" : L\"bern-rail-w\"",
        ),
    ] {
        assert!(runtime.contains(expected), "missing `{expected}`");
    }
    compile(&output);
}

const FORMATS_PROTOCOL: &str = r#"
#[bern::protocol(namespace = "formats", version = 1)]
pub mod formats {
    use bern::prelude::*;

    #[value]
    pub enum Size {
        #[label(tr! { "en" => "small", "zh-Hans" => "小" })]
        Small,
        #[label(tr! { "en" => "large", "zh-Hans" => "大" })]
        Large,
    }

    #[value]
    pub enum Notice {
        #[label(tr! { "en" => "No notice", "zh-Hans" => "没有通知" })]
        Nothing,
        #[label(tr! { "en" => "Saved {name} on {day, date, EEE, MMM d}", "zh-Hans" => "已保存 {name}，{day, date, M月d日 EEE}" })]
        Saved {
            #[content]
            name: String,
            day: CalendarDate,
        },
        #[label(tr! { "en" => "{n, plural, one {# {size} file} other {# {size} files}}", "zh-Hans" => "{n} 个{size}文件" })]
        Files { n: i64, size: Size },
    }

    #[value]
    pub struct Entry {
        pub id: i64,
        #[content]
        pub name: String,
    }

    #[state]
    pub struct State {
        pub count: i64,
        pub seconds: f64,
        pub today: CalendarDate,
        pub notice: Notice,
        pub entries: Vec<Entry>,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self) -> Result<(), CommandError>;
    }
}
"#;

const FORMATS_UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: formats::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Formats", "zh-Hans" => "格式" }, initial: open) {
                Column {
                    Text(content: tr! { "en" => "{n, plural, =0 {no files} one {# file} other {# files}}", "zh-Hans" => "{n} 个文件"; n: app.count })
                    Text(content: tr! { "en" => "Today is {d, date, EEEE, MMMM d, y}", "zh-Hans" => "今天是 {d, date, y年M月d日 EEEE}"; d: app.today })
                    Text(content: tr! { "en" => "{t, duration, m:ss} used", "zh-Hans" => "已用 {t, duration, m:ss}"; t: app.seconds })
                    Text(content: tr! { "en" => "Braces {{stay}}", "zh-Hans" => "括号 {{保留}}" })
                    Text(content: app.notice)
                }
            }
            StatusItem(shown: app.count > 0, image: "art/tray.svg", label: tr! { "en" => "Formats: {n}", "zh-Hans" => "格式：{n}"; n: app.count }, login_item: true) {
                CommandItem(id: add, label: tr! { "en" => "Add", "zh-Hans" => "添加" }, checked: app.count > 2) => app.add()
                Divider
                CommandMenu(label: tr! { "en" => "More", "zh-Hans" => "更多" }) {
                    if app.count > 0 {
                        CommandItem(id: add_more, label: tr! { "en" => "Add more", "zh-Hans" => "再添加" }, enabled: app.count < 9) => app.add()
                    } else {
                        Divider
                    }
                }
                ForEach(items: app.entries, key: id) |entry| {
                    CommandItem(id: entry, label: tr! { "en" => "Open {name}", "zh-Hans" => "打开 {name}"; name: entry.name }) => windows.main.open()
                }
                match app.notice {
                    Notice::Saved { name, day } => {
                        CommandItem(id: saved, label: tr! { "en" => "Saved {name}", "zh-Hans" => "已保存 {name}"; name: name }) => app.add()
                    }
                    _ => { Divider }
                }
            }
        }
    }
}
"#;

/// A project with plural branches, dates, durations and labels that show
/// their variant's fields, compiled from sources written under `dir`.
fn formats_project(dir: &Path) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let _ = std::fs::remove_dir_all(dir);
    for (package, source) in [
        ("formats-protocol", FORMATS_PROTOCOL),
        ("formats-ui", FORMATS_UI),
        ("formats-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::create_dir_all(dir.join("art")).unwrap();
    std::fs::write(
        dir.join("art/tray.svg"),
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16"><circle cx="8" cy="8" r="7" fill="#08f"/></svg>"##,
    )
    .unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "formats"
bundle_id = "dev.bern.formats"
version = "0.1.0"
name = { "en" = "Formats", "zh-Hans" = "格式" }

[languages]
supported = ["en", "zh-Hans"]
default = "en"

[protocol]
package = "formats-protocol"
source = "formats-protocol/src/lib.rs"

[engine]
package = "formats-core"
type = "formats_core::Engine"

[ui]
package = "formats-ui"
sources = ["formats-ui/src/lib.rs"]
root = "app"

[resources]
paths = ["art/tray.svg"]

[targets.android]
platform = "android"

[targets.windows]
platform = "windows"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    (config, compiled)
}

/// Texts with plural branches, dates and durations pass typed arguments;
/// the catalog says which fields a label shows; the string tables keep
/// Bern's format for texts with arguments and carry the date names.
#[test]
fn text_formats_generate_for_winui3() {
    let root = workspace();
    let (config, compiled) = formats_project(&root.join("target/bern-test/winui3-formats-project"));
    let problems = WinUi3Windows.check(&compiled.app, &windows_target(&config));
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    let output = root.join("target/bern-test/winui3-formats");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    for expected in [
        "{\"n\", bern::Text::ArgOf(",
        "{\"d\", bern::Text::DateArg(",
        "{\"t\", bern::Text::ArgOf(",
        // The status item: its menu is built when it opens, branches and
        // rows as C++ control flow.
        "static void StatusMenu(Ctx const& c, StatusArea::Menu& m) {",
        "m.Sub(bern::Text::Tr(",
        "for (auto const& row : R::AsList(",
        "}(c.WithLocal(\"entry\", [row] { return row; }));",
        "auto tag = R::Tag(value);",
        "[value] { return R::Payload(value, 0); }",
        "item.menu = StatusMenu;",
        "item.shown = [](Ctx const& c) -> bool { return ",
        "item.loginItem = true;",
        // Its own picture instead of the application icon.
        "item.image = true;",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`:\n{ui}");
    }
    // The picture for a light and a dark taskbar, as icon resources 2 and 3.
    let script = std::fs::read_to_string(output.join("app/app.rc")).unwrap();
    assert!(
        script.contains("2 ICON \"status-light.ico\"\n3 ICON \"status-dark.ico\""),
        "{script}"
    );
    for name in ["status-light.ico", "status-dark.ico"] {
        let ico = std::fs::read(output.join("app").join(name)).unwrap();
        bern_target_api::icon::check_ico(&ico).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            u16::from_le_bytes([ico[4], ico[5]]),
            7,
            "{name} has seven sizes"
        );
    }
    let catalog = std::fs::read_to_string(output.join("app/app_catalog.cpp")).unwrap();
    for expected in [
        "{{\"name\", 0}, {\"day\", 1}}}",
        "{{\"n\", 0}, {\"size\", 1}}}",
        "{n, plural, =0 {no files} one {# file} other {# files}}",
        "Braces {stay}",
        "bern.date.weekday_long.1",
        "Monday",
    ] {
        assert!(catalog.contains(expected), "missing `{expected}`");
    }
    compile(&output);
}

#[test]
fn a_declared_ico_is_used_as_it_is() {
    let root = workspace();
    let (config, mut compiled) = showcase();
    let ico = root.join("target/bern-test/winui3-icon.ico");
    std::fs::create_dir_all(ico.parent().unwrap()).unwrap();
    // One 16-pixel bitmap image, as icon editors write the small sizes.
    let mut bytes = vec![0, 0, 1, 0, 1, 0, 16, 16, 0, 0, 1, 0, 32, 0];
    bytes.extend_from_slice(&40u32.to_le_bytes());
    bytes.extend_from_slice(&22u32.to_le_bytes());
    bytes.extend_from_slice(&[0; 40]);
    std::fs::write(&ico, &bytes).unwrap();
    // An absolute path stays itself when joined to the project directory.
    compiled
        .app
        .app
        .platform_icons
        .insert("windows".into(), ico.display().to_string());
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/winui3-icon"),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    let app_ico = files
        .iter()
        .find(|file| file.path == Path::new("app/app.ico"))
        .expect("the icon");
    assert_eq!(app_ico.contents, bytes);
    let _ = std::fs::remove_file(&ico);
}

/// Puts a copy of the showcase's name field in a row after it, its label
/// hidden.
fn add_field_in_row(app: &mut bern_ir::Application) {
    use bern_ir::{Element, Node, Prop};
    fn into(node: &mut Node) -> bool {
        match node {
            Node::Element(element) => {
                let field = element.children.iter().find_map(|child| match child {
                    Node::Element(child)
                        if child.kind == "TextInput" && child.id.as_deref() == Some("name") =>
                    {
                        Some(child.clone())
                    }
                    _ => None,
                });
                let Some(mut beside) = field else {
                    return element.children.iter_mut().any(into);
                };
                beside.id = Some("beside_name".into());
                beside.path = format!("{}.beside", beside.path);
                beside.props.insert(
                    "label_hidden".into(),
                    Prop::Keyword {
                        value: "true".into(),
                    },
                );
                element.children.push(Node::Element(Element {
                    kind: "Row".into(),
                    id: None,
                    path: format!("{}.row", element.path),
                    props: Default::default(),
                    template: None,
                    children: vec![Node::Element(beside)],
                    action: None,
                    source: element.source.clone(),
                    skeleton: None,
                }));
                true
            }
            Node::If(node) => {
                node.branches
                    .iter_mut()
                    .any(|(_, body)| body.iter_mut().any(into))
                    || node.otherwise.iter_mut().any(into)
            }
            _ => false,
        }
    }
    assert!(
        app.components
            .iter_mut()
            .any(|component| into(&mut component.body))
    );
}

#[test]
fn a_text_input_can_hide_its_label() {
    let (config, mut compiled) = showcase();
    add_field_in_row(&mut compiled.app);
    let root = workspace();
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/winui3-text-input"),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    let ui = files
        .iter()
        .find(|file| file.path.ends_with("app_ui.inl"))
        .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
        .unwrap();
    let field = |id: &str| {
        ui.lines()
            .find(|line| line.contains(&format!("B::TextInput(p, c, {{.id = \"{id}\"")))
            .unwrap_or_else(|| panic!("`{id}` in {ui}"))
            .to_string()
    };
    assert!(field("beside_name").contains(".labelHidden = true, .field = "));
    assert!(!field("name").contains(".labelHidden"));
}

const STAGE_PROTOCOL: &str = r#"
#[bern::protocol(namespace = "stage", version = 1)]
pub mod stage {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
    }

    #[commands]
    pub trait Commands {
        fn add(&mut self) -> Result<(), CommandError>;
    }
}
"#;

const STAGE_UI: &str = r#"
use bern::prelude::*;

style! {
    Button.stage {
        background: accent,
        corner: 10,
    }
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                Button(id: mini, label: tr! { "en" => "Add" }, variant: stage) => app.add()
            }
        }
    }
}
"#;

/// Content smaller than the window, written directly in it: a column, a
/// component's centered column and a stack, through a condition.
const PLACE_UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                if app.count > 1 {
                    Stack(align: bottom) {
                        Button(id: layer, label: tr! { "en" => "Layer" }) => app.add()
                    }
                } else if app.count > 0 {
                    centered(app: app)
                } else {
                    Column(gap: 12, padding: 24) {
                        Column(align: trailing) {
                            Text(content: tr! { "en" => "Inner" })
                        }
                        Button(id: add, label: tr! { "en" => "Add" }) => app.add()
                    }
                }
            }
        }
    }
}

#[component]
pub fn centered(app: stage::Client) -> impl View {
    ui! {
        Column(gap: 12, align: center) {
            Button(id: centered, label: tr! { "en" => "Centered" }) => app.add()
        }
    }
}
"#;

/// A column without `align` holding a centered column, a styled stack that
/// a condition may give a divider, and what fills across a column.
const FILL_UI: &str = r#"
use bern::prelude::*;

style! {
    Stack.card { background: fill.subtle, corner: 8 }
}

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open) {
                Column(gap: 12, padding: 24) {
                    Column(align: center) {
                        Text(content: tr! { "en" => "A longer title" })
                        Button(id: short, label: tr! { "en" => "Short" }) => app.add()
                    }
                    Stack(variant: card) {
                        Column(padding: 12) {
                            Text(content: tr! { "en" => "A card" })
                            if app.count > 0 {
                                Divider
                            }
                        }
                    }
                    Divider
                    Progress(value: app.count, total: 10, label: tr! { "en" => "Progress" })
                    Grid(min_width: 80) {
                        Text(content: tr! { "en" => "Cell" })
                    }
                    List {
                        Text(content: tr! { "en" => "Row" })
                    }
                    Row {
                        Text(content: tr! { "en" => "Left" })
                        Spacer
                    }
                    Stack {
                        Canvas(label: tr! { "en" => "Backdrop" }) {
                            Shape(kind: rect, fill: fill.subtle)
                        }
                        Text(content: tr! { "en" => "On a backdrop" })
                    }
                    Button(id: wide, label: tr! { "en" => "Wide" }, width: fill) => app.add()
                }
            }
        }
    }
}
"#;

/// A window that rests after three seconds and holds landscape, over a
/// picture where a resting mouse lets it rest after one.
const IDLE_UI: &str = r#"
use bern::prelude::*;

#[component]
pub fn app(app: stage::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stage" }, initial: open, idle_after: 3, landscape: true) {
                Button(id: picture, label: tr! { "en" => "Picture" }, idle_area: 1) {
                    Spacer
                } => app.add()
            }
        }
    }
}
"#;

/// A project whose only styled control is written directly in its window,
/// compiled from sources written under `dir`.
fn stage_project(dir: &Path, ui: &str) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let _ = std::fs::remove_dir_all(dir);
    for (package, source) in [
        ("stage-protocol", STAGE_PROTOCOL),
        ("stage-ui", ui),
        ("stage-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "stage"
bundle_id = "dev.bern.stage"
version = "0.1.0"
name = { "en" = "Stage" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "stage-protocol"
source = "stage-protocol/src/lib.rs"

[engine]
package = "stage-core"
type = "stage_core::Engine"

[ui]
package = "stage-ui"
sources = ["stage-ui/src/lib.rs"]
root = "app"

[targets.windows]
platform = "windows"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    (config, compiled)
}

/// A variant of a control written directly in a window, not in a
/// component, has its style defined as one in a component has.
#[test]
fn a_style_variant_in_a_window_is_defined() {
    let root = workspace();
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/winui3-stage-project"),
        STAGE_UI,
    );
    let problems = WinUi3Windows.check(&compiled.app, &windows_target(&config));
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    let output = root.join("target/bern-test/winui3-stage");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    for file in WinUi3Windows.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    let definition = "static B::StyleDef const S_buttonStage = ";
    let defined = ui
        .find(definition)
        .unwrap_or_else(|| panic!("missing `{definition}`:\n{ui}"));
    let used = ui
        .find("&S_buttonStage")
        .unwrap_or_else(|| panic!("the button does not use its style:\n{ui}"));
    assert!(defined < used, "{ui}");
    compile(&output);
}

/// Content smaller than the window starts at its top leading corner, as on
/// the other targets: a column spans the window's width and its buttons
/// keep their own (a plain button was stretched across it), and the
/// window's content, also through a condition or a
/// component, goes into the window's own parent, where a stack without a
/// size fills the window.
#[test]
fn content_in_a_window_starts_at_its_top_leading_corner() {
    let root = workspace();
    let (config, compiled) = stage_project(
        &root.join("target/bern-test/winui3-place-project"),
        PLACE_UI,
    );
    let problems = WinUi3Windows.check(&compiled.app, &windows_target(&config));
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    let output = root.join("target/bern-test/winui3-place");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let text = |name: &str| {
        files
            .iter()
            .find(|file| file.path.ends_with(name))
            .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
            .unwrap_or_else(|| panic!("no `{name}`"))
    };
    let windows = text("bern_ui_windows.inl");
    assert!(windows.contains("def.render(Parent::Window(content), ctx);"));
    assert!(windows.contains("ReplyMessage(0);"));
    assert!(windows.contains("case WM_ENTERSIZEMOVE:"));
    let toggle = windows
        .split_once("inline void ToggleFullscreen(")
        .expect("ToggleFullscreen in bern_ui_windows.inl")
        .1;
    let detach = toggle.find("win->window.SetTitleBar(nullptr);").unwrap();
    let collapse = toggle
        .find("win->titleBar.Visibility(xaml::Visibility::Collapsed);")
        .unwrap();
    let disable_title_bar = toggle
        .find("win->window.ExtendsContentIntoTitleBar(false);")
        .expect("disable extended title bar before entering FullScreen");
    assert!(detach < collapse && collapse < disable_title_bar);
    assert!(
        toggle.find("FinishInitialChrome(win.get());").unwrap()
            < toggle.find("ChangeFullscreen(win, false);").unwrap()
    );
    let enter_fullscreen = toggle
        .find("app.SetPresenter(AppWindowPresenterKind::FullScreen);")
        .expect("switch to FullScreen presenter");
    let leave_fullscreen = toggle
        .find("app.SetPresenter(AppWindowPresenterKind::Overlapped);")
        .expect("switch back to Overlapped presenter");
    let left = &toggle[leave_fullscreen..];
    assert!(
        left.find("win->fullscreen.Set(false);").unwrap()
            < left.find("WindowManager::RestoreTitleBar(*win);").unwrap()
    );
    assert!(
        left.find("if (!IsWindowVisible(hwnd)) placement.showCmd = SW_HIDE;")
            .unwrap()
            < left
                .find("SetWindowLongPtrW(hwnd, GWL_STYLE, frame)")
                .unwrap()
    );
    assert!(
        left.contains("(style & ~WS_OVERLAPPEDWINDOW) | (win->restoreStyle & WS_OVERLAPPEDWINDOW)")
    );
    assert!(left.contains("placement.flags &= ~WPF_RESTORETOMAXIMIZED;"));
    assert!(left.contains("placement.showCmd = SW_SHOWMINNOACTIVE;"));
    assert!(!left.contains("placement.flags |= WPF_RESTORETOMAXIMIZED;"));
    assert!(
        left.find("if (!SetWindowPlacement(hwnd, &placement))")
            .unwrap()
            < left
                .find("win->maximizeOnFullscreenRestore = maximizeOnRestore;")
                .unwrap()
    );
    assert!(windows.contains("visibility == 1 && maximizeOnFullscreenRestore"));
    let report = windows
        .split_once("inline void Win::Report()")
        .unwrap()
        .1
        .split_once("inline void Win::ScheduleReport()")
        .unwrap()
        .0;
    assert!(left.contains("bool const background = GetForegroundWindow() != hwnd;"));
    assert!(left.contains(
        "maximizeOnRestore = maximized && (!IsWindowVisible(hwnd) || IsIconic(hwnd) || background)"
    ));
    assert!(left.contains("else if (background) placement.showCmd = SW_SHOWNOACTIVATE;"));
    assert!(toggle.contains("SWP_NOACTIVATE | SWP_NOZORDER"));
    assert!(
        windows
            .contains("win->initialPlacement.emplace(width, height);\n    Mount(win, host, page);")
    );
    assert!(toggle.contains("ApplyInitialPlacement(win);\n    ChangeFullscreen(win, false);"));
    assert!(windows.contains(
        "if (firstFrame && win->closed) return win->id;\n    ApplyInitialPlacement(win);"
    ));
    let pending = left
        .find(
            "win->maximizeOnFullscreenRestore = std::exchange(win->fullscreenWasMaximized, false);",
        )
        .unwrap();
    let defer = left
        .find("if (returnMaximized) RestoreFullscreenPlacement(win);")
        .unwrap();
    assert!(pending < defer);
    let minimize = left.find("ShowWindow(hwnd, SW_SHOWMINNOACTIVE);").unwrap();
    let retry = left.find("wp.showCmd = SW_SHOWMINNOACTIVE;").unwrap();
    assert!(pending < minimize && minimize < retry && retry < defer);
    assert!(left[minimize..retry].contains("win->hwnd != hwnd"));
    assert!(left[minimize..retry].contains("IsWindowVisible(hwnd) && !IsIconic(hwnd)"));
    assert!(!left[..defer].contains("win->hasFullscreenNormalRect = false;"));
    assert!(toggle.contains("if (!pending && GetWindowPlacement(hwnd, &wp))"));
    assert!(report.contains("WindowManager::RestoreFullscreenPlacement(live);"));
    let resume = windows
        .split_once("inline void RestoreFullscreenPlacement(")
        .unwrap()
        .1
        .split_once("namespace StatusArea")
        .unwrap()
        .0;
    let focus = resume
        .find("IsIconic(hwnd) || GetForegroundWindow() != hwnd) return;")
        .unwrap();
    let maximize = resume.find("ShowWindow(hwnd, SW_MAXIMIZE);").unwrap();
    let restore = resume
        .find("wp.rcNormalPosition = win->fullscreenNormalRect;")
        .unwrap();
    assert!(focus < maximize && maximize < restore);
    assert!(resume[..maximize].contains("win->generation == generation"));
    assert!(resume[maximize..restore].contains("GetForegroundWindow() != hwnd"));
    let placed = resume
        .find("!SetWindowPlacement(hwnd, &wp) || !current()")
        .unwrap();
    assert!(
        placed
            < resume
                .find("win->hasFullscreenNormalRect = false;")
                .unwrap()
    );
    assert!(
        placed
            < resume
                .find("win->maximizeOnFullscreenRestore = false;")
                .unwrap()
    );
    let save = windows
        .split_once("check->save(ctx, [")
        .unwrap()
        .1
        .split_once("FinishClose(win, result);")
        .unwrap()
        .0;
    for check in [
        "generation = win->generation",
        "win->closed || win->hiddenReusable || win->generation != generation",
        "win->closeAfterSave != ticket",
        "stale_window",
        "stale_confirmation",
    ] {
        assert!(save.contains(check), "missing async save guard: {check}");
    }
    let edit = windows
        .split_once("inline bool Win::Write(")
        .unwrap()
        .1
        .split_once("Reactive::Batch")
        .unwrap()
        .0;
    assert!(edit.contains("if (!(CellOf(field).Peek() == value)) ++closeRevision;"));
    assert!(!edit.contains("closeAfterSave.reset()"));
    assert!(save.contains("revision = win->closeRevision"));
    assert!(save.contains("win->closeAfterSave != ticket || win->closeRevision != revision"));
    assert!(windows.contains("++win->closeRevision;\n    win->closeAfterSave.reset();"));
    assert!(windows.contains("if (win->closeAfterSave && *win->closeAfterSave)"));
    assert!(
        windows.contains("if (quitPending && quitPending->save == ticket) waiting = quitPending;")
    );
    let restore_after_leave = toggle[leave_fullscreen..]
        .find("WindowManager::RestoreTitleBar(*win);")
        .expect("restore title bar after returning to Overlapped");
    assert!(disable_title_bar < enter_fullscreen);
    assert!(restore_after_leave > 0);
    assert!(windows.contains("inline void RestoreTitleBar(Win& win)"));
    let closing = windows
        .split_once("inline void FinishClose(")
        .unwrap()
        .1
        .split_once("inline CloseResult RequestClose(")
        .unwrap()
        .0;
    let restore_first = closing.find("ChangeFullscreen(win, true);").unwrap();
    let allow = closing.find("win->allowClose = true;").unwrap();
    assert!(restore_first < allow && allow < closing.find("CanHideReusable(*win)").unwrap());
    let revision = closing
        .find("auto const revision = win->closeRevision;")
        .unwrap();
    let validate = closing
        .find("win->closeRevision != revision || win->pending.Peek().has_value()")
        .unwrap();
    assert!(revision < restore_first && restore_first < validate && validate < allow);
    assert!(windows.contains("if (win->closeAfterSave == ticket) win->closeAfterSave.reset();"));
    assert!(closing[..allow].contains("result.outcome = CloseResult::Rejected;"));
    assert_eq!(windows.matches("FinishClose(win, result);").count(), 3);
    for part in [
        "uint8_t size = fullscreen.Peek() ? 2",
        "win.changingFullscreen || win.fullscreen.Peek()",
        "if (facts.size == 2 && facts.visibility != 1)",
        "return f.visibility == 0 && f.size != 2;",
        "target.changingFullscreen = true;",
        "target.changingFullscreen = previous;",
        "if (!IsWindowVisible(hwnd)) placement.showCmd = SW_HIDE;",
        "IsWindowVisible(hwnd) && !IsIconic(hwnd)",
    ] {
        assert!(
            windows.contains(part),
            "missing fullscreen handling: {part}"
        );
    }
    let restore = windows
        .split_once("inline void RestoreTitleBar(Win& win) {")
        .expect("RestoreTitleBar in bern_ui_windows.inl")
        .1;
    let reveal_title_bar = restore
        .find("win.titleBar.UpdateLayout();")
        .expect("reveal and lay out a collapsed title bar before SetTitleBar");
    let reset_title_bar = restore
        .find("win.window.SetTitleBar(nullptr);")
        .expect("detach previous title bar before re-attaching");
    let reattach_title_bar = restore
        .find("win.window.SetTitleBar(win.titleBar);")
        .expect("re-attach title bar to restore caption drag region");
    let reapply_immersive = restore
        .find("ShowChrome(win, true);")
        .expect("re-apply immersive chrome after restoring title bar");
    assert!(reveal_title_bar < reset_title_bar);
    assert!(reset_title_bar < reattach_title_bar);
    assert!(reattach_title_bar < reapply_immersive);
    assert!(windows.contains("bar.ButtonBackgroundColor(transparent);"));
    assert!(windows.contains("bar.ButtonInactiveBackgroundColor(transparent);"));
    assert!(text("bern_base.cpp").contains("DCompositionBoostCompositorClock"));
    assert!(!text("bern_ui_motion.inl").contains("RenderingTime()"));
    assert!(!text("bern_ui_scene.inl").contains("RenderingTime()"));
    let widgets = text("bern_ui_widgets.inl");
    assert!(
        widgets.contains(
            "} else if (p.window && !props.width.Given() && !props.height.Given()) {\n        // Written directly in a window, a stack without a size fills it"
        ),
        "a stack in the window fills it"
    );
    // A column without `align` is a leading one; the window stretches its
    // content and leaves a button at its leading edge: before it is on
    // screen a button's alignment is still `Stretch`, so it is marked.
    assert!(widgets.contains(": xaml::HorizontalAlignment::Left;\n        children(Parent::Aligned(panel, h, std::nullopt), ctx);"));
    assert!(widgets.contains("        SetRole(button, L\"bern-fill-width\");\n    } else {\n        KeepWidth(button);\n    }"));
    let core = text("bern_ui_core.inl");
    for expected in [
        "bool stretching = crossH ? *crossH == xaml::HorizontalAlignment::Stretch : window;",
        "if (stretching && !across && RoleOf(Unwrapped(element)) == L\"bern-own-width\") framework.HorizontalAlignment(xaml::HorizontalAlignment::Left);",
    ] {
        assert!(core.contains(expected), "missing `{expected}`");
    }
    let ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    for expected in ["B::When(p, c, ", "B::Layers(p, c, {.align = \"bottom\"}, "] {
        assert!(ui.contains(expected), "missing `{expected}`:\n{ui}");
    }
    compile(&output);
}

#[test]
fn a_column_without_align_is_a_leading_one() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/winui3-fill-project"), FILL_UI);
    let problems = WinUi3Windows.check(&compiled.app, &windows_target(&config));
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    let output = root.join("target/bern-test/winui3-fill");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let text = |name: &str| {
        files
            .iter()
            .find(|file| file.path.ends_with(name))
            .map(|file| String::from_utf8_lossy(&file.contents).into_owned())
            .unwrap_or_else(|| panic!("no `{name}`"))
    };
    // Without `align` a column leaves its children at its leading edge,
    // with their own width; what fills across fills it, and content a
    // condition adds later makes its containers fill in turn.
    let widgets = text("bern_ui_widgets.inl");
    for expected in [
        ": xaml::HorizontalAlignment::Left;\n        children(Parent::Aligned(panel, h, std::nullopt), ctx);",
        // A stack with a backdrop fills across a column, not a row.
        "            if (!p.IsHorizontal()) {\n                auto role = std::wstring(RoleOf(layers));",
        "SetRole(layers, h ? L\"bern-layers-wh\" : L\"bern-layers-w\");",
        // A progress bar spans the column.
        "        auto panel = Stacked(label, bar);\n        SetRole(panel, L\"bern-fill-width\");",
        // A divider, a grid and a filling button already fill.
        "        line.Height(1);\n        SetRole(line, L\"bern-fill-width\");",
        "    SetRole(panel, L\"bern-fill-width\");",
        "        SetRole(button, L\"bern-fill-width\");",
    ] {
        assert!(widgets.contains(expected), "missing `{expected}`");
    }
    let structure = text("bern_ui_structure.inl");
    for expected in [
        "    SetRole(rows, L\"bern-fill-width\");\n    children(Parent::OfList(rows), ctx);",
        "    MarkFullWidth(holder);",
        "        SetRole(column, L\"bern-fill-width\");",
        "            SetRole(line, L\"bern-fill-width\");\n            line.ColumnSpacing(8);",
    ] {
        assert!(structure.contains(expected), "missing `{expected}`");
    }
    let core = text("bern_ui_core.inl");
    for expected in [
        "if (role == L\"bern-column\" && FullWidth(inner)) return true;",
        "else if (crossH && (across || !keepsH)) framework.HorizontalAlignment(across ? xaml::HorizontalAlignment::Stretch : *crossH);",
        "        if (panel && (across || down)) Refill(panel);",
        "        } else if (role == L\"bern-column\") {\n            if (across) element.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);",
    ] {
        assert!(core.contains(expected), "missing `{expected}`");
    }
    let ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    for expected in [
        "B::Stack(p, c, {.axis = \"column\", .gap = B::Len(12.0), .padding = B::Len(24.0)}, ",
        "B::Stack(p, c, {.axis = \"column\", .align = \"center\"}, ",
        "B::Divider(p, c);",
        "B::List(p, c, ",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`:\n{ui}");
    }
    compile(&output);
}

/// The picture is an idle area of its window; neither it nor `landscape`,
/// which a desktop window has nothing to do with, warns.
#[test]
fn an_idle_area_is_watched_by_its_window() {
    let root = workspace();
    let (config, compiled) =
        stage_project(&root.join("target/bern-test/winui3-idle-project"), IDLE_UI);
    let problems = WinUi3Windows.check(&compiled.app, &windows_target(&config));
    assert!(problems.is_empty(), "{problems:?}");
    let output = root.join("target/bern-test/winui3-idle");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    for file in WinUi3Windows.generate(&compiled.app, &context).unwrap() {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    for expected in [
        "B::Decorate(p, c, {.idleArea = 1.0}, ",
        "w.idleAfter = 3.0;",
    ] {
        assert!(ui.contains(expected), "missing `{expected}`:\n{ui}");
    }
    compile(&output);
}

#[test]
fn ruby_metadata_reaches_the_ordinary_text_runtime() {
    let root = workspace();
    let target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let ui = STAGE_UI.replace(
        "Button(id: mini, label: tr! { \"en\" => \"Add\" }, variant: stage) => app.add()",
        r#"Text(content: tr! { "en" => "字𠮷文" }, ruby: "[[1,2,\"よし\"]]")"#,
    );
    let (config, compiled) = stage_project(&target.join("bern-test/winui3-ruby-project"), &ui);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: target.join("bern-test/winui3-ruby"),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    let generated = files
        .iter()
        .map(|file| String::from_utf8_lossy(&file.contents))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        generated.contains(".ruby = [](Ctx const& c) { return R::Plain("),
        "missing ruby getter"
    );
    assert!(generated.contains("よし"), "missing ruby metadata");
}

/// Reset is an opt-in mount/key watcher, not an unconditional path clear.
#[test]
fn navigation_reset_is_generated_only_when_requested() {
    use bern_ir::{Binding, Expr, ExprKind, Node, Prop};
    use bern_protocol::{Type, Value};
    let mut app = showcase().1.app;
    let mut navigation = None;
    app.walk(&mut |node, _| {
        if let Node::Element(element) = node
            && element.kind == "Navigation"
        {
            navigation = Some(element.clone());
        }
    });
    let mut navigation = navigation.expect("showcase has typed navigation");
    let (session, field, ty) = app
        .sessions
        .iter()
        .find_map(|session| {
            session
                .fields
                .iter()
                .enumerate()
                .find_map(|(index, field)| {
                    matches!(field.ty, Type::Int | Type::Text | Type::Enum { .. })
                        .then(|| (session.name.clone(), index, field.ty.clone()))
                })
        })
        .expect("showcase has a key-valued session field");
    navigation.id = Some("reset_probe".into());
    // Keep the path's real session and route type while isolating this control.
    navigation.children.clear();
    app.components[0].body = Node::Element(navigation.clone());
    let plain = bern_backend_winui3::Generator::new(&app).interface();
    let start = plain
        .find("B::Navigation(p, c")
        .expect("navigation is generated");
    assert!(!plain[..start].contains("B::Watch(p, c"));
    for (ty, kind) in [
        (
            Type::Int,
            ExprKind::Literal {
                value: Value::Int(874_125),
            },
        ),
        (
            Type::Text,
            ExprKind::Literal {
                value: Value::Text("reset-key-probe".into()),
            },
        ),
        (
            Type::Enum {
                name: "Page".into(),
            },
            ExprKind::Variant {
                variant: 0,
                fields: vec![],
            },
        ),
        (
            ty,
            ExprKind::Binding {
                binding: Binding::Session {
                    session,
                    field,
                    path: vec![],
                },
            },
        ),
    ] {
        navigation.props.insert(
            "reset".into(),
            Prop::Expr {
                expr: Expr { ty, kind },
            },
        );
        app.components[0].body = Node::Element(navigation.clone());
        let code = bern_backend_winui3::Generator::new(&app).interface();
        let watch = code
            .find("B::Watch(p, c")
            .expect("reset uses mount/change state");
        let navigation = code[watch..].find("B::Navigation(p, c").unwrap() + watch;
        assert!(
            watch < navigation,
            "the old destination must not be built first"
        );
        assert!(code[watch..navigation].contains("c.Write("));
    }
}

/// Exercise the actual scope/cell/Watch implementation without a XAML
/// window. Only its context and value carriers are replaced by test data.
#[cfg(not(windows))]
#[test]
fn navigation_reset_watch_obeys_mount_key_and_unmount() {
    let base = include_str!("../templates/cpp/bern_base.h");
    let implementation = include_str!("../templates/cpp/bern_base.cpp");
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");
    let declarations = base
        .split_once("struct Effect;")
        .unwrap()
        .1
        .split_once("/// A counter cell")
        .unwrap()
        .0;
    let definitions = implementation.split_once("void Scope::OnDispose").unwrap().1
        .split_once("// ---------------------------------------------------------------------------\n// Text").unwrap().0;
    let watcher = scene.split_once("struct WatchProps {").unwrap().1
        .split_once("// ---------------------------------------------------------------------------\n// Control groups").unwrap().0;
    let code = format!(
        r#"
#include <algorithm>
#include <cassert>
#include <cstdint>
#include <functional>
#include <memory>
#include <optional>
#include <string>
#include <variant>
#include <vector>
void ReportCurrent(char const*) {{ throw; }}
struct Effect;
{declarations}
void Scope::OnDispose{definitions}
enum class Root {{ First, Second }};
using Value = std::variant<int, std::string, Root>;
struct Parent {{}};
struct Ctx {{ Cell<Value> key; Cell<std::vector<int>> path; }};
using Get = std::function<Value(Ctx const&)>;
using Act = std::function<void(Ctx const&)>;
struct WatchProps {{{watcher}
int main() {{
    for (Value key : {{Value(0), Value(std::string("root")), Value(Root::First)}}) {{
        Ctx ctx{{Cell<Value>(key), Cell<std::vector<int>>({{1}})}};
        int clears = 0;
        auto mount = [&] {{
            auto scope = std::make_unique<Scope>();
            scope->Run([&] {{
                Watch(Parent{{}}, ctx, {{
                    .value = [](Ctx const& c) {{ return c.key.Get(); }},
                    .action = [&](Ctx const& c) {{
                        // A read made while clearing must not subscribe to path.
                        (void)c.path.Get();
                        auto path = c.path;
                        path.Set({{}});
                        ++clears;
                    }}
                }});
            }});
            return scope;
        }};
        auto scope = mount();
        assert(ctx.path.Peek().empty() && clears == 1);
        ctx.path.Set({{2}});
        ctx.key.Set(key);
        assert(ctx.path.Peek() == std::vector<int>{{2}} && clears == 1);
        ctx.key.Set(99);
        assert(ctx.path.Peek().empty() && clears == 2);
        ctx.path.Set({{3}});
        ctx.key.Set(key);
        assert(ctx.path.Peek().empty() && clears == 3);
        scope->Dispose();
        ctx.path.Set({{4}});
        ctx.key.Set(99);
        assert(ctx.path.Peek() == std::vector<int>{{4}} && clears == 3);
        scope = mount();
        assert(ctx.path.Peek().empty() && clears == 4);
    }}
}}
"#
    );
    let dir = std::env::temp_dir().join(format!(
        "bern-navigation-reset-winui3-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("reset.cpp");
    let binary = dir.join("reset");
    std::fs::write(&source, code).unwrap();
    let compiled = std::process::Command::new("c++")
        .arg("-std=c++20")
        .arg(&source)
        .arg("-o")
        .arg(&binary)
        .output()
        .expect("C++ compiler is required for the reactive runtime test");
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let result = std::process::Command::new(binary).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn utility_overlay_window_and_color_picker_compile() {
    let protocol = r#"
#[bern::protocol(namespace = "palette", version = 1)]
pub mod palette {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub color: i64,
    }

    #[commands]
    pub trait Commands {
        fn set_color(&mut self, color: i64) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use util_protocol::palette;

#[bern::session]
pub struct Draft {
    pub picked: f64,
}

#[component]
pub fn tool_view(app: palette::Client, #[session] draft: Draft) -> impl View {
    ui! {
        Column(gap: 8) {
            ColorPicker(id: controlled, label: tr! { "en" => "Color" }, current: app.color) => app.set_color(app.color)
            ColorPicker(id: draft_float, label: tr! { "en" => "Draft Float" }, value: draft.picked)
            ColorPicker(id: hidden, label: tr! { "en" => "Hidden" }, label_hidden: true, value: draft.picked)
        }
    }
}

#[component]
pub fn app(app: palette::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Text(content: tr! { "en" => "Hello" })
            }
            Window(id: tool, title: tr! { "en" => "Tool" }, initial: closed, role: utility, overlay: "lyrics", width: 280, height: 320) {
                tool_view(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-utility-color-src");
    let output = root.join("target/bern-test/winui3-utility-color");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
    for (package, source) in [
        ("util-protocol", protocol),
        ("util-ui", ui),
        ("util-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"util\"\nbundle_id = \"dev.bern.util\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Util\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"util-protocol\"\nsource = \"util-protocol/src/lib.rs\"\n[engine]\npackage = \"util-core\"\ntype = \"util_core::Engine\"\n[ui]\npackage = \"util-ui\"\nsources = [\"util-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = windows_target(&config);
    let problems = WinUi3Windows.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    assert!(generated.contains("B::ColorPicker("), "{generated}");
    assert!(generated.contains("w.utility = true;"), "{generated}");
    assert!(generated.contains("w.overlay = \"lyrics\";"), "{generated}");
    let widgets = std::fs::read_to_string(output.join("app/runtime/bern_ui_widgets.inl")).unwrap();
    assert!(
        widgets.contains("flyout.ShouldConstrainToRootBounds(false);"),
        "ColorPicker flyout should render unconstrained"
    );
    let windows = std::fs::read_to_string(output.join("app/runtime/bern_ui_windows.inl")).unwrap();
    assert!(
        windows.contains("ClampBelowOverlay(") && windows.contains("bern_overlay_window("),
        "anchored utility windows should keep below their overlay"
    );
    compile(&output);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn menu_checked_popover_shape_opacity_saturation_color_and_sidebar_collapsed_generate() {
    let protocol = r#"
#[bern::protocol(namespace = "controls", version = 1)]
pub mod controls {
    use bern::prelude::*;

    #[value]
    pub enum Section {
        #[label(tr! { "en" => "Home" })]
        Home,
        #[label(tr! { "en" => "Library" })]
        Library,
    }

    #[state]
    pub struct State {
        pub active: bool,
        pub amount: f64,
    }

    #[commands]
    pub trait Commands {
        fn toggle(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use controls_protocol::controls::{self, Section};

#[bern::session]
pub struct Draft {
    pub tab: Section,
    pub collapsed: bool,
    pub picture: MediaSource,
}

#[component]
pub fn main_view(app: controls::Client, #[session] draft: Draft) -> impl View {
    ui! {
        SplitView {
            Sidebar(selection: draft.tab, collapsed: draft.collapsed) {
                SidebarItem(value: Section::Home, label: tr! { "en" => "Home" })
                SidebarItem(value: Section::Library, label: tr! { "en" => "Library" })
            }
            Detail {
                Column(opacity: app.amount, animate: smooth, tint: status.warning) {
                    Menu(id: sort, label: tr! { "en" => "Sort" }) {
                        MenuItem(id: opt, label: tr! { "en" => "Active" }, checked: app.active) => app.toggle()
                    }
                    PopoverButton(id: pop, label: tr! { "en" => "Filter" }, icon: "slider.horizontal.3", shape: capsule, height: 32) {
                        Text(content: tr! { "en" => "Filter body" })
                    }
                    Label(title: tr! { "en" => "OK" }, icon: "checkmark.circle.fill", color: status.success)
                    IconButton(id: fav, icon: "heart.fill", label: tr! { "en" => "Like" }, color: status.error) => app.toggle()
                    Button(id: visit, label: tr! { "en" => "Visit" }, cursor: pointer) => app.toggle()
                    Image(source: draft.picture, width: 120, height: 80, saturation: app.amount, animate: smooth)
                    Marquee(duration: 5, opacity: 0.6) {
                        Text(content: tr! { "en" => "Banner" })
                    }
                }
                DetailFooter {
                    Text(content: tr! { "en" => "Now playing" })
                }
            }
        }
    }
}

#[component]
pub fn app(app: controls::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                main_view(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-controls-sidebar-src");
    let output = root.join("target/bern-test/winui3-controls-sidebar");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
    for (package, source) in [
        ("controls-protocol", protocol),
        ("controls-ui", ui),
        ("controls-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"controls\"\nbundle_id = \"dev.bern.controls\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Controls\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"controls-protocol\"\nsource = \"controls-protocol/src/lib.rs\"\n[engine]\npackage = \"controls-core\"\ntype = \"controls_core::Engine\"\n[ui]\npackage = \"controls-ui\"\nsources = [\"controls-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = windows_target(&config);
    let problems = WinUi3Windows.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    for expected in [
        ".collapsed = Field{",
        ".opacity = B::Len(Get(",
        ".opacityMotion = &M_smooth",
        ".checked = [](Ctx const& c)",
        ".shape = B::ControlShape{.capsule = true, .height = B::Len(32.0)}",
        ".color = \"status.success\"",
        ".color = \"status.error\"",
        ".cursor = \"pointer\"",
        ".saturation = B::Len(Get(",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
    assert_eq!(
        generated.matches("B::Decorate(").count(),
        1,
        "Marquee owns its opacity and must not be wrapped in Decorate.opacity:\n{generated}"
    );
    compile(&output);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn title_bar_rows_and_overlay_headers_align_with_caption_buttons() {
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");
    let structure = include_str!("../templates/cpp/bern_ui_structure.inl");
    for (src, part) in [
        (widgets, "overlayPage->inTitleBar = true;"),
        (widgets, "bar.Height(CaptionHeight(win));"),
        (widgets, "bar.Margin(xaml::Thickness{0, 0, inset, 0});"),
        (widgets, "button.Width(kTitleBarButtonWidth);"),
        (features, "inner.inTitleBar = false;"),
        (features, "button.Width(kTitleBarButtonWidth);"),
        (scene, "auto row = MakeFlex(true, ctx.inTitleBar ? 0 : 2);"),
        (scene, "modalCtx.inTitleBar = false;"),
        (structure, "bool titleBar = page && page->inTitleBar;"),
    ] {
        assert!(src.contains(part), "missing `{part}`");
    }
}

#[test]
fn shadowed_trailing_window_buttons_keep_title_bar_row_and_shadow_masks() {
    let protocol = r#"
#[bern::protocol(namespace = "caption_shadow", version = 1)]
pub mod caption_shadow {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub title: String,
    }

    #[commands]
    pub trait Commands {}
}
"#;
    let ui = r#"
use bern::prelude::*;
use caption_shadow_protocol::caption_shadow;

style! {
    Stack.ambient { shadow: shadow(10, y: 2, opacity: 0.45) }
    Stack.key { shadow: shadow(3.5, y: 0.8, opacity: 0.9) }
}

#[component]
pub fn main_view(app: caption_shadow::Client) -> impl View {
    ui! {
        Row(align: top) {
            Spacer
            Stack(variant: ambient) {
                Stack(variant: key) {
                    WindowButtons(edge: trailing)
                }
            }
        }
    }
}

#[component]
pub fn app(app: caption_shadow::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                main_view(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-window-buttons-shadow-src");
    let output = root.join("target/bern-test/winui3-window-buttons-shadow");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
    for (package, source) in [
        ("caption-shadow-protocol", protocol),
        ("caption-shadow-ui", ui),
        ("caption-shadow-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"caption_shadow\"\nbundle_id = \"dev.bern.captionshadow\"\nversion = \"0.1.0\"\nname = { \"en\" = \"CaptionShadow\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"caption-shadow-protocol\"\nsource = \"caption-shadow-protocol/src/lib.rs\"\n[engine]\npackage = \"caption-shadow-core\"\ntype = \"caption_shadow_core::Engine\"\n[ui]\npackage = \"caption-shadow-ui\"\nsources = [\"caption-shadow-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = windows_target(&config);
    let problems = WinUi3Windows.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &file.contents).unwrap();
    }
    let generated = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    assert!(
        generated.contains(".titleBar = true"),
        "expected Row wrapping shadowed WindowButtons to set titleBar = true:\n{generated}"
    );
    assert!(
        generated.contains("B::WindowButtons(p, c);"),
        "expected B::WindowButtons call:\n{generated}"
    );
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let drawing = include_str!("../templates/cpp/bern_ui_drawing.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    for (src, part) in [
        (widgets, "SetRole(glyphs, L\"bern-shadow-mask\")"),
        (widgets, "L\"\\uE921\""),
        (widgets, "L\"\\uE922\""),
        (widgets, "L\"\\uE923\""),
        (widgets, "L\"\\uE8BB\""),
        (widgets, "win->maximized.Get()"),
        (drawing, "RoleOf(element) == L\"bern-shadow-mask\""),
        (
            windows,
            "if (maximized.Peek() != zoomed) maximized.Set(zoomed);",
        ),
    ] {
        assert!(src.contains(part), "missing `{part}`");
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
}

#[test]
fn idle_cursor_uses_native_cursor_shield_and_disables_decorative_sprite_hit_testing() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let structure = include_str!("../templates/cpp/bern_ui_structure.inl");
    let drawing = include_str!("../templates/cpp/bern_ui_drawing.inl");
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");
    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    for (src, part) in [
        (core, "HWND cursorShield = nullptr;"),
        (core, "POINT cursorShieldOrigin{};"),
        (
            windows,
            "inline wchar_t const* const kCursorShieldClass = L\"BernCursorShield\";",
        ),
        (windows, "inline LRESULT CALLBACK CursorShieldProc("),
        (windows, "SetCursor(nullptr);"),
        (
            windows,
            "WS_EX_LAYERED | WS_EX_NOREDIRECTIONBITMAP | WS_EX_NOACTIVATE",
        ),
        (windows, "DestroyWindow(win->cursorShield);"),
        (structure, "sprite.IsHitTestVisible(false);"),
        (drawing, "cast.sprite.IsHitTestVisible(false);"),
        (scene, "sprite.IsHitTestVisible(false);"),
        (motion, "sprite.IsHitTestVisible(false);"),
        (motion, "glow->sprite.IsHitTestVisible(false);"),
    ] {
        assert!(src.contains(part), "missing `{part}`");
    }
}

#[test]
fn idle_enabled_ignores_unchanged_reactive_recomputations() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    for part in [
        "auto initialized = std::make_shared<bool>(false);",
        "if (*initialized && *on == now) return 0;",
        "*initialized = true;",
    ] {
        assert!(windows.contains(part), "missing `{part}`");
    }
}

#[test]
fn title_bar_passthrough_stays_within_top_covering_layer_and_clear_of_caption_buttons() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    for (src, part) in [
        (core, "struct CoveringLayer"),
        (core, "winrt::weak_ref<xaml::UIElement> root;"),
        (
            widgets,
            "win->coverings.push_back(Win::CoveringLayer{token, ctx.appearance, winrt::make_weak(xaml::UIElement(layers))});",
        ),
        (
            windows,
            "inline xaml::UIElement TopCoveringRoot(Win const& win)",
        ),
        (
            windows,
            "if (auto control = node.try_as<controls::Control>(); control && !control.IsEnabled()) return;",
        ),
        (
            windows,
            "int32_t maxXPx = (std::max)(leftInsetPx, clientWidthPx - rightInsetPx);",
        ),
        (
            windows,
            "int32_t maxYPx = static_cast<int32_t>(std::ceil(barH * scale));",
        ),
        (windows, "if (auto top = TopCoveringRoot(win)) walk(top);"),
    ] {
        assert!(src.contains(part), "missing `{part}`");
    }
}

#[test]
fn maximized_fullscreen_toggle_suppresses_intermediate_normal_rect() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    for (src, part) in [
        (
            core,
            "enum class FullscreenTransition { None, EnteringFromMaximized, LeavingToMaximized };",
        ),
        (windows, "if (message == WM_WINDOWPOSCHANGING && lparam)"),
        (windows, "DWMWA_TRANSITIONS_FORCEDISABLED"),
        (windows, "DwmFlush();"),
        (windows, "wp.rcNormalPosition = win->fullscreenNormalRect;"),
        (windows, "wp.showCmd = SW_SHOWMAXIMIZED;"),
    ] {
        assert!(src.contains(part), "missing `{part}`");
    }
}

#[test]
fn nav_link_marks_fill_width_so_columns_keep_it_stretched() {
    let structure = include_str!("../templates/cpp/bern_ui_structure.inl");
    let start = structure
        .find("inline void NavLink(")
        .expect("missing WinUI 3 NavLink implementation");
    let body = &structure[start..];
    let end = body
        .find("\n/// A tab of `Tabs`.")
        .expect("missing end of NavLink implementation");
    let nav_link = &body[..end];
    assert!(
        nav_link.contains("SetRole(button, L\"bern-fill-width\");"),
        "NavLink must mark bern-fill-width:\n{nav_link}"
    );
}

#[test]
fn refill_stretches_dynamic_filling_children_inside_frame_and_wrap_containers() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");
    for (src, part) in [
        (core, "} else if (role == L\"bern-frame\") {"),
        (core, "} else if (role == L\"bern-wrap\") {"),
        (
            scene,
            "controls::Grid space;\n    SetRole(space, L\"bern-frame\");",
        ),
        (
            scene,
            "controls::Grid content;\n    SetRole(content, L\"bern-frame\");",
        ),
    ] {
        assert!(src.contains(part), "missing `{part}`");
    }
}

#[test]
fn stack_content_shadow_stays_in_root_region_and_behind_conditional_children() {
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    for part in [
        "auto root = RootRegion(layers);",
        "root->items.insert(root->items.begin(), Region::Entry{cast->host});",
        "layers.Children().InsertAt(0, cast->host);",
        "if (*disposed) cast->Detach();",
        "if (!grid || !grid.IsLoaded()) cast->Detach();",
    ] {
        assert!(widgets.contains(part), "missing `{part}`");
    }
}

#[test]
fn stack_hover_replaces_single_background_and_clears_when_disabled() {
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let start = widgets
        .find("if (hasHover || hasTransform || outerShadow) {")
        .expect("Stack hover style branch");
    let end = widgets[start..]
        .find("// Its texts, icons, pictures and shapes cast the shadow")
        .map(|offset| start + offset)
        .expect("end of Stack hover style branch");
    let block = &widgets[start..end];
    assert!(
        block.contains("grid.Background(brushFor(grid, *hoverBg));"),
        "Stack hover must replace the single Grid background:\n{block}"
    );
    assert!(
        block.contains("grid.Background(brushFor(grid, *baseBg));"),
        "Stack hover must restore base background when unhovered:\n{block}"
    );
    assert!(
        block.contains("layers.ActualThemeChanged([syncHover]"),
        "Stack hover must refresh brushes on theme change:\n{block}"
    );
    assert!(
        !block.contains("controls::Border hover;"),
        "Stack hover must not stack a separate Border over base.background:\n{block}"
    );
    let enable_start = widgets[end..]
        .find("if (auto isEnabled = Enabled(ctx, props.enabled))")
        .map(|offset| end + offset)
        .expect("Layers enabled reactive block");
    let enable_end = widgets[enable_start..]
        .find("Place(p, placed);")
        .map(|offset| enable_start + offset)
        .expect("end of Layers enabled reactive block");
    let enable_block = &widgets[enable_start..enable_end];
    assert!(
        enable_block.contains("if (!enabled && hoverState) hoverState->hover = false;")
            && enable_block.contains("if (syncHover) syncHover();"),
        "disabling a Stack must clear and repaint hover state:\n{enable_block}"
    );
}

#[test]
fn selection_container_roles_avoid_shared_system_brush_keys() {
    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    let role_start = motion
        .find("inline wchar_t const* RoleKey(std::string_view role) {")
        .expect("RoleKey definition");
    let role_end = motion[role_start..]
        .find("inline std::optional<std::pair<uint32_t, uint32_t>> RoleFallback(")
        .map(|offset| role_start + offset)
        .expect("end of RoleKey");
    let role_key = &motion[role_start..role_end];
    let fallback_start = motion
        .find("inline std::optional<std::pair<uint32_t, uint32_t>> RoleFallback(")
        .expect("RoleFallback definition");
    let fallback_end = motion[fallback_start..]
        .find("inline winrt::Windows::UI::Color Rgb(")
        .map(|offset| fallback_start + offset)
        .expect("end of RoleFallback");
    let fallback_fn = &motion[fallback_start..fallback_end];
    let system_start = motion
        .find("inline std::optional<winrt::Windows::UI::Color> SystemRoleColor(")
        .expect("SystemRoleColor definition");
    let system_end = motion[system_start..]
        .find("/// A theme dictionary entry for a lightweight styling resource.")
        .map(|offset| system_start + offset)
        .expect("end of SystemRoleColor");
    let system_fn = &motion[system_start..system_end];
    for role in [
        "selection.container",
        "selection.on_container",
        "selection.container.hover",
    ] {
        assert!(
            !role_key.contains(&format!("\"{role}\"")),
            "{role} must not reuse a shared system brush key:\n{role_key}"
        );
        assert!(
            fallback_fn.contains(&format!("\"{role}\"")),
            "RoleFallback missing `{role}`:\n{fallback_fn}"
        );
        assert!(
            system_fn.contains(&format!("\"{role}\"")),
            "SystemRoleColor missing `{role}`:\n{system_fn}"
        );
    }
}

#[test]
fn shadowed_icons_composite_atomically_and_button_shadows_start_settled() {
    let pch = include_str!("../templates/cpp/bern_pch.h");
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let drawing = include_str!("../templates/cpp/bern_ui_drawing.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");

    for (src, part) in [
        (pch, "#include <dwrite.h>"),
        (pch, "#pragma comment(lib, \"dwrite.lib\")"),
        (core, "std::vector<std::array<double, 3>> shadows;"),
        (core, "std::shared_ptr<B::Paint const> foreground;"),
        (drawing, "struct ShadowedIconState"),
        (drawing, "BuildSvgPathGeometry("),
        (drawing, "SetRole(state->root, L\"bern-self-shadowed\");"),
        (
            drawing,
            "if (element && RoleOf(element) == L\"bern-self-shadowed\") return;",
        ),
        (
            drawing,
            "namespace Icons {\ninline xaml::FrameworkElement Shadowed(",
        ),
        (
            widgets,
            "LayerSet(shown, \"state\", 0, 0, 1, 1, targetOpacity);",
        ),
        (widgets, "wrapper.Unloaded([cast, disposed]"),
        (widgets, "childCtx.shadows.push_back(*style->base.shadow);"),
        (
            widgets,
            "xaml::UIElement wrapper = (ownSelfShadow && selfShadowedIcon)",
        ),
        (
            features,
            "inner.shadows.clear();\n    inner.foreground.reset();",
        ),
        (
            features,
            "Icons::Shadowed(ctx, props.icon, size, ctx.shadows,",
        ),
        (
            scene,
            "modalCtx.shadows.clear();\n    modalCtx.foreground.reset();",
        ),
    ] {
        assert!(src.contains(part), "missing `{part}`");
    }
}

#[test]
fn image_placeholder_preblur_lazy_row_and_priority_generate_and_wire_runtime() {
    use bern_ir::{Binding, Expr, ExprKind, Node, Prop, Template};
    use bern_protocol::{FieldDef, RecordDef, Type, Value};

    let root = workspace();
    let config = bern_compiler::config::load(&root.join("examples/hello/Bern.toml")).unwrap();
    let mut app = bern_compiler::compile(&config).unwrap().app;
    let item_ty = Type::Record {
        name: "Item".into(),
    };
    app.sessions.push(bern_ir::SessionDef {
        name: "view".into(),
        fields: vec![bern_ir::SessionFieldDef {
            name: "items".into(),
            ty: Type::list(item_ty.clone()),
            initial: Value::List(vec![]),
        }],
    });
    app.types.records.push(RecordDef {
        name: "Item".into(),
        fields: vec![FieldDef {
            name: "id".into(),
            ty: Type::Int,
            doc: String::new(),
            content: false,
        }],
    });
    app.resources.push(bern_ir::ResourceDef {
        name: "images/poster.png".into(),
        declared: bern_ir::SourceLocation {
            file: "generate.rs".into(),
            line: 1,
            column: 1,
        },
        picture: None,
    });
    let placeholder_skel = node(
        "Skeleton",
        vec![("width", number(120.0)), ("height", number(120.0))],
        vec![],
    );
    let image_with_placeholder = node(
        "Image",
        vec![
            (
                "source",
                Prop::Resource {
                    name: "images/poster.png".into(),
                },
            ),
            ("width", number(120.0)),
            ("height", number(120.0)),
        ],
        vec![placeholder_skel],
    );
    let preblurred = node(
        "Image",
        vec![
            (
                "source",
                Prop::Resource {
                    name: "images/poster.png".into(),
                },
            ),
            ("blur", number(24.0)),
        ],
        vec![],
    );
    let mut for_each = node(
        "ForEach",
        vec![],
        vec![node("Text", vec![("content", words("row"))], vec![])],
    );
    if let Node::Element(ref mut el) = for_each {
        el.props.insert(
            "items".into(),
            Prop::Expr {
                expr: Expr {
                    ty: Type::list(item_ty.clone()),
                    kind: ExprKind::Binding {
                        binding: Binding::Session {
                            session: "view".into(),
                            field: 0,
                            path: vec![],
                        },
                    },
                },
            },
        );
        el.props.insert(
            "key".into(),
            Prop::Key {
                field: 0,
                name: "id".into(),
            },
        );
        el.template = Some(Template {
            var: "item".into(),
            ty: item_ty,
        });
    }
    let lazy_row = node(
        "Row",
        vec![("lazy", word("true")), ("gap", number(12.0))],
        vec![for_each],
    );
    app.windows.windows[0].sessions.push("view".into());
    app.windows.windows[0].content = node(
        "Column",
        vec![],
        vec![image_with_placeholder, preblurred, lazy_row],
    );
    let ui = bern_backend_winui3::Generator::new(&app).interface();
    assert!(!ui.contains("unsupported"), "{ui}");
    assert!(
        ui.contains("B::Image(p, c, {.source = \"images/poster.png\", .width = B::Len(120.0), .height = B::Len(120.0)}, [](Parent const& p, Ctx const& c) {"),
        "{ui}"
    );
    assert!(
        ui.contains("B::Skeleton(p, c, {.width = B::Len(120.0), .height = B::Len(120.0)"),
        "{ui}"
    );
    assert!(
        ui.contains("B::Image(p, c, {.source = \"images/poster.png\", .covers = true, .decodeMax = 67.0, .blur = 24.0});"),
        "{ui}"
    );
    assert!(!ui.contains("B::Decorate(p, c, {.blur ="), "{ui}");
    assert!(
        ui.contains("B::LazyRow(p, c, {.gap = B::Len(12.0)}, {.items = "),
        "{ui}"
    );

    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    let pictures = include_str!("../templates/cpp/bern_pictures.h");
    for (src, needle) in [
        (widgets, "Build placeholder = nullptr;"),
        (widgets, "double blur = 0.0;"),
        (widgets, "bool fadeIn = false;"),
        (widgets, "FadeInVisual(next);"),
        (widgets, "BoxBlurBitmap(bitmap, shown);"),
        (widgets, "props.blur >= 4.0"),
        (widgets, "PlaceholderScopeHolder"),
        (widgets, "HasPresentedPicture(frame)"),
        (widgets, "SetPresentedPicture(frame, true)"),
        (widgets, "ClearPictureFrame(frame)"),
        (widgets, "Priority::High"),
        (features, "struct LazyRowPanel"),
        (features, "inline void LazyRow("),
        (features, "viewer.HorizontalOffset()"),
        (features, "viewer.ViewportWidth()"),
        (pictures, "enum class Priority : uint8_t"),
        (pictures, "Low = 0,"),
        (pictures, "Normal = 1,"),
        (pictures, "High = 2,"),
        (pictures, "PromoteGateWaitersLocked"),
    ] {
        assert!(src.contains(needle), "missing `{needle}`");
    }
}

#[test]
fn menu_bar_generates_native_winui_and_islands_menu_bar() {
    let dir = workspace().join("target/bern-test/winui3-menu-bar");
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "menus", version = 1)]
pub mod menus {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
        pub active: bool,
        pub open_key: String,
    }

    #[commands]
    pub trait Commands {
        fn bump(&mut self) -> Result<(), CommandError>;
        fn toggle(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn app(app: menus::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Menus" }, initial: open) {
                Column {
                    if window.menu_bar {
                        Text(content: tr! { "en" => "Native menu bar" })
                    }
                }
            }
            MenuBar {
                CommandMenu(role: file) {
                    CommandItem(id: bump, label: tr! { "en" => "Bump" }, shortcut: app.open_key, enabled: app.count < 10) => app.bump()
                }
                CommandMenu(label: tr! { "en" => "Tools" }) {
                    CommandItem(id: toggle, label: tr! { "en" => "Active" }, checked: app.active, shortcut: "cmd+t") => app.toggle()
                    Divider
                    CommandMenu(label: tr! { "en" => "More" }) {
                        if app.active {
                            CommandItem(id: extra, label: tr! { "en" => "Extra" }) => app.bump()
                        }
                    }
                }
                CommandMenu(role: about) {
                    CommandItem(id: about, label: tr! { "en" => "About" }) => windows.main.open()
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("menus-protocol", protocol),
        ("menus-ui", ui),
        ("menus-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "menus"
bundle_id = "dev.bern.menus"
version = "0.1.0"
name = { "en" = "Menus" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "menus-protocol"
source = "menus-protocol/src/lib.rs"

[engine]
package = "menus-core"
type = "menus_core::Engine"

[ui]
package = "menus-ui"
sources = ["menus-ui/src/lib.rs"]
root = "app"

[targets.windows]
platform = "windows"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let app = compiled.app.on_platform("windows");
    let generated = bern_backend_winui3::Generator::new(&app).interface();
    for expected in [
        "static void BuildMenuBar(Ctx const& c, MenuBarArea::Builder& b) {",
        "static std::optional<MenuBarDef> MenuBar() { return MenuBarDef{BuildMenuBar}; }",
        "b.Menu(\"file\", winrt::hstring(), [&](MenuBarArea::Menu& m) {",
        "b.Menu(\"about\", winrt::hstring(), [&](MenuBarArea::Menu& m) {",
        "m.Item(c, B::MenuItemDef{",
        ".shortcut = \"cmd+t\"",
        ".boundShortcut =",
        "m.Divider();",
        "m.Sub(",
        // `window.menu_bar` folded to true on Windows.
        "B::Text(p, c, {.content =",
    ] {
        assert!(
            generated.contains(expected),
            "WinUI 3 MenuBar lacks `{expected}`:\n{generated}"
        );
    }
    assert!(
        !generated.contains("WindowFlag(\"menu_bar\")"),
        "{generated}"
    );

    // Ensure both WinUI 3 and XAML Islands templates wire MenuBar cleanly.
    let windows_inl = include_str!("../templates/cpp/bern_ui_windows.inl");
    let winui_cpp = include_str!("../templates/cpp/bern_winui.cpp");
    let islands_cpp = include_str!("../templates/cpp/bern_islands.cpp");
    for (src, needle) in [
        (windows_inl, "namespace MenuBarArea {"),
        (windows_inl, "controls::MenuBar menuBar;"),
        (windows_inl, "controls::MenuBarItem item;"),
        (windows_inl, "controls::ToggleMenuFlyoutItem entry;"),
        (windows_inl, "controls::MenuFlyoutItem entry;"),
        (windows_inl, "controls::MenuFlyoutSubItem sub;"),
        (windows_inl, "controls::MenuFlyoutSeparator()"),
        (
            windows_inl,
            "bool hasMenuBar = app->menuBar.has_value() && def.id == app->catalog.primary && !def.dialog && !def.utility && !def.settings;",
        ),
        (windows_inl, "MenuBarArea::Mount(*win, win->menuBar);"),
        (winui_cpp, "bern::winui::MenuBar()"),
        (islands_cpp, "bern::islands::MenuBar()"),
    ] {
        assert!(src.contains(needle), "missing `{needle}`");
    }
}

/// `Window(chrome: unified)` with a `MenuBar` hosts the native `MenuBar`
/// inside WinUI 3's tall `TitleBar` strip instead of adding a second row.
#[test]
fn unified_window_merges_native_menu_bar_into_title_bar() {
    let core_inl = include_str!("../templates/cpp/bern_ui_core.inl");
    let windows_inl = include_str!("../templates/cpp/bern_ui_windows.inl");
    assert!(core_inl.contains("bool unifiedMenuBar = false;"));
    assert!(core_inl.contains("Cell<bool> unifiedTall{false};"));
    assert!(core_inl.contains("controls::StackPanel unifiedBarBox{nullptr};"));
    for needle in [
        "bool unifiedMenuBar = def.unified && hasMenuBar;",
        "win->unifiedMenuBar = true;",
        "win->hostRow = (hasMenuBar && !unifiedMenuBar) ? 2 : 1;",
        "bool hasHeader = hasContent || hasTrailing || raw->unifiedMenuBar;",
        "bool tall = hasContent || hasTrailing;",
        "auto wanted = win.unifiedTall.Peek() ? TitleBarHeightOption::Tall : TitleBarHeightOption::Standard;",
        "TitleBarExpandedHeight",
        "TitleBarLeftHeaderPaddingWidth",
        "TitleBarIconMaxWidth",
        "TitleBarIconMaxHeight",
        "TitleBarIconMargin",
        "inline void FitTitleIcon(controls::TitleBar const& titleBar)",
        "el.Width(16.0);",
        "el.Height(16.0);",
        "menuBar.Height(kTitleBarButtonHeight);",
        "CompactItem(item);",
        "item.Margin(xaml::Thickness{1, 1, 1, 1});",
        "if (raw->unifiedMenuBar && raw->menuBar)",
        "if (raw->menuBar && !raw->unifiedMenuBar) controls::Canvas::SetZIndex(raw->menuBar, under ? 1 : 0);",
        "winrt::hstring wantedBar = (raw->headerNames.Get() || raw->unifiedMenuBar) ? winrt::hstring{} : title;",
        "titleBar.Title(wantedBar);",
        "if (raw->unifiedMenuBar && raw->titleBar) raw->titleBar.InvalidateArrange();",
        "fe.try_as<controls::MenuBarItem>()",
        "control.try_as<controls::MenuBarItem>()",
    ] {
        assert!(windows_inl.contains(needle), "missing `{needle}`");
    }

    let protocol = r#"
#[bern::protocol(namespace = "unified_menus", version = 1)]
pub mod unified_menus {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub count: i64,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use unified_menus_protocol::unified_menus;

#[component]
pub fn app(app: unified_menus::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Unified Menu" }, initial: open, chrome: unified) {
                SplitPane(id: split, axis: horizontal) {
                    Text(content: tr! { "en" => "Left" })
                    Text(content: tr! { "en" => "Right" })
                }
            }
            MenuBar {
                CommandMenu(role: file) {
                    CommandItem(id: ping, label: tr! { "en" => "Ping" }, shortcut: "cmd+p") => app.ping()
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-unified-menubar-src");
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("unified-menus-protocol", protocol),
        ("unified-menus-ui", ui),
        ("unified-menus-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"unified_menus\"\nbundle_id = \"dev.bern.unifiedmenus\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Unified Menu\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"unified-menus-protocol\"\nsource = \"unified-menus-protocol/src/lib.rs\"\n[engine]\npackage = \"unified-menus-core\"\ntype = \"unified_menus_core::Engine\"\n[ui]\npackage = \"unified-menus-ui\"\nsources = [\"unified-menus-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let app = compiled.app.on_platform("windows");
    let generated = bern_backend_winui3::Generator::new(&app).interface();
    for expected in [
        "w.unified = true;",
        "static void BuildMenuBar(Ctx const& c, MenuBarArea::Builder& b) {",
        "B::SplitPane(p, c,",
    ] {
        assert!(
            generated.contains(expected),
            "missing `{expected}`:\n{generated}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// `SplitPane` fills both width and height, stretches its panes through
/// `bern-frame`, `Area` forwards layout roles dynamically via `bern-wrap`,
/// and `CheckBox` clears WinUI's legacy 120px minimum width unconditionally.
#[test]
fn split_pane_fills_both_axes_and_area_wraps_for_refill() {
    let widgets_inl = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let features_inl = include_str!("../templates/cpp/bern_ui_features.inl");
    let split_start = widgets_inl
        .find("inline void SplitPane(")
        .expect("SplitPane template exists");
    let split_end = widgets_inl[split_start..]
        .find("struct ReorderableProps")
        .map(|offset| split_start + offset)
        .expect("SplitPane ends before ReorderableProps");
    let split_body = &widgets_inl[split_start..split_end];
    for needle in [
        "SetRole(pane1, L\"bern-frame\");",
        "SetRole(pane2, L\"bern-frame\");",
        "first(Parent::Aligned(pane1, xaml::HorizontalAlignment::Stretch, xaml::VerticalAlignment::Stretch), ctx);",
        "second(Parent::Aligned(pane2, xaml::HorizontalAlignment::Stretch, xaml::VerticalAlignment::Stretch), ctx);",
        "MarkFill(grid);",
    ] {
        assert!(split_body.contains(needle), "SplitPane missing `{needle}`");
    }
    assert!(
        !split_body.contains("SetRole(grid, L\"bern-fill-width\");"),
        "SplitPane must fill both axes via MarkFill"
    );

    let area_start = features_inl
        .find("inline controls::Grid Area(")
        .expect("Area helper exists");
    let area_end = features_inl[area_start..]
        .find("struct DropProps")
        .map(|offset| area_start + offset)
        .expect("Area ends before DropProps");
    let area_body = &features_inl[area_start..area_end];
    assert!(
        area_body.contains("SetRole(area, L\"bern-wrap\");"),
        "Area must use bern-wrap for dynamic Refill propagation"
    );

    assert!(
        widgets_inl.contains("controls::CheckBox check;\n        if (text && !props.labelHidden) check.Content(TextOf(text));\n        check.MinWidth(0);"),
        "CheckBox must unconditionally clear WinUI's 120px MinWidth"
    );
}

/// `SplitPane` sets resize cursors, disables touch manipulation hijacking,
/// ignores non-left mouse buttons, offsets pointer coordinates by half the
/// splitter width, and cleans up drag state on cancel and capture loss.
#[test]
fn split_pane_cursor_capture_and_cancel_guards() {
    let widgets_inl = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let split_start = widgets_inl
        .find("inline void SplitPane(")
        .expect("SplitPane template exists");
    let split_end = widgets_inl[split_start..]
        .find("struct ReorderableProps")
        .map(|offset| split_start + offset)
        .expect("SplitPane ends before ReorderableProps");
    let split_body = &widgets_inl[split_start..split_end];
    for needle in [
        "ProtectedCursor",
        "SizeWestEast",
        "SizeNorthSouth",
        "IDC_SIZENS",
        "IDC_SIZEWE",
        "ManipulationModes::None",
        "IsLeftButtonPressed",
        "PointerCaptureLost",
        "PointerCanceled",
        "ActualThemeChanged",
        "- 4.0",
    ] {
        assert!(
            split_body.contains(needle),
            "WinUI SplitPane missing `{needle}`"
        );
    }
}

/// `ScrollView` passes `page`, `wheel: cross`, and `drag_scroll` (both literal
/// and dynamic boolean bindings) into `ScrollProps`.
#[test]
fn scroll_view_generates_page_cross_wheel_and_drag_scroll() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[bern::session]
pub struct Shelf {
    pub page: i64,
    pub drag: bool,
    pub browsing: bool,
}

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows, #[session] shelf: Shelf) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Shelf" }, initial: open) {
                Column {
                    ScrollView(axis: horizontal, page: shelf.page, wheel: cross, drag_scroll: true, browsing: shelf.browsing) {
                        Row(gap: 12) {
                            Text(content: tr! { "en" => "Item" })
                        }
                    }
                    ScrollView(axis: horizontal, wheel: axis, drag_scroll: shelf.drag) {
                        Row(gap: 12) {
                            Text(content: tr! { "en" => "Item" })
                        }
                    }
                }
            }
        }
    }
}
"#;
    let (problems, files) = generate_inline("scroll-props", ui, "", &[]);
    assert!(problems.is_empty(), "{problems:?}");
    let generated = generated_text(&files, "app/app_ui.inl");
    for expected in [
        ".browsing = Field{0, 2}, .page = Field{0, 0}, .crossWheel = true, .dragScroll = [](Ctx const& c) { return Value::Bool(true); }",
        ".dragScroll = [](Ctx const& c) { return c.Session(0, 1); }",
    ] {
        assert!(
            generated.contains(expected),
            "WinUI 3 ScrollView lacks `{expected}`:\n{generated}"
        );
    }

    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    for part in [
        "std::optional<Field> page;",
        "bool crossWheel = false;",
        "Get dragScroll;",
        "ScrollPageTarget(",
        "ScrollItemSpans(*scroll)",
        "scroll->tracksItems = props.snap || props.position.has_value() || props.page.has_value() || static_cast<bool>(props.scrollTo);",
        "CancelButtonCaptures(viewer);",
        "node.try_as<controls::Primitives::ScrollBar>()",
        "node.try_as<controls::RichEditBox>()",
    ] {
        assert!(features.contains(part), "WinUI 3 template lacks `{part}`");
    }
}

/// Compact `ColorPicker` sizing, `NativeView` focus registration, runtime CJK
/// language propagation, `AccentButton` restyling, narrow horizontal controls,
/// and tunneling `HoldKeys` events all generate cleanly.
#[test]
fn language_refresh_accent_style_narrow_controls_holdkeys_native_focus_and_compact_color_picker() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[bern::session]
pub struct ToolDraft {
    pub swatch: f64,
    pub held: bool,
}

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows, #[session] draft: ToolDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Tools" }, initial: open) {
                Column(gap: 8) {
                    ColorPicker(id: swatch, label: tr! { "en" => "Swatch" }, label_hidden: true, value: draft.swatch, width: 20, height: 20, corner: 2)
                    NativeView(id: canvas, label: tr! { "en" => "Canvas" }, winui3: "canvas.cpp") {
                        NativeAction(id: reset, label: tr! { "en" => "Reset" }) => app.bump()
                    }
                    Shortcut(key: "space", hold: draft.held) => app.bump()
                }
            }
        }
    }
}
"#;
    let native_cpp = r#"
#include <winrt/Microsoft.UI.Xaml.Controls.h>
namespace native_app_canvas {
inline xaml::UIElement build(Props const&, Actions const&, Theme const&) {
    return controls::UserControl();
}
}
"#;
    let (problems, files) = generate_inline(
        "controls-lang-focus",
        ui,
        "",
        &[("inline-app-ui/src/canvas.cpp", native_cpp)],
    );
    assert!(problems.is_empty(), "{problems:?}");
    let generated = generated_text(&files, "app/app_ui.inl");
    for expected in [
        "B::ColorPicker(p, c, {.id = \"swatch\"",
        ".width = 20.0",
        ".height = 20.0",
        ".corner = 2.0",
        "auto _ctrl = _el.try_as<controls::Control>()",
        "Controls::Register(c, \"canvas\", \"native_view\"",
        "Actions{.focus = B::FocusOf(_ctrl)}",
    ] {
        assert!(
            generated.contains(expected),
            "WinUI 3 generated UI lacks `{expected}`:\n{generated}"
        );
    }

    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    for part in [
        "inline void ApplyLanguageToTree(xaml::DependencyObject const& node, winrt::hstring const& tag)",
        "bool langChanged = block.Language() != lang;",
        "ButtonResources(*style, accent ? L\"AccentButton\" : L\"Button\")",
        "slider.MinWidth(props.labelHidden ? 48 : 200);",
        "combo.MinWidth(p.IsHorizontal() ? 96 : 160);",
        "double width = 0;",
        "double height = 0;",
        "double corner = -1;",
        "ApplyMenuItemsLanguage(",
    ] {
        assert!(widgets.contains(part), "bern_ui_widgets.inl lacks `{part}`");
    }

    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    for part in [
        "auto initialLang = Wide(bern::Text::PeekLanguage());",
        "B::ApplyLanguageToTree(win->root, tag);",
        "media::VisualTreeHelper::GetOpenPopupsForXamlRoot(xamlRoot)",
        "bar.Language(Wide(bern::Text::Language()));",
    ] {
        assert!(windows.contains(part), "bern_ui_windows.inl lacks `{part}`");
    }

    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");
    for part in [
        "dialog.Language(Wide(bern::Text::PeekLanguage()));",
        "ApplyLanguageToTree(d, tag);",
    ] {
        assert!(scene.contains(part), "bern_ui_scene.inl lacks `{part}`");
    }

    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    for part in [
        "root.AddHandler(xaml::UIElement::PreviewKeyDownEvent(), downBox, true);",
        "root.AddHandler(xaml::UIElement::PreviewKeyUpEvent(), upBox, true);",
        "root.RemoveHandler(xaml::UIElement::PreviewKeyDownEvent(), downBox);",
        "root.RemoveHandler(xaml::UIElement::PreviewKeyUpEvent(), upBox);",
    ] {
        assert!(
            features.contains(part),
            "bern_ui_features.inl lacks `{part}`"
        );
    }
}

#[test]
fn runtime_palette_wires_live_role_brushes_and_native_theme_tick() {
    let protocol = r#"
#[bern::protocol(namespace = "palette_win", version = 1)]
pub mod palette_win {
    #[state]
    pub struct State {
        pub palette: String,
    }
    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use palette_win_protocol::palette_win;

style! {
    Stack.panel {
        background: surface.panel,
        border: border(control.border, width: 1),
        corner: 8,
    }
    Button.chip {
        background: fill.subtle,
        foreground: text.primary,
        hover: background(fill.strong),
        pressed: background(surface.raised),
        disabled: background(disabled.surface) + foreground(disabled.foreground),
    }
}

#[component]
pub fn app(app: palette_win::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main, palette: app.palette) {
            Window(id: main, title: tr! { "en" => "Palette" }, initial: open) {
                Stack(variant: panel) {
                    Column(gap: 8) {
                        Button(id: ping, label: tr! { "en" => "Ping" }, variant: chip) => app.ping()
                        NativeView(id: preview, label: tr! { "en" => "Preview" }, winui3: "preview.cpp") {
                            NativeAction(id: tap, label: tr! { "en" => "Tap" }) => app.ping()
                        }
                    }
                }
            }
        }
    }
}
"#;
    let native_cpp = r#"
#include <winrt/Microsoft.UI.Xaml.Controls.h>
inline xaml::UIElement build(Props const&, Actions const&, Theme const& theme) {
    auto panel = controls::Grid();
    panel.Background(media::SolidColorBrush(theme.role("surface.panel")));
    return panel;
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-runtime-palette-src");
    let output = root.join("target/bern-test/winui3-runtime-palette");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
    for (package, source) in [
        ("palette-win-protocol", protocol),
        ("palette-win-ui", ui),
        ("palette-win-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(dir.join("palette-win-ui/src/preview.cpp"), native_cpp).unwrap();
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"palette_win\"\nbundle_id = \"dev.bern.palettewin\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Palette\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"palette-win-protocol\"\nsource = \"palette-win-protocol/src/lib.rs\"\n[engine]\npackage = \"palette-win-core\"\ntype = \"palette_win_core::Engine\"\n[ui]\npackage = \"palette-win-ui\"\nsources = [\"palette-win-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = windows_target(&config);
    let problems = WinUi3Windows.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    let generated = generated_text(&files, "app/app_ui.inl");
    for expected in [
        "w.palette = [](Ctx const& c) { return R::AsText(",
        "_theme.is_dark = [c]() { B::themeTick.Get();",
        "_theme.role = [c](char const* role) { B::themeTick.Get();",
    ] {
        assert!(
            generated.contains(expected),
            "WinUI 3 generated UI lacks `{expected}`:\n{generated}"
        );
    }

    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    for part in [
        "inline bool hasRuntimePalette = false;",
        "inline media::SolidColorBrush RoleBrush(std::string const& role, bool dark)",
        "inline void SyncRoleBrushes()",
        "inline void ApplyThemedPaints(",
        "if (role == \"surface.canvas\") applyKey(Keys::PageBackground, pair);",
    ] {
        assert!(motion.contains(part), "bern_ui_motion.inl lacks `{part}`");
    }

    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    assert!(
        widgets.contains("if (!resources.empty()) ApplyThemedPaints(button, resources);"),
        "StyleButton should bind live palette brushes via ApplyThemedPaints"
    );

    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    assert!(
        windows.contains("if (def.palette) B::hasRuntimePalette = true;"),
        "Mount should enable runtime palette brushes before building the tree"
    );
    for needle in [
        "bool themedBar = B::hasRuntimePalette && (hasPanel || hasCanvas)",
        "B::RoleBrush(hasPanel ? \"surface.panel\" : \"surface.canvas\", dark)",
        "bar.ButtonBackgroundColor(transparent);",
        "bar.ButtonInactiveBackgroundColor(transparent);",
        "if (w && !w->closed) ShowCaptionTheme(*w);",
    ] {
        assert!(
            windows.contains(needle),
            "bern_ui_windows.inl lacks `{needle}` for runtime palette title bar theming"
        );
    }
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    assert!(
        !core.contains("LightweightXaml(") && !core.contains("SubtleXaml("),
        "detached LightweightXaml/SubtleXaml must be removed in favor of isolated per-theme brushes"
    );
    assert!(
        motion.contains("inline void ApplyIsolatedThemeBrushes("),
        "bern_ui_motion.inl must define ApplyIsolatedThemeBrushes"
    );
    assert!(
        motion.contains(r#"for (auto [theme, dark] : {std::pair{L"Default", true}, std::pair{L"Dark", true}, std::pair{L"Light", false}})"#),
        "ThemedXaml must include explicit Dark theme dictionary"
    );
    assert!(
        motion.contains(r#"for (auto [themeName, dark] : {std::pair{L"Default", true}, std::pair{L"Dark", true}, std::pair{L"Light", false}})"#),
        "ApplyThemedPaints must include explicit Dark theme dictionary"
    );
    assert!(
        widgets.contains(r#"SetRole(line, L"bern-row-divider");"#),
        "Horizontal Divider must tag itself as bern-row-divider"
    );
    assert!(
        core.contains(r#"bool rowDivider = IsHorizontal() && RoleOf(Unwrapped(element)) == L"bern-row-divider";"#),
        "Parent::Add must stretch horizontal row dividers vertically without making the row fill a column"
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
}

#[test]
fn runtime_handles_local_http_platform_requests() {
    let base = include_str!("../templates/cpp/bern_base.cpp");
    for expected in [
        "static bool IsLoopbackHttpUrl(std::string_view url)",
        r#"if (name == "can_open_local_http" || name == "open_local_http")"#,
        "if (!IsLoopbackHttpUrl(text)) return 1;",
        r#"AssocQueryStringW(ASSOCF_IS_PROTOCOL, ASSOCSTR_PROGID, L"http""#,
    ] {
        assert!(
            base.contains(expected),
            "bern_base.cpp should contain `{expected}`"
        );
    }

    #[cfg(not(windows))]
    {
        let helper = base
            .split_once("static bool IsLoopbackHttpUrl(std::string_view url)")
            .unwrap()
            .1
            .split_once("/// The engine's platform requests")
            .unwrap()
            .0;
        let code = format!(
            r#"
#include <cassert>
#include <cstddef>
#include <cstdint>
#include <string_view>
static bool IsLoopbackHttpUrl(std::string_view url){helper}
int main() {{
    assert(IsLoopbackHttpUrl("http://127.0.0.1:8787/"));
    assert(IsLoopbackHttpUrl("http://localhost:8787/path?a=1"));
    assert(IsLoopbackHttpUrl("http://LOCALHOST:8787/path#frag"));
    assert(IsLoopbackHttpUrl("http://[::1]:8787"));
    assert(IsLoopbackHttpUrl("http://127.0.0.1"));
    assert(IsLoopbackHttpUrl("http://127.0.0.1:65535"));
    assert(!IsLoopbackHttpUrl("http://192.168.1.1:8787"));
    assert(!IsLoopbackHttpUrl("http://example.com"));
    assert(!IsLoopbackHttpUrl("http://localhost.evil.com"));
    assert(!IsLoopbackHttpUrl("http://127.0.0.1.evil.com"));
    assert(!IsLoopbackHttpUrl("http://[::1]evil.com"));
    assert(!IsLoopbackHttpUrl("http://127.0.0.1@evil.com"));
    assert(!IsLoopbackHttpUrl("http://127.0.0.1:0"));
    assert(!IsLoopbackHttpUrl("http://127.0.0.1:99999"));
    assert(!IsLoopbackHttpUrl("http://127.0.0.1:+80"));
    assert(!IsLoopbackHttpUrl("https://127.0.0.1"));
    assert(!IsLoopbackHttpUrl("file:///etc/passwd"));
    assert(!IsLoopbackHttpUrl("javascript:alert(1)"));
    assert(!IsLoopbackHttpUrl("http://127.0.0.1:8787/a\\b"));
    assert(!IsLoopbackHttpUrl("http://127.0.0.1:8787/a b"));
    return 0;
}}
"#
        );
        let dir =
            std::env::temp_dir().join(format!("bern-local-http-winui3-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("local_http.cpp");
        let binary = dir.join("local_http");
        std::fs::write(&source, code).unwrap();
        let compiled = std::process::Command::new("c++")
            .arg("-std=c++20")
            .arg(&source)
            .arg("-o")
            .arg(&binary)
            .output()
            .expect("C++ compiler is required for the loopback URL test");
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let result = std::process::Command::new(&binary).output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn selection_highlight_contrast_guards_light_accents_and_palette() {
    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    for expected in [
        "bool selectedText = false;",
        r#"{L"AccentFillColorSelectedTextBackgroundBrush", 0, 0, 1, false, true},"#,
        r#"{L"TextControlSelectionHighlightColor", 0, 0, 1, false, true},"#,
        r#"{L"TextSelectionHighlightColorThemeBrush", 0, 0, 1, false, true},"#,
        "inline double RelativeLuminance(uint32_t rgb)",
        "inline winrt::Windows::UI::Color SelectedTextHighlight(uint32_t rgb)",
        ": entry.selectedText ? SelectedTextHighlight(",
        r#"if (role == "selection.background")"#,
        "if (RelativeLuminance(selRgb) <= 0.18)",
    ] {
        assert!(
            motion.contains(expected),
            "bern_ui_motion.inl should contain `{expected}`"
        );
    }
    for expected in [
        "auto highlight = B::SelectedTextHighlight(rgb);",
        r#"applyHighlight(L"AccentFillColorSelectedTextBackgroundBrush");"#,
        r#"applyHighlight(L"TextControlSelectionHighlightColor");"#,
    ] {
        assert!(
            windows.contains(expected),
            "bern_ui_windows.inl should contain `{expected}`"
        );
    }

    #[cfg(not(windows))]
    {
        let helper = motion
            .split_once("/// Relative luminance of an sRGB color (0..1, WCAG 2.x).")
            .unwrap()
            .1
            .split_once("/// The text on an accent fill:")
            .unwrap()
            .0;
        let code = format!(
            r#"
#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstdint>
namespace winrt::Windows::UI {{
struct Color {{ uint8_t A, R, G, B; }};
}}
inline winrt::Windows::UI::Color Rgb(uint32_t rgb) {{
    return {{255, static_cast<uint8_t>(rgb >> 16), static_cast<uint8_t>(rgb >> 8), static_cast<uint8_t>(rgb)}};
}}
{helper}
static uint32_t Pack(winrt::Windows::UI::Color c) {{
    return (uint32_t(c.R) << 16) | (uint32_t(c.G) << 8) | c.B;
}}
static double ContrastWithWhite(winrt::Windows::UI::Color c) {{
    return 1.05 / (RelativeLuminance(Pack(c)) + 0.05);
}}
int main() {{
    // Dark colors (<= 0.18 luminance) pass through unchanged.
    for (uint32_t dark : {{0x18181Cu, 0x4E4E4Eu, 0x0067C0u}}) {{
        auto out = SelectedTextHighlight(dark);
        assert(Pack(out) == dark);
        assert(ContrastWithWhite(out) >= 4.5);
    }}
    // Light colors (> 0.18 luminance) are darkened preserving hue to >= 5.5:1 contrast.
    for (uint32_t light : {{0xEAEAEAu, 0xFFFFFFu, 0x60CDFFu, 0xFFFF00u, 0xD6D6DFu}}) {{
        auto out = SelectedTextHighlight(light);
        double l = RelativeLuminance(Pack(out));
        assert(l >= 0.12 && l <= 0.15);
        assert(ContrastWithWhite(out) >= 5.5);
    }}
    // Neutral light gray stays neutral gray and sky blue stays bluish.
    auto gray = SelectedTextHighlight(0xEAEAEA);
    assert(gray.R == gray.G && gray.G == gray.B);
    auto sky = SelectedTextHighlight(0x60CDFF);
    assert(sky.B > sky.G && sky.G > sky.R);
    return 0;
}}
"#
        );
        let dir = std::env::temp_dir().join(format!(
            "bern-selection-highlight-winui3-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("selection_highlight.cpp");
        let binary = dir.join("selection_highlight");
        std::fs::write(&source, code).unwrap();
        let compiled = std::process::Command::new("c++")
            .arg("-std=c++20")
            .arg(&source)
            .arg("-o")
            .arg(&binary)
            .output()
            .expect("C++ compiler is required for the selection highlight contrast test");
        assert!(
            compiled.status.success(),
            "{}",
            String::from_utf8_lossy(&compiled.stderr)
        );
        let result = std::process::Command::new(&binary).output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn language_switch_preserves_template_bindings_and_guards_pickers() {
    let pch = include_str!("../templates/cpp/bern_pch.h");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let structure = include_str!("../templates/cpp/bern_ui_structure.inl");
    for expected in [
        "#include <winrt/Microsoft.UI.Xaml.Data.h>",
        "#include <winrt/Windows.UI.Xaml.Data.h>",
    ] {
        assert!(
            pch.contains(expected),
            "bern_pch.h should contain `{expected}`"
        );
    }
    for expected in [
        "if (!tb.GetBindingExpression(controls::TextBlock::TextProperty()))",
        "auto local = tb.ReadLocalValue(controls::TextBlock::TextProperty());",
        "local != xaml::DependencyProperty::UnsetValue()",
        "struct UpdatingGuard",
        "if (langChanged && item.Text() == shown && !shown.empty()) item.Text(L\"\");",
        "auto existing = combo.Items().GetAt(0).try_as<winrt::hstring>();",
        "if (!existing || *existing != systemLabel)",
    ] {
        assert!(
            widgets.contains(expected),
            "bern_ui_widgets.inl should contain `{expected}`"
        );
    }
    for expected in [
        "auto lang = Wide(bern::Text::Language());",
        "if (langChanged) item.Language(lang);",
        "if (langChanged && item.Text() == shown && !shown.empty()) item.Text(L\"\");",
    ] {
        assert!(
            structure.contains(expected),
            "bern_ui_structure.inl should contain `{expected}`"
        );
    }
}

#[test]
fn sized_button_avoids_clipping_and_outer_tooltip_suppresses_inner_default_tips() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let features = include_str!("../templates/cpp/bern_ui_features.inl");

    // 1. Sized buttons and borderless buttons do not lose inner height to padding,
    //    default 1px borders, or style-size MinHeight.
    for expected in [
        "double border = props.style ? BorderWidth(*props.style) : 0;",
        "button.BorderThickness(xaml::Thickness{border, border, border, border});",
        "if (sized) button.MinHeight(0);",
        "if (sized) {\n            button.MinWidth(0);\n            button.MinHeight(0);\n            button.Padding(xaml::Thickness{0, 0, 0, 0});",
    ] {
        assert!(
            widgets.contains(expected),
            "bern_ui_widgets.inl should contain `{expected}`"
        );
    }
    assert!(
        features
            .matches("button.BorderThickness(xaml::Thickness{0, 0, 0, 0});")
            .count()
            >= 2,
        "PopoverButton should zero BorderThickness for icon and plain buttons"
    );

    // 2. Outer Tooltip propagates hasTooltip, inner controls keep accessibility
    //    names while skipping default ToolTipService::SetToolTip, and popovers
    //    reset hasTooltip.
    for expected in [
        "bool hasTooltip = false;",
        "Ctx WithTooltip() const { auto child = *this; child.hasTooltip = true; return child; }",
        "Ctx WithoutTooltip() const { auto child = *this; child.hasTooltip = false; return child; }",
    ] {
        assert!(
            core.contains(expected),
            "bern_ui_core.inl should contain `{expected}`"
        );
    }
    for expected in [
        "children(p, text ? ctx.WithTooltip() : ctx);",
        "if (!hasTooltip) SetToolTip(icon, winrt::box_value(name));",
        "if (!hasTooltip) SetToolTip(button, winrt::box_value(name));",
        "if (!hasTooltip) SetToolTip(toggle, winrt::box_value(name));",
        "if (text && icon && !ctx.hasTooltip) Reactive::Run([plain, text] { SetToolTip(plain, winrt::box_value(text())); });",
    ] {
        assert!(
            widgets.contains(expected),
            "bern_ui_widgets.inl should contain `{expected}`"
        );
    }
    for expected in [
        "auto inner = ctx.WithoutTooltip();",
        "if (!hasTooltip) SetToolTip(button, winrt::box_value(name));",
    ] {
        assert!(
            features.contains(expected),
            "bern_ui_features.inl should contain `{expected}`"
        );
    }
    assert_eq!(
        features
            .matches("if (!hasTooltip) SetToolTip(button, winrt::box_value(name));")
            .count(),
        2,
        "PopoverButton and SplitButton should both guard default tooltips with !hasTooltip"
    );
}

#[test]
fn tooltip_progressive_detail_uses_native_winui_tooltip() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Tooltip Detail" }, initial: open) {
                Column {
                    Tooltip(content: tr! { "en" => "Plain" }) {
                        Button(id: plain, label: tr! { "en" => "Plain" }) => app.bump()
                    }
                    Tooltip(
                        content: tr! { "en" => "Brush" },
                        keys: "b",
                        placement: below,
                        detail: tr! { "en" => "Paint smooth strokes." },
                        detail_delay: 400,
                    ) {
                        Button(id: brush, label: tr! { "en" => "Brush" }) => app.bump()
                    }
                }
            }
        }
    }
}
"#;
    let (problems, files) = generate_inline("tooltip-detail", ui, "", &[]);
    assert!(problems.is_empty(), "{problems:?}");
    let generated = generated_text(&files, "app/app_ui.inl");
    assert!(generated.contains(".detail ="), "{generated}");
    assert!(generated.contains(".detailDelay = 400"), "{generated}");
    assert!(generated.contains(".placement = \"below\""), "{generated}");

    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    for expected in [
        "Str detail;",
        "double detailDelay = 500.0;",
        "tip.PlacementTarget(element);",
        "detailBlock.TextWrapping(xaml::TextWrapping::Wrap);",
        "detailBlock.MaxLines(0);",
        "detailBlock.MaxWidth(280);",
        "detailBlock.Visibility(xaml::Visibility::Collapsed);",
        "detailBlock.InvalidateMeasure();",
        "body.InvalidateMeasure();",
        "tip.InvalidateMeasure();",
        "tip.UpdateLayout();",
        "tip.IsOpen(true);",
        "xaml::UIElement::PointerEnteredEvent()",
        "xaml::UIElement::PointerExitedEvent()",
        "xaml::UIElement::PointerPressedEvent()",
        "detailBlock.Visibility(xaml::Visibility::Visible);",
    ] {
        assert!(
            widgets.contains(expected),
            "bern_ui_widgets.inl should contain `{expected}`"
        );
    }
}

#[test]
fn xaml_islands_unified_titlebar_and_drag_regions() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");

    for expected in [
        "HWND topResizeBar = nullptr;",
        "controls::Grid unifiedTitleBar{nullptr};",
        "controls::StackPanel unifiedLeading{nullptr};",
        "controls::Image unifiedTitleIcon{nullptr};",
        "controls::TextBlock unifiedTitleText{nullptr};",
        "controls::Border unifiedDragSpacer{nullptr};",
        "controls::ContentPresenter unifiedTrailing{nullptr};",
        "controls::ColumnDefinition unifiedCaptionCol{nullptr};",
        "inline void QueueDragBarSync(Win* win);",
    ] {
        assert!(
            core.contains(expected),
            "bern_ui_core.inl should contain `{expected}`"
        );
    }

    for expected in [
        "inline bool UsesUnifiedBar(Win const& win)",
        "inline bool UsesCustomFrame(Win const& win)",
        "inline void UpdateUnifiedActive(Win& win, bool active)",
        "inline void BuildUnifiedTitleBar(Win& win, controls::Grid const& host, bool hasMenuBar)",
        "inline void SyncUnifiedChrome(Win& win)",
        "inline winrt::fire_and_forget ShowUnifiedTitleIcon(",
        "if (wparam && UsesCustomFrame(*win))",
        "case WM_NCHITTEST:",
        "if (pt.x - wr.left < cornerX) return HTTOPLEFT;",
        "if (wr.right - pt.x < cornerX) return HTTOPRIGHT;",
        "return HTTOP;",
        "case WM_DPICHANGED:",
        "controls::Canvas::SetZIndex(panel, 10);",
        "if (win.unifiedTitleBar) {",
        "win.unifiedTitleBar.RequestedTheme(theme);",
        "UpdateUnifiedActive(*win, active);",
        "if (UsesUnifiedBar(*win)) {",
        "WindowManager::SyncUnifiedChrome(*win);",
        "WindowManager::ShowZoom(*win);",
    ] {
        assert!(
            windows.contains(expected),
            "bern_ui_windows.inl should contain `{expected}`"
        );
    }
}

#[test]
fn titlebar_height_accounts_for_unified_bar_and_standalone_menubar() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let structure = include_str!("../templates/cpp/bern_ui_structure.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");

    assert!(
        core.contains("Cell<int> barLayoutTick{0};"),
        "bern_ui_core.inl should track barLayoutTick"
    );
    for expected in [
        "if (win.underBars.Peek() <= 0 || win.owner) return 0.0;",
        "if (win.unifiedTitleBar) {",
        "if (win.menuBar && !win.unifiedMenuBar && win.menuBar.Visibility() == xaml::Visibility::Visible) {",
        "height += win.menuBar.ActualHeight();",
        "inline bool HasAncestorBarOffset(xaml::DependencyObject element, IInspectable const& key)",
        "double top = (barTop > 0.0 && !HasAncestorBarOffset(grid, added)) ? barTop : 0.0;",
        "raw->covering.Get();",
        "raw->fullscreen.Get();",
        "raw->captionHeight.Get();",
        "raw->barLayoutTick.Get();",
        "WindowManager::QueueDragBarSync(win);",
    ] {
        assert!(
            widgets.contains(expected),
            "bern_ui_widgets.inl should contain `{expected}`"
        );
    }
    assert!(
        structure.contains(
            "view.AlwaysShowHeader(false);\n#if BERN_WINUI\n    view.IsTitleBarAutoPaddingEnabled(false);"
        ),
        "SplitView should disable NavigationView title-bar auto-padding on WinUI 3 (inbox UWP NavigationView lacks the property)"
    );
    for expected in [
        "inline void SyncMenuBarVisibility(Win& win)",
        "bool hidden = win.chromeHidden || win.fullscreen.Peek() || (!win.unifiedMenuBar && win.covering.Peek() > 0);",
        "top = B::TitleBarHeight(win);",
        "win->menuBar.SizeChanged([raw, alive](auto&&, auto&&) {",
    ] {
        assert!(
            windows.contains(expected),
            "bern_ui_windows.inl should contain `{expected}`"
        );
    }
}

#[test]
fn xaml_islands_hides_orphan_taskbar_windows_and_restores_foreground_focus() {
    let pch = include_str!("../templates/cpp/bern_pch.h");
    let base_h = include_str!("../templates/cpp/bern_base.h");
    let base_cpp = include_str!("../templates/cpp/bern_base.cpp");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let glue = include_str!("../src/glue.rs");
    let vsproj = include_str!("../src/vsproj.rs");

    assert!(pch.contains("#include <shobjidl.h>"));
    assert!(pch.contains("#pragma comment(lib, \"uuid.lib\")"));
    assert!(glue.contains("uuid.lib"));
    assert!(vsproj.contains("uuid.lib"));
    assert!(base_h.contains("HWND Window();"));
    assert!(base_cpp.contains("HWND Window() { return window; }"));
    assert!(base_cpp.contains("if ((InSendMessageEx(nullptr) & ISMEX_SEND) == 0)"));
    assert!(base_cpp.contains("if (process) AllowSetForegroundWindow(process);"));

    for expected in [
        "inline void HideOrphanIslandsWindows()",
        "CoCreateInstance(CLSID_TaskbarList, nullptr, CLSCTX_INPROC_SERVER, IID_ITaskbarList, scan.taskbar.put_void())",
        "scan.taskbar->HrInit()",
        "EnumThreadWindows(GetCurrentThreadId(), &Scan::Visit, reinterpret_cast<LPARAM>(&scan));",
        "if (candidate == ctx->hostHwnd || candidate == ctx->statusHwnd) return TRUE;",
        "wcscmp(cls, L\"BernOverlay\") == 0",
        "wcscmp(cls, L\"Windows.UI.Core.CoreWindow\") == 0",
        "wcsstr(title, L\"DesktopWindowXamlSource\") != nullptr",
        "if (ctx->taskbar) ctx->taskbar->DeleteTab(candidate);",
        "LONG_PTR nextEx = (ex | WS_EX_TOOLWINDOW) & ~WS_EX_APPWINDOW;",
        "if (IsWindowVisible(candidate)) ShowWindow(candidate, SW_HIDE);",
        "win->source.Content(nullptr);",
        "ShowWindow(hwnd, SW_HIDE);",
        "if (all.empty() && statusShown) HideOrphanIslandsWindows();",
        "BringWindowToTop(win->hwnd);",
        "if (win->island && IsWindow(win->island)) SetFocus(win->island);",
        "SetForegroundWindow(window);",
    ] {
        assert!(
            windows.contains(expected),
            "bern_ui_windows.inl should contain `{expected}`"
        );
    }
}

#[test]
fn refreshable_uses_flex_column_so_filling_children_keep_bounded_height() {
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let start = widgets
        .find("inline void Refreshable(")
        .expect("bern_ui_widgets.inl should define Refreshable");
    let body = &widgets[start..];
    for expected in [
        "auto box = MakeFlex(false, 4);",
        "bar.HorizontalAlignment(xaml::HorizontalAlignment::Stretch);",
        "box.Children().Append(bar);",
        "children(Parent::Of(box), ctx);",
        "p.Add(box);",
    ] {
        assert!(
            body.contains(expected),
            "Refreshable should contain `{expected}`"
        );
    }
    assert!(
        !body.contains("controls::StackPanel box;"),
        "Refreshable must not wrap children in StackPanel"
    );
    assert!(
        !body.contains(r#"SetRole(box, L"bern-fill-width")"#),
        "Refreshable should inherit FlexPanel bern-column sizing instead of bern-fill-width"
    );
}

#[test]
fn decorate_preserves_window_and_flow_parent_flags() {
    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    let start = motion
        .find("inline void Decorate(")
        .expect("bern_ui_motion.inl should define Decorate");
    let body = &motion[start..start + 1200];
    assert!(
        body.contains("target.window = p.window;"),
        "Decorate must preserve p.window so decorated root stacks still attach KeepBelowBars"
    );
    assert!(
        body.contains("target.flow = p.flow;"),
        "Decorate must preserve p.flow"
    );
}

#[test]
fn refill_stops_at_scroll_viewer_and_navigation_view_boundaries() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let start = core
        .find("inline void Refill(")
        .expect("bern_ui_core.inl should define Refill");
    let end = core[start..]
        .find("struct Parent {")
        .expect("bern_ui_core.inl should define Parent after Refill");
    let body = &core[start..start + end];
    let guard = body
        .find(
            "parent.try_as<controls::ScrollViewer>() || parent.try_as<controls::NavigationView>()",
        )
        .expect("Refill must stop at ScrollViewer and NavigationView boundaries");
    let content_control = body
        .find("parent.try_as<controls::ContentControl>()")
        .expect("Refill should still handle plain ContentControl holders");
    assert!(
        guard < content_control,
        "ScrollViewer/NavigationView boundary check must precede ContentControl mirroring"
    );
}

#[test]
fn apply_accent_and_palette_isolate_light_and_dark_on_accent_control_brushes() {
    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    for expected in [
        "inline std::map<std::pair<std::wstring, int>, media::SolidColorBrush> appThemeBrushes;",
        "inline void FindIsolatedSystemThemeBrushes(",
        "inline media::SolidColorBrush EnsureAppThemeBrush(",
        "inline void ApplyThemeBrushPair(",
        "inline void ApplyAccentBrushes(",
        "for (auto const& entry : TintBrushes()) {",
        r#"if (role == "on_accent") {"#,
        "if (entry.on) applyKey(entry.key, pair, entry.opacity);",
        r#"{L"ToggleSwitchKnobFillOn", 0, 0, 1, true},"#,
        r#"{L"CheckBoxCheckGlyphForegroundChecked", 0, 0, 1, true},"#,
        r#"{L"RadioButtonCheckGlyphFill", 0, 0, 1, true},"#,
        r#"{L"AccentButtonForeground", 0, 0, 1, true},"#,
        r#"{L"TextOnAccentFillColorPrimaryBrush", 0, 0, 1, true},"#,
    ] {
        assert!(
            motion.contains(expected),
            "bern_ui_motion.inl should contain `{expected}`"
        );
    }

    #[cfg(not(windows))]
    {
        let tint_section = motion
            .split_once("struct AccentBrush {")
            .unwrap()
            .1
            .split_once("// Style overrides of `style!`")
            .unwrap()
            .0;
        let code = format!(
            r##"
#include <algorithm>
#include <cassert>
#include <cmath>
#include <cstdint>
#include <functional>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace winrt {{
struct hresult_error {{}};
using hstring = std::wstring;
inline hstring to_hstring(std::string const& s) {{ return std::wstring(s.begin(), s.end()); }}
inline std::string to_string(hstring const& s) {{ return std::string(s.begin(), s.end()); }}
namespace Windows::UI {{
struct Color {{
    uint8_t A = 255, R = 0, G = 0, B = 0;
    bool operator==(Color const&) const = default;
}};
}}
namespace Windows::Data::Json {{
struct JsonValue;
struct JsonObject {{
    struct Entry {{
        hstring k;
        std::shared_ptr<JsonObject> obj;
        hstring Key() const {{ return k; }}
        struct Val {{
            std::shared_ptr<JsonObject> obj;
            JsonObject GetObject() const {{ return *obj; }}
        }};
        Val Value() const {{ return {{obj}}; }}
    }};
    std::map<hstring, hstring> strings;
    std::vector<Entry> entries;
    hstring GetNamedString(wchar_t const* name) const {{ return strings.at(name); }}
    auto begin() const {{ return entries.begin(); }}
    auto end() const {{ return entries.end(); }}
    static bool TryParse(hstring const& text, JsonObject& out) {{
        out = JsonObject{{}};
        if (text.empty()) return false;
        // Minimal parser for {{"role":{{"light":"#RRGGBB","dark":"#RRGGBB"}},...}}
        size_t i = 0;
        auto skip = [&] {{
            while (i < text.size() && (text[i] == L' ' || text[i] == L'\n' || text[i] == L'\r' || text[i] == L'\t' || text[i] == L',' || text[i] == L':' || text[i] == L'{{' || text[i] == L'}}')) ++i;
        }};
        auto readStr = [&]() -> std::optional<hstring> {{
            skip();
            if (i >= text.size() || text[i] != L'"') return std::nullopt;
            ++i;
            size_t start = i;
            while (i < text.size() && text[i] != L'"') ++i;
            if (i >= text.size()) return std::nullopt;
            hstring s = text.substr(start, i - start);
            ++i;
            return s;
        }};
        while (auto role = readStr()) {{
            auto k1 = readStr();
            auto v1 = readStr();
            auto k2 = readStr();
            auto v2 = readStr();
            if (!k1 || !v1 || !k2 || !v2) break;
            auto pair = std::make_shared<JsonObject>();
            pair->strings[*k1] = *v1;
            pair->strings[*k2] = *v2;
            out.entries.push_back({{*role, pair}});
        }}
        return !out.entries.empty();
    }}
}};
}}
}}

struct BoxedValue;
namespace media {{
struct SolidColorBrushImpl {{
    winrt::Windows::UI::Color color{{255, 0, 0, 0}};
    double opacity = 1.0;
}};
struct SolidColorBrush {{
    std::shared_ptr<SolidColorBrushImpl> impl;
    SolidColorBrush() : impl(std::make_shared<SolidColorBrushImpl>()) {{}}
    SolidColorBrush(std::nullptr_t) : impl(nullptr) {{}}
    explicit SolidColorBrush(winrt::Windows::UI::Color c) : impl(std::make_shared<SolidColorBrushImpl>(SolidColorBrushImpl{{c, 1.0}})) {{}}
    explicit operator bool() const {{ return static_cast<bool>(impl); }}
    bool operator==(SolidColorBrush const& other) const {{ return impl == other.impl; }}
    bool operator!=(SolidColorBrush const& other) const {{ return impl != other.impl; }}
    winrt::Windows::UI::Color Color() const {{ return impl->color; }}
    void Color(winrt::Windows::UI::Color c) const {{ impl->color = c; }}
    double Opacity() const {{ return impl->opacity; }}
    void Opacity(double o) const {{ impl->opacity = o; }}
}};
}}

namespace xaml {{
enum class ApplicationTheme {{ Light, Dark }};
struct ResourceDictionary;
}}

struct BoxedValue {{
    std::wstring text;
    winrt::Windows::UI::Color color{{}};
    media::SolidColorBrush brush{{nullptr}};
    std::shared_ptr<xaml::ResourceDictionary> dict;
    template <class T> T try_as() const;
}};

namespace winrt {{
inline BoxedValue box_value(wchar_t const* s) {{ BoxedValue b; b.text = s ? s : L""; return b; }}
inline BoxedValue box_value(std::wstring const& s) {{ BoxedValue b; b.text = s; return b; }}
inline BoxedValue box_value(winrt::Windows::UI::Color c) {{ BoxedValue b; b.color = c; return b; }}
}}

namespace xaml {{
struct ResourceDictionaryImpl {{
    std::map<std::wstring, BoxedValue> items;
    std::map<std::wstring, std::function<BoxedValue()>> aliases;
    std::map<std::wstring, std::shared_ptr<ResourceDictionary>> themes;
    std::vector<std::shared_ptr<ResourceDictionary>> merged;
}};
struct ThemeMap {{
    std::shared_ptr<ResourceDictionaryImpl> impl;
    bool HasKey(BoxedValue const& k) const {{ return impl->themes.count(k.text) != 0; }}
    BoxedValue Lookup(BoxedValue const& k) const {{ BoxedValue b; b.dict = impl->themes.at(k.text); return b; }}
    void Insert(BoxedValue const& k, ResourceDictionary const& d) const;
}};
struct ResourceDictionary {{
    std::shared_ptr<ResourceDictionaryImpl> impl;
    ResourceDictionary() : impl(std::make_shared<ResourceDictionaryImpl>()) {{}}
    ResourceDictionary(std::nullptr_t) : impl(nullptr) {{}}
    explicit operator bool() const {{ return static_cast<bool>(impl); }}
    ThemeMap ThemeDictionaries() const {{ return {{impl}}; }}
    std::vector<ResourceDictionary> MergedDictionaries() const {{
        std::vector<ResourceDictionary> out;
        for (auto const& m : impl->merged) out.push_back(*m);
        return out;
    }}
    bool HasKey(BoxedValue const& k) const {{
        return impl->items.count(k.text) != 0 || impl->aliases.count(k.text) != 0;
    }}
    BoxedValue Lookup(BoxedValue const& k) const {{
        if (auto it = impl->items.find(k.text); it != impl->items.end()) return it->second;
        if (auto it = impl->aliases.find(k.text); it != impl->aliases.end()) return it->second();
        throw winrt::hresult_error{{}};
    }}
    void Insert(BoxedValue const& k, BoxedValue const& v) const {{ impl->items[k.text] = v; }}
    void Insert(BoxedValue const& k, media::SolidColorBrush const& br) const {{
        BoxedValue b; b.brush = br; impl->items[k.text] = b;
    }}
    void Remove(BoxedValue const& k) const {{ impl->items.erase(k.text); }}
}};
inline void ThemeMap::Insert(BoxedValue const& k, ResourceDictionary const& d) const {{
    impl->themes[k.text] = std::make_shared<ResourceDictionary>(d);
}}
struct Application {{
    static inline ResourceDictionary appResources;
    static inline ApplicationTheme appTheme = ApplicationTheme::Light;
    static Application Current() {{ return {{}}; }}
    ResourceDictionary Resources() const {{ return appResources; }}
    ApplicationTheme RequestedTheme() const {{ return appTheme; }}
}};
}}

template <> inline media::SolidColorBrush BoxedValue::try_as<media::SolidColorBrush>() const {{ return brush; }}
template <> inline xaml::ResourceDictionary BoxedValue::try_as<xaml::ResourceDictionary>() const {{
    return dict ? *dict : xaml::ResourceDictionary(nullptr);
}}

constexpr bool kWinUI = true;
namespace Keys {{
inline wchar_t const* PageBackground = L"ApplicationPageBackgroundThemeBrush";
}}
struct Tick {{ int64_t v = 0; int64_t Peek() const {{ return v; }} void Set(int64_t n) {{ v = n; }} }};
inline Tick themeTick;
inline std::map<std::string, std::pair<uint32_t, uint32_t>> customPalette;
inline std::map<std::pair<std::wstring, int>, std::pair<winrt::Windows::UI::Color, double>> savedSystemBrushes;
inline std::map<std::pair<std::wstring, int>, media::SolidColorBrush> appThemeBrushes;
inline void SyncRoleBrushes() {{}}
inline winrt::Windows::UI::Color Rgb(uint32_t rgb, uint8_t alpha = 255) {{
    return winrt::Windows::UI::Color{{alpha, static_cast<uint8_t>(rgb >> 16), static_cast<uint8_t>(rgb >> 8), static_cast<uint8_t>(rgb)}};
}}
inline wchar_t const* RoleKey(std::string_view role) {{
    if (role == "accent") return L"AccentFillColorDefaultBrush";
    if (role == "on_accent") return L"TextOnAccentFillColorPrimaryBrush";
    if (role == "surface.canvas") return L"SolidBackgroundFillColorBaseBrush";
    if (role == "selection.background") return L"SubtleFillColorTertiaryBrush";
    return nullptr;
}}

struct AccentBrush {{{tint_section}

static media::SolidColorBrush LookupAppTheme(wchar_t const* theme, wchar_t const* key) {{
    auto themes = xaml::Application::Current().Resources().ThemeDictionaries();
    auto inner = themes.Lookup(winrt::box_value(theme)).try_as<xaml::ResourceDictionary>();
    assert(inner);
    assert(inner.HasKey(winrt::box_value(key)));
    auto brush = inner.Lookup(winrt::box_value(key)).try_as<media::SolidColorBrush>();
    assert(brush);
    return brush;
}}

static void RunScenario(xaml::ApplicationTheme osTheme) {{
    customPalette.clear();
    savedSystemBrushes.clear();
    appThemeBrushes.clear();
    xaml::Application::appTheme = osTheme;
    xaml::Application::appResources = xaml::ResourceDictionary();

    // Simulate WinUI 3's XamlControlsResources in MergedDictionaries:
    // - Direct SolidColorBrush entries exist independently in Light & Default.
    // - Control-level <StaticResource> aliases resolve against the ACTIVE
    //   ApplicationTheme, reproducing WinUI 3's cross-theme aliasing hazard.
    auto xamlControls = std::make_shared<xaml::ResourceDictionary>();
    xaml::ResourceDictionary sysLight;
    xaml::ResourceDictionary sysDefault;

    media::SolidColorBrush origLightAccent(Rgb(0x005FB8));
    media::SolidColorBrush origDarkAccent(Rgb(0x60CDFF));
    media::SolidColorBrush origLightOnAccent(Rgb(0xFFFFFF));
    media::SolidColorBrush origDarkOnAccent(Rgb(0x000000));
    media::SolidColorBrush origLightSel(Rgb(0x0078D4));
    media::SolidColorBrush origDarkSel(Rgb(0x0078D4));

    sysLight.Insert(winrt::box_value(L"AccentFillColorDefaultBrush"), origLightAccent);
    sysDefault.Insert(winrt::box_value(L"AccentFillColorDefaultBrush"), origDarkAccent);
    sysLight.Insert(winrt::box_value(L"TextOnAccentFillColorPrimaryBrush"), origLightOnAccent);
    sysDefault.Insert(winrt::box_value(L"TextOnAccentFillColorPrimaryBrush"), origDarkOnAccent);
    sysLight.Insert(winrt::box_value(L"AccentFillColorSelectedTextBackgroundBrush"), origLightSel);
    sysDefault.Insert(winrt::box_value(L"AccentFillColorSelectedTextBackgroundBrush"), origDarkSel);

    auto activeOnAccent = [=]() -> BoxedValue {{
        BoxedValue b;
        b.brush = (xaml::Application::appTheme == xaml::ApplicationTheme::Dark) ? origDarkOnAccent : origLightOnAccent;
        return b;
    }};
    auto activeSel = [=]() -> BoxedValue {{
        BoxedValue b;
        b.brush = (xaml::Application::appTheme == xaml::ApplicationTheme::Dark) ? origDarkSel : origLightSel;
        return b;
    }};
    for (wchar_t const* alias : {{
             L"AccentButtonForeground",
             L"AccentButtonForegroundPointerOver",
             L"ToggleSwitchKnobFillOn",
             L"ToggleSwitchKnobFillOnPointerOver",
             L"ToggleSwitchKnobFillOnPressed",
             L"CheckBoxCheckGlyphForegroundChecked",
             L"RadioButtonCheckGlyphFill",
         }}) {{
        sysLight.impl->aliases[alias] = activeOnAccent;
        sysDefault.impl->aliases[alias] = activeOnAccent;
    }}
    sysLight.impl->aliases[L"TextControlSelectionHighlightColor"] = activeSel;
    sysDefault.impl->aliases[L"TextControlSelectionHighlightColor"] = activeSel;

    xamlControls->ThemeDictionaries().Insert(winrt::box_value(L"Light"), sysLight);
    xamlControls->ThemeDictionaries().Insert(winrt::box_value(L"Default"), sysDefault);
    xaml::Application::appResources.impl->merged.push_back(xamlControls);

    // Apply palette with dark accent in Light mode and light accent in Dark mode.
    ApplyPalette(R"({{"accent":{{"light":"#18181C","dark":"#D0D0D8"}},"on_accent":{{"light":"#F8F8FA","dark":"#1E1E1E"}}}})");

    // 1. Base system brushes must remain strictly isolated (no cross-theme clobbering!).
    assert(origLightAccent.Color() == Rgb(0x18181C));
    assert(origDarkAccent.Color() == Rgb(0xD0D0D8));
    assert(origLightOnAccent.Color() == Rgb(0xF8F8FA));
    assert(origDarkOnAccent.Color() == Rgb(0x1E1E1E));

    // 2. App-level ThemeDictionaries must hold distinct brushes for Light vs Dark/Default
    //    across all on_accent control keys.
    for (wchar_t const* key : {{
             L"TextOnAccentFillColorPrimaryBrush",
             L"ToggleSwitchKnobFillOn",
             L"ToggleSwitchKnobFillOnPointerOver",
             L"ToggleSwitchKnobFillOnPressed",
             L"CheckBoxCheckGlyphForegroundChecked",
             L"RadioButtonCheckGlyphFill",
             L"AccentButtonForeground",
             L"AccentButtonForegroundPointerOver",
         }}) {{
        auto lightBrush = LookupAppTheme(L"Light", key);
        auto darkBrush = LookupAppTheme(L"Dark", key);
        auto defaultBrush = LookupAppTheme(L"Default", key);
        assert(lightBrush != darkBrush);
        assert(lightBrush != defaultBrush);
        assert(lightBrush.Color() == Rgb(0xF8F8FA));
        assert(darkBrush.Color() == Rgb(0x1E1E1E));
        assert(defaultBrush.Color() == Rgb(0x1E1E1E));
    }}

    // 3. Clearing the palette restores system brushes and removes app overrides cleanly.
    ApplyPalette("");
    assert(origLightAccent.Color() == Rgb(0x005FB8));
    assert(origDarkAccent.Color() == Rgb(0x60CDFF));
    assert(origLightOnAccent.Color() == Rgb(0xFFFFFF));
    assert(origDarkOnAccent.Color() == Rgb(0x000000));
    assert(appThemeBrushes.empty());

    // 4. Standalone ApplyAccent must also keep Light and Dark on_accent control brushes isolated.
    ApplyAccent(0x18181C, 0xD0D0D8);
    assert(origLightOnAccent.Color() == Rgb(0xFFFFFF));
    assert(origDarkOnAccent.Color() == Rgb(0x0B0B0D));
    assert(LookupAppTheme(L"Light", L"ToggleSwitchKnobFillOn").Color() == Rgb(0xFFFFFF));
    assert(LookupAppTheme(L"Dark", L"ToggleSwitchKnobFillOn").Color() == Rgb(0x0B0B0D));
    assert(LookupAppTheme(L"Default", L"ToggleSwitchKnobFillOn").Color() == Rgb(0x0B0B0D));
}}

int main() {{
    RunScenario(xaml::ApplicationTheme::Light);
    RunScenario(xaml::ApplicationTheme::Dark);
    return 0;
}}
"##
        );

        let dir = std::env::temp_dir().join(format!(
            "bern-theme-brush-isolation-winui3-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("check.cpp");
        let bin = dir.join("check");
        std::fs::write(&src, code).unwrap();
        let compile = std::process::Command::new("c++")
            .args(["-std=c++20", "-Wall", "-Wextra"])
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .expect("c++ should be available to test WinUI theme brush isolation");
        assert!(
            compile.status.success(),
            "compiling theme brush isolation check failed:\n{}",
            String::from_utf8_lossy(&compile.stderr)
        );
        let run = std::process::Command::new(&bin).output().unwrap();
        assert!(
            run.status.success(),
            "theme brush isolation check failed:\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn toggle_switch_collapses_win10_min_width_and_empty_content_spacer() {
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let switch_start = widgets
        .find("controls::ToggleSwitch toggle;")
        .expect("Switch ToggleSwitch branch");
    let switch_end = widgets[switch_start..]
        .find("struct SliderProps")
        .expect("end of Switch")
        + switch_start;
    let body = &widgets[switch_start..switch_end];
    for expected in [
        "toggle.Loaded(",
        "TemplatePart(t, L\"SwitchAreaGrid\")",
        "media::VisualTreeHelper::GetParent(switchArea).try_as<controls::Grid>()",
        "innerGrid.MinWidth(0);",
        "if (!t.OnContent() && !t.OffContent())",
        "cols.Size() >= 3",
        "cols.GetAt(1)",
        "spacer.Width(xaml::GridLength{0, xaml::GridUnitType::Pixel});",
        "spacer.MaxWidth(0);",
    ] {
        assert!(
            body.contains(expected),
            "ToggleSwitch alignment fix missing `{expected}`:\n{body}"
        );
    }
    assert_eq!(
        body.matches("toggle.MinWidth(0);").count(),
        1,
        "duplicate toggle.MinWidth(0) must be removed:\n{body}"
    );
}

#[test]
fn borderless_floating_window_attached_strip_hover_and_text_effect_generate_correctly() {
    use bern_ir::{
        AppInfo, AttachEdge, Binding, Element, Expr, ExprKind, IR_VERSION, Languages, Node,
        Presentation, Prop, SourceLocation, Text, Theme, ThemeMode, WindowCatalog, WindowChrome,
        WindowDef, WindowInitial, WindowResizable, WindowRole,
    };
    use bern_protocol::{LocalizedText, ProtocolDescriptor, Type, TypeTable, Value};
    use std::collections::BTreeMap;

    let make_text = |text: &str, effect: &str| {
        let mut props = BTreeMap::new();
        props.insert(
            "content".into(),
            Prop::Text {
                text: Text::Dynamic {
                    expr: Expr {
                        kind: ExprKind::Literal {
                            value: Value::Text(text.into()),
                        },
                        ty: Type::Text,
                    },
                },
            },
        );
        props.insert(
            "effect".into(),
            Prop::Expr {
                expr: Expr {
                    kind: ExprKind::Literal {
                        value: Value::Text(effect.into()),
                    },
                    ty: Type::Text,
                },
            },
        );
        Node::Element(Element {
            kind: "Text".into(),
            id: None,
            path: "0".into(),
            props,
            template: None,
            children: Vec::new(),
            skeleton: None,
            action: None,
            source: SourceLocation::default(),
        })
    };

    let mini = WindowDef {
        id: "floating_panel".into(),
        title: LocalizedText::new([("en", "Floating Panel")]),
        initial: WindowInitial::Open,
        presentation: Presentation::Auto,
        role: WindowRole::Standard,
        overlay: None,
        width: Some(460.0),
        height: None,
        min_width: Some(320.0),
        min_height: Some(72.0),
        max_width: Some(800.0),
        max_height: Some(240.0),
        resizable: WindowResizable::Horizontal,
        content: make_text("Line one", "outline"),
        sessions: Vec::new(),
        close: None,
        chrome: WindowChrome::Borderless,
        always_on_top: Some(Expr {
            kind: ExprKind::Literal {
                value: Value::Bool(true),
            },
            ty: Type::Bool,
        }),
        skip_taskbar: true,
        backdrop: Some(Expr {
            kind: ExprKind::Literal {
                value: Value::Text("acrylic".into()),
            },
            ty: Type::Text,
        }),
        appearance: Some(Expr {
            kind: ExprKind::Literal {
                value: Value::Text("dark".into()),
            },
            ty: Type::Text,
        }),
        dynamic_height: Some(Expr {
            kind: ExprKind::Literal {
                value: Value::Float(116.0),
            },
            ty: Type::Float,
        }),
        persist_frame: true,
        hover_leave_delay: Some(0.14),
        attach_to: None,
        attach_edge: None,
        attach_gap: 0.0,
        attach_inset: 0.0,
        pass_through: false,
        no_activate: false,
        hide_on_deactivate: None,
        snap_to_edges: None,
        multi: false,
        shown: None,
        immersive: None,
        idle_after: None,
        idle_enabled: None,
        landscape: None,
        keep_screen_on: None,
    };

    let strip = WindowDef {
        id: "top_strip".into(),
        title: LocalizedText::new([("en", "Top Strip")]),
        initial: WindowInitial::Open,
        presentation: Presentation::Auto,
        role: WindowRole::Standard,
        overlay: None,
        width: None,
        height: Some(36.0),
        min_width: None,
        min_height: Some(32.0),
        max_width: None,
        max_height: None,
        resizable: WindowResizable::None,
        content: make_text("Controls", "shadow"),
        sessions: Vec::new(),
        close: None,
        chrome: WindowChrome::Borderless,
        always_on_top: None,
        skip_taskbar: true,
        backdrop: Some(Expr {
            kind: ExprKind::Literal {
                value: Value::Text("acrylic".into()),
            },
            ty: Type::Text,
        }),
        appearance: None,
        dynamic_height: None,
        persist_frame: false,
        hover_leave_delay: None,
        attach_to: Some("floating_panel".into()),
        attach_edge: Some(AttachEdge::Top),
        attach_gap: 6.0,
        attach_inset: 8.0,
        pass_through: true,
        no_activate: true,
        hide_on_deactivate: None,
        snap_to_edges: None,
        multi: false,
        shown: Some(Expr {
            kind: ExprKind::Binding {
                binding: Binding::Window {
                    field: "hovered".into(),
                },
            },
            ty: Type::Bool,
        }),
        immersive: None,
        idle_after: None,
        idle_enabled: None,
        landscape: None,
        keep_screen_on: None,
    };

    let app = Application {
        ir_version: IR_VERSION,
        app: AppInfo {
            id: "demo_float".into(),
            name: LocalizedText::new([("en", "Demo Float")]),
            bundle_id: "com.example.demofloat".into(),
            version: "0.1.0".into(),
            icon: None,
            platform_icons: BTreeMap::new(),
            dark_icon: None,
            dark_platform_icons: BTreeMap::new(),
            titlebar_icon: None,
            dark_titlebar_icon: None,
            alternate_icons: BTreeMap::new(),
            publisher: None,
            files_folder: false,
            cleartext_http: false,
            background_audio: false,
            overlays: false,
            photos: false,
            local_network: false,
            opens: Vec::new(),
        },
        languages: Languages {
            default: "en".into(),
            supported: vec!["en".into()],
            strict: true,
        },
        theme: Theme {
            mode: ThemeMode::System,
            brand_seed: None,
            dynamic_color: false,
        },
        protocol: ProtocolDescriptor {
            descriptor_version: 1,
            namespace: "demo_float".into(),
            version: 1,
            types: TypeTable::default(),
            state: Vec::new(),
            commands: Vec::new(),
            events: Vec::new(),
            modules: Vec::new(),
        },
        types: TypeTable::default(),
        sessions: Vec::new(),
        windows: WindowCatalog {
            handle: "DemoWindows".into(),
            primary: "floating_panel".into(),
            windows: vec![mini, strip],
            accent: None,
            palette: None,
            dynamic_color: None,
            appearance: None,
            icon: None,
            font_family: None,
            menu_bar: None,
            status_item: None,
        },
        players: Vec::new(),
        components: Vec::new(),
        texts: Vec::new(),
        resources: Vec::new(),
        layouts: None,
        contracts: Vec::new(),
        style: bern_ir::style::StyleSheet::default(),
        native_files: Vec::new(),
    };

    let generated = bern_backend_winui3::Generator::new(&app).interface();
    for expected in [
        "w.maxWidth = 800.0;",
        "w.maxHeight = 240.0;",
        "w.resizable = 1;",
        "w.borderless = true;",
        "w.alwaysOnTop = [](Ctx const& c) { return Value::Bool(true); };",
        "w.skipTaskbar = true;",
        "w.backdrop = [](Ctx const& c) { return Value::Text(\"acrylic\"); };",
        "w.windowAppearance = [](Ctx const& c) { return Value::Text(\"dark\"); };",
        "w.dynamicHeight = [](Ctx const& c) { return Value::Float(116.0); };",
        "w.persistFrame = true;",
        "w.hoverLeaveDelay = 0.14;",
        "w.attachTo = \"floating_panel\";",
        "w.attachEdge = 1;",
        "w.attachGap = 6.0;",
        "w.attachInset = 8.0;",
        "w.passThrough = true;",
        "w.noActivate = true;",
        "w.shown = [](Ctx const& c) { return c.WindowFlag(\"hovered\"); };",
        ".effect = [](Ctx const& c) { return Value::Text(\"outline\"); }",
        ".effect = [](Ctx const& c) { return Value::Text(\"shadow\"); }",
    ] {
        assert!(
            generated.contains(expected),
            "generated interface missing `{expected}`:\n{generated}"
        );
    }

    // Attached windows never launch independently (`initialOpen` forced false).
    let strip_pos = generated
        .find("w.id = \"top_strip\";")
        .expect("top_strip entry");
    let strip_block = &generated[strip_pos..];
    assert!(
        strip_block.contains("w.initialOpen = false;"),
        "attached window must force initialOpen = false:\n{strip_block}"
    );

    // Runtime templates cover both WinUI 3 and Win10 XAML Islands paths.
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    for expected in [
        "Cell<bool> hovered{false};",
        "if (name == \"hovered\") return Value::Bool(win->attachedHost ? win->attachedHost->hovered.Get() : win->hovered.Get());",
        "Win* attachedHost = nullptr;",
        "std::vector<std::shared_ptr<Win>> attachedChildren;",
    ] {
        assert!(
            core.contains(expected),
            "bern_ui_core.inl missing `{expected}`"
        );
    }

    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    for expected in [
        "Get effect;",
        "WithTextEffect(",
        "if (!props.effect) return shown;",
        "mode == \"shadow\"",
        "mode == \"outline\"",
        "{-1.0, -1.0}, {0.0, -1.0}, {1.0, -1.0}",
    ] {
        assert!(
            widgets.contains(expected),
            "bern_ui_widgets.inl missing `{expected}`"
        );
    }

    let windows_inl = include_str!("../templates/cpp/bern_ui_windows.inl");
    for expected in [
        "presenter.SetBorderAndTitleBar(false, false);",
        "WS_POPUP | WS_CLIPCHILDREN",
        "DwmSetWindowAttribute(hwnd, 33, &pref, sizeof(pref));",
        "BeginPointerWindowDrag(*w);",
        "FlushWindowPosToWinUI(w.hwnd);",
        "BorderlessHitTest(",
        "SyncBorderlessResizeRegions(",
        "PlaceBorderlessEdgeBars(",
        "SetWindowPos(w->hwnd, nullptr, 0, 0, curW, newH, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);",
        "ApplyAlwaysOnTop(",
        "IsShownInSwitchers(false);",
        "Win10Backdrop",
        "SetWindowCompositionAttribute",
        "ACCENT_ENABLE_ACRYLICBLURBEHIND",
        "ACCENT_ENABLE_BLURBEHIND",
        "ACCENT_DISABLED",
        "DwmExtendFrameIntoClientArea",
        "FrameRegPath(",
        "AllowsPersistedHeight(",
        "AllowsPersistedMaximize(",
        "RecordNormalOuterRect(",
        "RegCreateKeyExW(",
        "RegSetValueExW(",
        "MonitorFromRect(",
        "OpenAttachedWindows(",
        "RepositionAttached(",
        "CloseAttachedWindows(",
        "GWLP_HWNDPARENT",
        "WS_EX_NOACTIVATE",
        "WS_EX_TRANSPARENT",
        "SW_SHOWNOACTIVATE",
        "kHoverLeaveTimerId",
        "SetTimer(win.hwnd, kHoverLeaveTimerId, delayMs, nullptr);",
        "TrackMouseEvent(&tme)",
    ] {
        assert!(
            windows_inl.contains(expected),
            "bern_ui_windows.inl missing `{expected}`"
        );
    }
}

/// A controlled input whose change writes back to its session draft field
/// must emit `c.Write(Field{<session_index>, <field>}, ...)` rather than an
/// unqualified `SetDraft` with a string session name.
#[test]
fn controlled_session_field_writes_via_ctx_write() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[session]
pub struct ShortcutDraft {
    pub key: String,
}

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows, #[session] draft: ShortcutDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Shortcuts" }, initial: open) {
                ShortcutInput(
                    id: key_input,
                    label: tr! { "en" => "Shortcut" },
                    current: draft.key,
                ) => draft.key.set(draft.key)
            }
        }
    }
}
"#;
    let (problems, files) = generate_inline("shortcut-session-write", ui, "", &[]);
    assert!(problems.is_empty(), "{problems:?}");
    let app_ui = generated_text(&files, "app/app_ui.inl");
    assert!(
        app_ui.contains(".change = [](Ctx const& c, Value const& v) { c.Write(Field{0, 0}, v); }"),
        "expected c.Write(Field{{0, 0}}, v) in generated app_ui.inl:\n{app_ui}"
    );
    assert!(
        !app_ui.contains("SetDraft("),
        "generated app_ui.inl must not emit unqualified SetDraft:\n{app_ui}"
    );
}

#[test]
fn reorderable_reuses_keyed_rows_and_images_update_without_teardown_flash() {
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");

    // 1. B::Reorderable keyed row reuse and minimal visual-tree updates.
    let reorder_start = widgets
        .find("inline void Reorderable(")
        .expect("Reorderable definition");
    let reorder_end = widgets[reorder_start..]
        .find("struct BottomSheetProps")
        .map(|offset| reorder_start + offset)
        .expect("end of Reorderable");
    let reorder = &widgets[reorder_start..reorder_end];

    assert!(
        !reorder.contains("host.Children().Clear()"),
        "Reorderable must not clear host.Children() on every list update:\n{reorder}"
    );
    for expected in [
        "Cell<Value> value;",
        "std::shared_ptr<int64_t> index;",
        "auto rowsByKey = std::make_shared<std::unordered_map<std::string, std::shared_ptr<Row>>>();",
        "auto orderedRows = std::make_shared<std::vector<std::shared_ptr<Row>>>();",
        "existing->value.Set(list[i]);",
        "*existing->index = static_cast<int64_t>(i);",
        "existing->divider.Visibility(i > 0 ? xaml::Visibility::Visible : xaml::Visibility::Collapsed);",
        "if (orderChanged)",
        "int64_t idx = *indexCell;",
        "drag->target = *indexCell;",
        "WithLocal(varName, [cell] { return cell.Get(); })",
        "g.ReleasePointerCaptures();",
        "if (r && r->cancelDrag) r->cancelDrag();",
    ] {
        assert!(
            reorder.contains(expected),
            "Reorderable missing `{expected}`:\n{reorder}"
        );
    }

    // 2. ShowLater must not cache empty bytes, while still clearing stale frames on read failure.
    let show_later_start = widgets
        .find("inline winrt::fire_and_forget ShowLater(")
        .expect("ShowLater definition");
    let show_later_end = widgets[show_later_start..]
        .find("inline void ShowRead(")
        .map(|offset| show_later_start + offset)
        .expect("end of ShowLater");
    let show_later = &widgets[show_later_start..show_later_end];
    for expected in [
        "if (!bytes->empty() && (key.starts_with(L\"url:\") || key.starts_with(L\"served:\"))) Recent::Keep(key, bytes);",
        "MountPlaceholder(frame, ctx, placeholder, true);",
        "ClearPictureFrame(frame);",
    ] {
        assert!(
            show_later.contains(expected),
            "ShowLater missing `{expected}`:\n{show_later}"
        );
    }
    assert!(
        !show_later.contains("if (!HasPresentedPicture(frame))"),
        "ShowLater must clear stale frame on explicit read failure:\n{show_later}"
    );

    // 3. SDR image updates swap the existing Image.Source in place when possible.
    let present_start = widgets
        .find("inline void PresentImageSource(")
        .expect("PresentImageSource definition");
    let present_end = widgets[present_start..]
        .find("inline PictureProps DecodePropsFor(")
        .map(|offset| present_start + offset)
        .expect("end of PresentImageSource");
    let present = &widgets[present_start..present_end];
    for expected in [
        "if (!props.fadeIn && HasPresentedPicture(frame) && frame.Children().Size() == 1)",
        "frame.Children().GetAt(0).try_as<controls::Image>()",
        "existing.Source(source);",
    ] {
        assert!(
            present.contains(expected),
            "PresentImageSource missing `{expected}`:\n{present}"
        );
    }
    for expected in [
        "PresentImageSource(frame, bitmap, props, label, false, owner);",
        "PresentImageSource(frame, wb, props, label, false, owner);",
        "PresentImageSource(frame, source, props, label, false, owner);",
    ] {
        assert!(
            widgets.contains(expected),
            "bern_ui_widgets.inl missing `{expected}`"
        );
    }
}

#[test]
fn win10_islands_dark_theme_brushes_and_focused_text_controls_are_isolated() {
    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let core = include_str!("../templates/cpp/bern_ui_core.inl");

    // 1. ResolvedRoleColor and ColorOf fall back to SystemRoleColor on !kWinUI.
    let resolved_start = motion
        .find("inline winrt::Windows::UI::Color ResolvedRoleColor(")
        .expect("ResolvedRoleColor definition");
    let resolved_end = motion[resolved_start..]
        .find("inline media::SolidColorBrush RoleBrush(")
        .map(|offset| resolved_start + offset)
        .expect("end of ResolvedRoleColor");
    let resolved = &motion[resolved_start..resolved_end];
    assert!(
        resolved.contains(
            "if (!kWinUI)\n        if (auto color = SystemRoleColor(role, dark)) return *color;"
        ),
        "ResolvedRoleColor must fall back to SystemRoleColor on !kWinUI:\n{resolved}"
    );

    // 2. ApplyThemeBrushSide and ApplyThemeBrushPair must not mutate OS-theme
    // Application.Current.Resources.Lookup(key) in place on !kWinUI.
    let pair_start = motion
        .find("inline void ApplyThemeBrushSide(")
        .expect("ApplyThemeBrushSide definition");
    let pair_end = motion[pair_start..]
        .find("inline void ApplyAccentBrushes(")
        .map(|offset| pair_start + offset)
        .expect("end of ApplyThemeBrushPair");
    let pair_fn = &motion[pair_start..pair_end];
    assert!(
        !pair_fn.contains("Application::Current().RequestedTheme()"),
        "ApplyThemeBrushSide/Pair must not mutate brushes by OS Application.RequestedTheme:\n{pair_fn}"
    );
    assert!(
        !pair_fn.contains("resources.Lookup(boxed)"),
        "ApplyThemeBrushSide/Pair must not mutate shared UWP brushes via resources.Lookup:\n{pair_fn}"
    );
    assert!(
        pair_fn.contains("EnsureAppThemeBrush(resources, key, 0, lightColor, opacity);")
            && pair_fn.contains("EnsureAppThemeBrush(resources, key, 1, darkColor, opacity);"),
        "ApplyThemeBrushPair must populate isolated Light and Dark theme dictionaries:\n{pair_fn}"
    );

    let ensure_start = motion
        .find("inline media::SolidColorBrush EnsureAppThemeBrush(")
        .expect("EnsureAppThemeBrush definition");
    let ensure_end = motion[ensure_start..]
        .find("inline void RemoveAppThemeBrush(")
        .map(|offset| ensure_start + offset)
        .expect("end of EnsureAppThemeBrush");
    let ensure_fn = &motion[ensure_start..ensure_end];
    assert!(
        ensure_fn.contains("if (!kWinUI && resources.HasKey(boxedKey))"),
        "EnsureAppThemeBrush must clear shadowing top-level keys on !kWinUI:\n{ensure_fn}"
    );

    // 3. TintBrushes returns a dedicated systemTint table on !kWinUI with
    // control-level UWP accent & on_accent keys, without touching global
    // SystemControlHighlightAltChromeWhiteBrush or UWP RadioButton inner fill.
    let tint_start = motion
        .find("inline std::vector<AccentBrush> const& TintBrushes()")
        .expect("TintBrushes definition");
    let tint_end = motion[tint_start..]
        .find("inline winrt::Windows::UI::Color Shade(")
        .map(|offset| tint_start + offset)
        .expect("end of TintBrushes");
    let tint_fn = &motion[tint_start..tint_end];
    let sys_start = tint_fn
        .find("static std::vector<AccentBrush> const systemTint{")
        .expect("systemTint table");
    let sys_tint = &tint_fn[sys_start..];
    assert!(
        sys_tint.contains("return kWinUI ? winui : systemTint;"),
        "TintBrushes must return systemTint on !kWinUI:\n{sys_tint}"
    );
    for forbidden in [
        r#"L"SystemControlHighlightAltChromeWhiteBrush""#,
        r#"L"RadioButtonOuterEllipseCheckedFill""#,
        r#"L"RadioButtonCheckGlyphFill""#,
    ] {
        assert!(
            !sys_tint.contains(forbidden),
            "systemTint must not override `{forbidden}`:\n{sys_tint}"
        );
    }
    for expected in [
        r#"{L"ToggleButtonBackgroundChecked", 0, 0}"#,
        r#"{L"ToggleButtonBackgroundCheckedPointerOver", 0, 0, 0.9}"#,
        r#"{L"ToggleButtonBackgroundCheckedPressed", 0, 0, 0.8}"#,
        r#"{L"ToggleButtonForegroundChecked", 0, 0, 1, true}"#,
        r#"{L"ToggleButtonForegroundCheckedPointerOver", 0, 0, 1, true}"#,
        r#"{L"ToggleButtonForegroundCheckedPressed", 0, 0, 0.7, true}"#,
        r#"{L"ToggleSwitchFillOn", 0, 0}"#,
        r#"{L"ToggleSwitchStrokeOn", 0, 0}"#,
        r#"{L"ToggleSwitchKnobFillOn", 0, 0, 1, true}"#,
        r#"{L"ToggleSwitchKnobFillOnPointerOver", 0, 0, 1, true}"#,
        r#"{L"ToggleSwitchKnobFillOnPressed", 0, 0, 1, true}"#,
        r#"{L"CheckBoxCheckBackgroundFillChecked", 0, 0}"#,
        r#"{L"CheckBoxCheckGlyphForegroundChecked", 0, 0, 1, true}"#,
        r#"{L"CheckBoxCheckGlyphForegroundIndeterminate", 0, 0, 1, true}"#,
        r#"{L"RadioButtonOuterEllipseCheckedStroke", 0, 0}"#,
        r#"{L"SliderTrackValueFill", 0, 0}"#,
        r#"{L"SliderThumbBackground", 0, 0}"#,
        r#"{L"ProgressBarForeground", 0, 0}"#,
        r#"{L"ProgressRingForegroundThemeBrush", 0, 0}"#,
        r#"{L"HyperlinkButtonForeground", -2, 3}"#,
        r#"{L"TextControlBorderBrushFocused", 0, 0}"#,
    ] {
        assert!(
            sys_tint.contains(expected),
            "systemTint missing `{expected}`:\n{sys_tint}"
        );
    }

    // 4. ApplyPalette skips control.thumb on !kWinUI, writes the complete
    // focused TextControl brush set, and MakeCapsuleSegments binds live role
    // brushes under hasRuntimePalette.
    let palette_start = motion
        .find("inline void ApplyPalette(")
        .expect("ApplyPalette definition");
    let palette_end = motion[palette_start..]
        .find("inline std::optional<Paint> PairOf(")
        .map(|offset| palette_start + offset)
        .expect("end of ApplyPalette");
    let palette_fn = &motion[palette_start..palette_end];
    for expected in [
        r#"if (kWinUI || role != "control.thumb") applyKey(RoleKey(role), pair);"#,
        r#"applyKey(L"TextControlBackgroundFocused", bg);"#,
        r#"applyKey(L"TextControlForegroundFocused", fg);"#,
        r#"applyKey(L"TextControlPlaceholderForegroundFocused","#,
        r#"applyKey(L"TextControlButtonForeground","#,
        r#"applyKey(L"TextControlButtonForegroundPointerOver", fg);"#,
        r#"applyKey(L"TextControlButtonForegroundPressed", fg, 0.7);"#,
    ] {
        assert!(
            palette_fn.contains(expected),
            "ApplyPalette missing `{expected}`:\n{palette_fn}"
        );
    }

    let capsule_start = widgets
        .find("inline Segments MakeCapsuleSegments(")
        .expect("MakeCapsuleSegments definition");
    let capsule_end = widgets[capsule_start..]
        .find("inline Segments MakeSegments(")
        .map(|offset| capsule_start + offset)
        .expect("end of MakeCapsuleSegments");
    let capsule = &widgets[capsule_start..capsule_end];
    assert!(
        capsule.contains(r#"if (hasRuntimePalette)"#)
            && capsule.contains(r#"Paint{"control.thumb"}"#)
            && capsule.contains(r#"Paint{"control.border"}"#),
        "MakeCapsuleSegments must bind live control.thumb/control.border under hasRuntimePalette:\n{capsule}"
    );

    // 5. Styles::MakeSubtle routes both kWinUI and !kWinUI through isolated
    // per-theme brushes (no detached <StaticResource> evaluation) while keeping
    // the exact Windows 10 !kWinUI hover/press RGBA fallbacks.
    let subtle_start = motion
        .find("inline void MakeSubtle(xaml::FrameworkElement const& element)")
        .expect("MakeSubtle definition in bern_ui_motion.inl");
    let subtle_end = motion[subtle_start..]
        .find("inline void MakeCritical(")
        .map(|offset| subtle_start + offset)
        .expect("end of MakeSubtle");
    let subtle = &motion[subtle_start..subtle_end];
    for expected in [
        "ApplyIsolatedThemeBrushes(element,",
        "{0x1E, 0xFF, 0xFF, 0xFF}",
        "{0x33, 0xFF, 0xFF, 0xFF}",
        "{0x14, 0x00, 0x00, 0x00}",
        "{0x28, 0x00, 0x00, 0x00}",
        r#"L"SubtleFillColorSecondaryBrush""#,
        r#"L"SubtleFillColorTertiaryBrush""#,
    ] {
        assert!(
            subtle.contains(expected),
            "MakeSubtle missing `{expected}`:\n{subtle}"
        );
    }
    assert!(
        !subtle.contains("<StaticResource") && !core.contains("LightweightXaml("),
        "MakeSubtle must not rely on detached <StaticResource> / LightweightXaml"
    );
}

#[test]
fn win10_islands_caption_buttons_mount_order_modals_and_popovers() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let features = include_str!("../templates/cpp/bern_ui_features.inl");

    // 1. MakeCaptionButtons uses theme-isolated concrete SolidColorBrush
    // dictionaries (detached from MakeSubtle) and syncs ShowCaptionTheme.
    let cap_start = windows
        .find("inline void MakeCaptionButtons(Win& win)")
        .expect("MakeCaptionButtons definition");
    let cap_end = windows[cap_start..]
        .find("inline void BuildUnifiedTitleBar(")
        .map(|offset| cap_start + offset)
        .expect("end of MakeCaptionButtons");
    let cap = &windows[cap_start..cap_end];
    assert!(
        !cap.contains("MakeSubtle"),
        "MakeCaptionButtons must not rely on MakeSubtle:\n{cap}"
    );
    for expected in [
        r##"L"#14FFFFFF""##,
        r##"L"#0EFFFFFF""##,
        r##"L"#FFFFFFFF""##,
        r##"L"#C8FFFFFF""##,
        r##"L"#0F000000""##,
        r##"L"#0A000000""##,
        r##"L"#FF000000""##,
        r##"L"#A0000000""##,
        r##"L"#FFE81123""##,
        r##"L"#FFF1707A""##,
        "ShowCaptionTheme(win);",
    ] {
        assert!(
            cap.contains(expected),
            "MakeCaptionButtons missing `{expected}`:\n{cap}"
        );
    }

    // 2. Mount() runs FollowTheme(win, ctx) before def.render(...) so initial
    // ThemeDictionaries and window theme are established before controls mount.
    let mount_start = windows
        .find("inline void Mount(std::shared_ptr<Win> const& win,")
        .expect("Mount definition");
    let mount_end = windows[mount_start..]
        .find("inline winrt::fire_and_forget ShowSheet(")
        .map(|offset| mount_start + offset)
        .expect("end of Mount");
    let mount = &windows[mount_start..mount_end];
    let follow_pos = mount
        .find("FollowTheme(win, ctx);")
        .expect("FollowTheme call in Mount");
    let render_pos = mount
        .find("def.render(Parent::Window(content), ctx);")
        .expect("def.render call in Mount");
    assert!(
        follow_pos < render_pos,
        "FollowTheme(win, ctx) must run before def.render in Mount()"
    );
    assert!(
        mount.contains("if (!raw->owner) QueueModalPopupBoundsSync(raw);"),
        "Mount root.SizeChanged must queue modal popup bounds sync for top-level windows"
    );

    // 3. SyncModalSmokeTheme and ApplySystemDialogChrome cover all 4
    // ContentDialog sites (Modal, Alert, OpenDialog, ShowDialog) and FollowTheme.
    for expected in [
        "inline void SyncModalSmokeTheme(",
        "popup.Child().try_as<xaml::Shapes::Rectangle>()",
        "winrt::Windows::UI::Color{0x99, 0x00, 0x00, 0x00}",
        "winrt::Windows::UI::Color{0x99, 0xFF, 0xFF, 0xFF}",
        "inline void ApplySystemDialogChrome(",
        r#"RoleBrush("surface.raised", dark)"#,
        r#"RoleBrush("control.border", dark)"#,
        "dialog.CornerRadius(xaml::CornerRadius{4, 4, 4, 4});",
        "WindowManager::QueueModalPopupBoundsSync(win);",
    ] {
        assert!(
            scene.contains(expected),
            "bern_ui_scene.inl missing `{expected}`"
        );
    }
    for expected in [
        "bool modalPopupSyncQueued = false;",
        "inline void QueueModalPopupBoundsSync(Win* win);",
    ] {
        assert!(
            core.contains(expected),
            "bern_ui_core.inl missing `{expected}`"
        );
    }

    let bounds_start = windows
        .find("inline void SyncModalPopupBounds(Win& win) {")
        .expect("SyncModalPopupBounds definition");
    let bounds_end = windows[bounds_start..]
        .find("#if BERN_WINUI")
        .map(|offset| bounds_start + offset)
        .expect("end of SyncModalPopupBounds");
    let bounds = &windows[bounds_start..bounds_end];
    for expected in [
        "std::abs(curW - roomW) > 0.5",
        "std::abs(curH - roomH) > 0.5",
        "if (changed) el.InvalidateMeasure();",
        "child.try_as<xaml::Shapes::Rectangle>()",
        "child.try_as<controls::ContentDialog>()",
        "win->modalPopupSyncQueued = true;",
        "Host::Post([win, alive]",
    ] {
        assert!(
            bounds.contains(expected),
            "SyncModalPopupBounds/QueueModalPopupBoundsSync missing `{expected}`:\n{bounds}"
        );
    }
    assert!(
        !bounds.contains("UpdateLayout("),
        "SyncModalPopupBounds must never call UpdateLayout():\n{bounds}"
    );
    for expected in [
        "B::ApplySystemDialogChrome(sheet, sheetDark);",
        "B::ApplySystemDialogChrome(win->dialog,",
        "B::SyncModalSmokeTheme((win->owner && win->owner->root) ? win->owner->root : win->root, theme);",
        "B::ApplySystemDialogChrome(dialog, B::IsDark(owner->root));",
        "B::ApplySystemDialogChrome(dialog, B::IsDark(win->root));",
        "QueueModalPopupBoundsSync(ow.get());",
        "QueueModalPopupBoundsSync(w.get());",
    ] {
        assert!(
            windows.contains(expected),
            "bern_ui_windows.inl missing `{expected}`"
        );
    }

    // 4. Popover tracks themeTick and binds live surface.raised / control.border
    // on !BERN_WINUI, and PresenterTheme isolates !BERN_WINUI role brushes
    // without changing Win11 WinUI 3 defaults or ThemedAcrylicBackdrop.
    let popover_start = features
        .find("struct Popover {")
        .expect("Popover definition");
    let popover_end = features[popover_start..]
        .find("struct PopoverButtonProps")
        .map(|offset| popover_start + offset)
        .expect("end of MakePopover");
    let popover = &features[popover_start..popover_end];
    for expected in [
        "int64_t cachedTick = -1;",
        "int64_t tick = themeTick.Peek();",
        "popover->cachedTick != tick",
        "popover->cachedTick = tick;",
        r#"RoleBrush("surface.raised", dark)"#,
        r#"RoleBrush("control.border", dark)"#,
        "controls::Control::BorderBrushProperty()",
        "struct LivePresenterState {",
        "media::AcrylicBrush brush;",
    ] {
        assert!(
            popover.contains(expected),
            "Popover/MakePopover missing `{expected}`:\n{popover}"
        );
    }

    let presenter_start = widgets
        .find("inline xaml::Style PresenterTheme(")
        .expect("PresenterTheme definition");
    let presenter_end = widgets[presenter_start..]
        .find("struct ThemedAcrylicBackdrop")
        .map(|offset| presenter_start + offset)
        .expect("end of PresenterTheme");
    let presenter = &widgets[presenter_start..presenter_end];
    for expected in [
        "int64_t tick = themeTick.Peek();",
        "cache->clear();",
        "#if BERN_WINUI",
        "#else",
        "if (background)",
        r#"RoleBrush("surface.raised", dark)"#,
        "if (border)",
        r#"RoleBrush("control.border", dark)"#,
        r#"RoleBrush("text.primary", dark)"#,
    ] {
        assert!(
            presenter.contains(expected),
            "PresenterTheme missing `{expected}`:\n{presenter}"
        );
    }
}

#[test]
fn winui3_badge_subtle_theme_isolation_and_reorderable_grip_regressions() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");

    // 1. No template uses CornerRadius{999...} (which XAML normalizes into a
    // squished ellipse); Badge uses a Fluent 2 rounded rectangle {4, 4, 4, 4},
    // and Menu's height-less capsule computes radius dynamically on SizeChanged.
    for (name, src) in [
        ("bern_ui_core.inl", core),
        ("bern_ui_motion.inl", motion),
        ("bern_ui_widgets.inl", widgets),
        ("bern_ui_scene.inl", scene),
    ] {
        assert!(
            !src.contains("CornerRadius{999"),
            "{name} must not use CornerRadius{{999...}}"
        );
    }
    let badge_start = widgets
        .find("inline void Badge(Parent const& p, Ctx const& ctx, BadgeProps props)")
        .expect("Badge definition");
    let badge_end = widgets[badge_start..]
        .find("inline winrt::hstring AvatarInitials(")
        .map(|offset| badge_start + offset)
        .expect("end of Badge");
    let badge = &widgets[badge_start..badge_end];
    assert!(
        badge.contains("pill.CornerRadius(xaml::CornerRadius{4, 4, 4, 4});"),
        "Badge must use Fluent 2 rounded rectangle CornerRadius{{4, 4, 4, 4}}:\n{badge}"
    );
    assert!(widgets.contains("MenuWithState(p, ctx, id, label, icon, look, std::move(state));"));
    let menu_start = widgets
        .find("inline void MenuWithState(Parent const& p, Ctx const& ctx,")
        .expect("shared Menu trigger definition");
    let menu_end = widgets[menu_start..]
        .find("controls::MenuFlyout flyout;")
        .map(|offset| menu_start + offset)
        .expect("end of Menu trigger setup");
    let menu = &widgets[menu_start..menu_end];
    assert!(
        menu.contains("else if (look.shape && look.shape->capsule)")
            && menu.contains("plain.SizeChanged(")
            && menu.contains("double r = (std::min)(s.Width, s.Height) * 0.5;"),
        "Menu capsule without explicit height must compute half-dimension radius on SizeChanged:\n{menu}"
    );

    // 2. Styles::MakeSubtle (both kWinUI and !kWinUI), MakeCritical, Segmented
    // capsule buttons, and Picker capsule chips use ApplyIsolatedThemeBrushes
    // (no detached <StaticResource> evaluation) with Default/Dark/Light
    // isolation and live B::hasRuntimePalette / B::RoleBrush integration.
    assert!(
        !core.contains("LightweightXaml(")
            && !core.contains("SubtleXaml(")
            && !widgets.contains("LightweightXaml(")
            && !widgets.contains("SubtleXaml(")
            && !scene.contains("SubtleXaml("),
        "detached LightweightXaml / SubtleXaml helpers must not be used"
    );
    let helper_start = motion
        .find("inline void ApplyIsolatedThemeBrushes(")
        .expect("ApplyIsolatedThemeBrushes definition");
    let helper_end = motion[helper_start..]
        .find("// Shared elements, scroll effects and element decoration")
        .map(|offset| helper_start + offset)
        .expect("end of Styles block in bern_ui_motion.inl");
    let isolated_block = &motion[helper_start..helper_end];
    assert!(
        !isolated_block.contains("<StaticResource"),
        "ApplyIsolatedThemeBrushes/MakeSubtle/MakeCritical must never emit <StaticResource>:\n{isolated_block}"
    );
    for expected in [
        "else if (B::hasRuntimePalette && spec.role)",
        "B::CachedSystemBrushColor(spec.systemKey, true, spec.darkFallback)",
        "B::ApplyThemeBrushMap(element, pairs);",
        "inline void MakeSubtle(xaml::FrameworkElement const& element)",
        "inline void MakeCritical(controls::Button const& button)",
    ] {
        assert!(
            isolated_block.contains(expected),
            "isolated theme brush helpers missing `{expected}`:\n{isolated_block}"
        );
    }
    assert!(
        motion.contains("if (auto hit = LookupSystemBrushColor(systemKey, dark)) color = *hit;"),
        "CachedSystemBrushColor must resolve system brushes via LookupSystemBrushColor"
    );
    assert!(
        motion.contains(r#"for (auto [themeName, dark] : {std::pair{L"Default", true}, std::pair{L"Dark", true}, std::pair{L"Light", false}})"#),
        "ApplyThemeBrushMap must populate explicit Default, Dark, and Light theme dictionaries"
    );

    // 3. Reorderable grip uses a focusable ContentControl (not Button), sets
    // ManipulationModes::None, tracks pointerId, and settles/commits before
    // ReleasePointerCapture so synchronous PointerCaptureLost cannot cancel it.
    let reorder_start = widgets
        .find("inline void Reorderable(Parent const& p, Ctx const& ctx, ReorderableProps props, Build row)")
        .expect("Reorderable definition");
    let reorder_end = widgets[reorder_start..]
        .find("struct BottomSheetProps")
        .map(|offset| reorder_start + offset)
        .expect("end of Reorderable");
    let reorder = &widgets[reorder_start..reorder_end];
    assert!(
        !reorder.contains("controls::Button grip;"),
        "Reorderable grip must not use controls::Button:\n{reorder}"
    );
    for expected in [
        "controls::ContentControl grip;",
        "grip.IsTabStop(true);",
        "grip.ManipulationMode(xaml::Input::ManipulationModes::None);",
        "std::optional<uint32_t> pointerId;",
        "drag->pointerId = args.Pointer().PointerId();",
        "args.Pointer().PointerId() != *drag->pointerId",
    ] {
        assert!(
            reorder.contains(expected),
            "Reorderable missing `{expected}`:\n{reorder}"
        );
    }
    let release_start = reorder
        .find("grip.PointerReleased(")
        .expect("PointerReleased handler in Reorderable");
    let release_end = reorder[release_start..]
        .find("auto weakGrip = winrt::make_weak(grip);")
        .map(|offset| release_start + offset)
        .expect("end of PointerReleased handler");
    let release = &reorder[release_start..release_end];
    let settle_pos = release
        .find("settle(true);")
        .expect("settle(true) in PointerReleased");
    let release_cap_pos = release
        .find("ReleasePointerCapture(args.Pointer());")
        .expect("ReleasePointerCapture in PointerReleased");
    assert!(
        settle_pos < release_cap_pos,
        "settle(true) must run before ReleasePointerCapture in PointerReleased:\n{release}"
    );
}

#[test]
fn winui3_reorderable_holds_landing_and_moves_in_place_without_flicker() {
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let reorder_start = widgets
        .find("inline void Reorderable(Parent const& p, Ctx const& ctx, ReorderableProps props, Build row)")
        .expect("Reorderable definition");
    let reorder_end = widgets[reorder_start..]
        .find("struct BottomSheetProps")
        .map(|offset| reorder_start + offset)
        .expect("end of Reorderable");
    let reorder = &widgets[reorder_start..reorder_end];

    // 1. Reordering existing rows must use UIElementCollection::Move in place
    // (including a single-element minimal Move fast path) and never detach/reinsert
    // existing rows via RemoveAt + InsertAt.
    assert!(
        !reorder.contains("if (children.IndexOf(want, at)) children.RemoveAt(at);"),
        "Reorderable must not detach existing rows with RemoveAt before InsertAt:\n{reorder}"
    );
    for expected in [
        "children.Move(first, last);",
        "children.Move(last, first);",
        "if (at != i) children.Move(at, i);",
        "if (std::abs(move.Y() - targetY) > 0.1) move.Y(targetY);",
        "double hyst = (std::min)(4.0, h * 0.25);",
    ] {
        assert!(
            reorder.contains(expected),
            "Reorderable missing `{expected}`:\n{reorder}"
        );
    }

    // 2. settle(true) with target != idx must hold landingDy and mark drag->pending
    // with a weak-guarded fallback timer instead of resetting transforms before Host::Post.
    let settle_start = reorder
        .find("auto settle = [")
        .expect("settle lambda in Reorderable");
    let settle_end = reorder[settle_start..]
        .find("grip.PointerPressed(")
        .map(|offset| settle_start + offset)
        .expect("end of settle lambda");
    let settle = &reorder[settle_start..settle_end];
    let landing_pos = settle
        .find("double landingDy = 0.0;")
        .expect("landingDy calculation in settle");
    let pending_pos = settle
        .find("drag->pending = true;")
        .expect("drag->pending = true in settle");
    let timer_pos = settle
        .find("Host::After(std::chrono::milliseconds(400),")
        .expect("fallback timer in settle");
    let post_pos = settle
        .find("Host::Post([commitMove, idx, target] { commitMove(idx, target); });")
        .expect("Host::Post commitMove in settle");
    let cancel_reset_pos = settle
        .find("if (rows) resetRowVisuals(*rows);")
        .expect("cancel/no-op resetRowVisuals in settle");
    assert!(
        landing_pos < pending_pos
            && pending_pos < timer_pos
            && timer_pos < post_pos
            && post_pos < cancel_reset_pos,
        "settle must compute landingDy, arm pending+fallback timer, and Host::Post commit before returning (leaving immediate reset only for cancel/no-op):\n{settle}"
    );

    // 3. Reactive::Run must reorder host.Children() first and then atomically clear
    // drag->pending and reset transforms in the same frame.
    let order_pos = reorder
        .find("if (orderChanged)")
        .expect("if (orderChanged) in Reorderable");
    let move_pos = reorder[order_pos..]
        .find("children.Move(")
        .map(|offset| order_pos + offset)
        .expect("children.Move inside orderChanged");
    let pending_clear_pos = reorder[order_pos..]
        .find("if (drag->pending && !drag->on)")
        .map(|offset| order_pos + offset)
        .expect("pending clear after orderChanged");
    let reset_after_move_pos = reorder[pending_clear_pos..]
        .find("resetRowVisuals(nextRows);")
        .map(|offset| pending_clear_pos + offset)
        .expect("resetRowVisuals(nextRows) in pending clear");
    assert!(
        order_pos < move_pos
            && move_pos < pending_clear_pos
            && pending_clear_pos < reset_after_move_pos,
        "Reactive::Run must move children in place before clearing pending transforms in the same frame:\n{}",
        &reorder[order_pos..]
    );
}

#[test]
fn text_align_and_container_max_width_generate_cleanly() {
    let dir = workspace().join("target/bern-test/winui3-align-maxwidth");
    let _ = std::fs::remove_dir_all(&dir);
    let protocol = r#"
#[bern::protocol(namespace = "align_demo", version = 1)]
pub mod align_demo {
    use bern::prelude::*;

    #[value]
    pub struct Entry {
        pub id: String,
        #[content]
        pub title: String,
    }

    #[state]
    pub struct State {
        pub cap: f64,
        pub items: Vec<Entry>,
    }

    #[commands]
    pub trait Commands {
        fn refresh(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use align_demo_protocol::align_demo;

#[component]
pub fn app(app: align_demo::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Align" }, initial: open) {
                Column(max_width: 600, align: center) {
                    Text(content: tr! { "en" => "Default" })
                    Text(content: tr! { "en" => "Leading" }, align: leading)
                    Text(content: tr! { "en" => "Centered" }, align: center)
                    Text(content: tr! { "en" => "Trailing" }, align: trailing)
                    Column(max_width: app.cap) {
                        Text(content: tr! { "en" => "Dynamic cap" })
                    }
                    Row(max_width: 320) {
                        Text(content: tr! { "en" => "Capped row" })
                    }
                    ScrollView(axis: horizontal) {
                        Row(gap: 12, max_width: 520) {
                            ForEach(items: app.items, key: id) |item| {
                                Text(content: item.title)
                            }
                        }
                    }
                }
            }
        }
    }
}
"#;
    for (package, source) in [
        ("align-demo-protocol", protocol),
        ("align-demo-ui", ui),
        ("align-demo-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"align_demo\"\nbundle_id = \"dev.bern.aligndemo\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Align\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"align-demo-protocol\"\nsource = \"align-demo-protocol/src/lib.rs\"\n[engine]\npackage = \"align-demo-core\"\ntype = \"align_demo_core::Engine\"\n[ui]\npackage = \"align-demo-ui\"\nsources = [\"align-demo-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| panic!("{errors:?}"));
    let app = bern_target_api::style::for_platforms(&compiled.app, &["windows"]);
    let generated = bern_backend_winui3::Generator::new(&app).interface();

    for expected in [
        ".align = \"leading\"",
        ".align = \"center\"",
        ".align = \"trailing\"",
        "B::Stack(p, c, {.axis = \"column\", .maxWidth = B::Len(600.0), .align = \"center\"}, ",
        "B::Stack(p, c, {.axis = \"column\", .maxWidth = B::Len(Get([](Ctx const& c) { return c.Engine(0); }))}, ",
        "B::Stack(p, c, {.axis = \"row\", .maxWidth = B::Len(320.0)}, ",
        "B::LazyRow(p, c, {.gap = B::Len(12.0), .maxWidth = B::Len(520.0)}, ",
    ] {
        assert!(
            generated.contains(expected),
            "WinUI 3 generated output missing `{expected}`:\n{generated}"
        );
    }
    // Only the 3 Texts with explicit align + 1 Column(align: center) emit `.align =`.
    assert_eq!(
        generated.matches(".align = ").count(),
        4,
        "Texts without align must not emit .align:\n{generated}"
    );

    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    for (src, needle) in [
        (widgets, "char const* align = nullptr;"),
        (
            widgets,
            "if (align == \"center\") block.TextAlignment(xaml::TextAlignment::Center);",
        ),
        (
            widgets,
            "else if (align == \"trailing\") block.TextAlignment(xaml::TextAlignment::Right);",
        ),
        (
            widgets,
            "else if (align == \"leading\") block.TextAlignment(xaml::TextAlignment::Left);",
        ),
        (
            widgets,
            "if (props.align) over.TextAlignment(block.TextAlignment());",
        ),
        (widgets, "over.TextAlignment(block.TextAlignment());"),
        (widgets, "clone.TextAlignment(main.TextAlignment());"),
        (widgets, "Len maxWidth;"),
        (
            widgets,
            "BindLen(ctx, props.maxWidth, props.animate, [panel](double v) { panel.MaxWidth(v > 0.0 ? v : std::numeric_limits<double>::infinity()); });",
        ),
        (
            features,
            "BindLen(ctx, props.maxWidth, props.animate, [panel](double v) { panel.MaxWidth(v > 0.0 ? v : std::numeric_limits<double>::infinity()); });",
        ),
    ] {
        assert!(src.contains(needle), "WinUI 3 template missing `{needle}`");
    }

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn scroll_view_generates_scroll_to_key_and_scope_icon() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[bern::session]
pub struct JumpDraft {
    pub restore_id: String,
    pub jump_key: i64,
}

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows, #[session] draft: JumpDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Jump" }, initial: open) {
                Column(gap: 8) {
                    IconButton(id: locate, icon: "scope", label: tr! { "en" => "Locate" }) => app.bump()
                    ScrollView(
                        restore_key: draft.restore_id,
                        scroll_to: app.count,
                        scroll_key: draft.jump_key,
                        anchor: 0.35,
                        arrival: nudge,
                    ) {
                        Column(gap: 4) {
                            Text(content: tr! { "en" => "Row" })
                        }
                    }
                    ScrollView(
                        axis: horizontal,
                        scroll_to: app.count,
                        scroll_key: draft.jump_key,
                    ) {
                        Row(gap: 8) {
                            Text(content: tr! { "en" => "Card" })
                        }
                    }
                }
            }
        }
    }
}
"#;
    let (problems, files) = generate_inline("scroll-to-key", ui, "", &[]);
    assert!(problems.is_empty(), "{problems:?}");
    let generated = generated_text(&files, "app/app_ui.inl");
    for expected in [
        r#".icon = "scope""#,
        r#"B::ScrollView(p, c, {.arrival = "nudge", .nudgeMotion = &M_jelly, .anchor = 0.35, .restoreKey = [](Ctx const& c) { return c.Session(0, 0); }, .scrollTo = [](Ctx const& c) { return c.Engine(0); }, .scrollKey = [](Ctx const& c) { return c.Session(0, 1); }},"#,
        r#"B::ScrollView(p, c, {.axis = "horizontal", .nudgeMotion = &M_jelly, .scrollTo = [](Ctx const& c) { return c.Engine(0); }, .scrollKey = [](Ctx const& c) { return c.Session(0, 1); }},"#,
    ] {
        assert!(
            generated.contains(expected),
            "WinUI 3 generated UI lacks `{expected}`:\n{generated}"
        );
    }

    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    for part in [
        "Get scrollTo;",
        "Get scrollKey;",
        "scroll->tracksItems = props.snap || props.position.has_value() || props.page.has_value() || static_cast<bool>(props.scrollTo);",
        "if (props.scrollTo && props.scrollKey)",
        "if (!st->initialized)",
        "if (cancelPositionTravel) cancelPositionTravel();",
        "if (cancelRestorePending) cancelRestorePending();",
        "if (auto item = RevealItem(*scroll, targetKey))",
        "if (nudges) NudgeOnce(item, nudgeMotion);",
        "viewer.RemoveHandler(xaml::UIElement::PointerWheelChangedEvent(), winrt::box_value(wheelCancel));",
        "viewer.RemoveHandler(xaml::UIElement::PointerPressedEvent(), winrt::box_value(pressCancel));",
    ] {
        assert!(features.contains(part), "WinUI 3 template lacks `{part}`");
    }
}

/// `ScrollView` passes `clip` (literal and dynamic) into `ScrollProps` while omitting it by default.
#[test]
fn scroll_view_generates_clip() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[bern::session]
pub struct ClipDraft {
    pub clipped: bool,
}

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows, #[session] draft: ClipDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Clip" }, initial: open) {
                Column {
                    ScrollView(axis: horizontal) {
                        Row { Text(content: tr! { "en" => "Default" }) }
                    }
                    ScrollView(axis: horizontal, clip: true) {
                        Row { Text(content: tr! { "en" => "Clipped" }) }
                    }
                    ScrollView(axis: horizontal, clip: draft.clipped) {
                        Row { Text(content: tr! { "en" => "Dynamic" }) }
                    }
                }
            }
        }
    }
}
"#;
    let (problems, files) = generate_inline("scroll-clip", ui, "", &[]);
    assert!(problems.is_empty(), "{problems:?}");
    let generated = generated_text(&files, "app/app_ui.inl");
    for expected in [
        r#"B::ScrollView(p, c, {.axis = "horizontal", .nudgeMotion = &M_jelly},"#,
        r#"B::ScrollView(p, c, {.axis = "horizontal", .nudgeMotion = &M_jelly, .clip = [](Ctx const& c) { return Value::Bool(true); }},"#,
        r#"B::ScrollView(p, c, {.axis = "horizontal", .nudgeMotion = &M_jelly, .clip = [](Ctx const& c) { return c.Session(0, 0); }},"#,
    ] {
        assert!(
            generated.contains(expected),
            "WinUI 3 generated UI lacks `{expected}`:\n{generated}"
        );
    }
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    for part in ["Get clip;", "if (props.clip)", "clipGeom.Rect("] {
        assert!(features.contains(part), "WinUI 3 template lacks `{part}`");
    }
}

#[test]
fn text_streaming_generates_binding_and_keeps_plain_text_unchanged() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[bern::session]
pub struct StreamDraft {
    pub reply: String,
    pub live: bool,
}

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows, #[session] draft: StreamDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Stream" }, initial: open) {
                Column(gap: 8) {
                    Text(content: draft.reply, streaming: draft.live)
                    Text(content: draft.reply, markdown: true, streaming: true)
                    Text(content: tr! { "en" => "Static" })
                }
            }
        }
    }
}
"#;
    let (problems, files) = generate_inline("text-streaming", ui, "", &[]);
    assert!(problems.is_empty(), "{problems:?}");
    let generated = generated_text(&files, "app/app_ui.inl");
    let text_lines: Vec<&str> = generated
        .lines()
        .filter(|line| line.contains("B::Text("))
        .collect();
    assert_eq!(
        text_lines.len(),
        3,
        "expected 3 B::Text calls:\n{generated}"
    );
    assert!(
        text_lines[0].contains(".streaming = [](Ctx const& c) { return c.Session(0, 1); }"),
        "dynamic streaming Text missing .streaming getter:\n{}",
        text_lines[0]
    );
    assert!(
        text_lines[1].contains(".markdown = true")
            && text_lines[1]
                .contains(".streaming = [](Ctx const& c) { return Value::Bool(true); }"),
        "markdown streaming Text missing .markdown/.streaming:\n{}",
        text_lines[1]
    );
    assert!(
        !text_lines[2].contains(".streaming"),
        "plain Text must not emit .streaming:\n{}",
        text_lines[2]
    );

    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    for part in [
        "Get streaming;",
        "inline void BindStreamingText(",
        "xaml::Documents::Run run;",
        "if (Reduced() || state->slices.empty())",
        "media::CompositionTarget::Rendering(",
        "tb.Inlines().Clear();",
        "if (props.streaming && content)",
    ] {
        assert!(widgets.contains(part), "WinUI 3 template lacks `{part}`");
    }
}

#[test]
fn floating_tool_windows_drag_area_hide_on_deactivate_and_multi_key_generate() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[bern::session]
pub struct PanelDraft {
    pub target_key: String,
    pub auto_hide: bool,
    pub pinned: bool,
}

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows, #[session] draft: PanelDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Column(gap: 8) {
                    Button(id: open_panel, label: tr! { "en" => "Open Panel" }) => windows.panel.open(draft.target_key)
                    Button(id: focus_panel, label: tr! { "en" => "Activate Panel" }) => windows.panel.activate(draft.target_key)
                    Button(id: fs_panel, label: tr! { "en" => "Fullscreen Panel" }) => windows.panel.toggle_fullscreen(draft.target_key)
                    Button(id: open_plain, label: tr! { "en" => "Open Plain" }) => windows.plain_borderless.open()
                }
            }
            Window(
                id: panel,
                title: tr! { "en" => "Tool Panel" },
                initial: closed,
                role: utility,
                chrome: borderless,
                no_activate: true,
                hide_on_deactivate: draft.auto_hide,
                always_on_top: draft.pinned,
                multi: true,
                width: 260,
                height: 320,
            ) {
                Column(gap: 6) {
                    WindowDragArea {
                        Row(gap: 6) {
                            Text(content: window.key)
                            Spacer()
                            Button(id: close_self, label: tr! { "en" => "Close" }) => windows.panel.close(window.key)
                        }
                    }
                    TextInput(id: filter_input, label: tr! { "en" => "Filter" }, value: draft.target_key)
                }
            }
            Window(
                id: plain_borderless,
                title: tr! { "en" => "Plain Borderless" },
                initial: closed,
                chrome: borderless,
                width: 220,
                height: 120,
            ) {
                Column(gap: 4) {
                    Text(content: tr! { "en" => "No explicit drag area" })
                    Button(id: close_plain, label: tr! { "en" => "Close" }) => windows.plain_borderless.close()
                }
            }
        }
    }
}
"#;
    let (problems, files) = generate_inline("floating-tool-windows", ui, "", &[]);
    assert!(problems.is_empty(), "{problems:?}");
    let generated = generated_text(&files, "app/app_ui.inl");

    for expected in [
        "B::WindowDragArea(p, c, [](Parent const& p, Ctx const& c) {",
        r#"c.WindowFlag("key")"#,
        r#"WindowOps::Open(c, "panel", R::AsText(c.Session(0, 0)))"#,
        r#"WindowOps::Activate(c, "panel", R::AsText(c.Session(0, 0)))"#,
        r#"WindowOps::ToggleFullscreen(c, "panel", R::AsText(c.Session(0, 0)))"#,
        r#"WindowOps::Close(c, "panel", R::AsText(c.WindowFlag("key")))"#,
        r#"WindowOps::Open(c, "plain_borderless")"#,
        r#"WindowOps::Close(c, "plain_borderless")"#,
        "w.hasDragArea = true;",
        "w.hideOnDeactivate = [](Ctx const& c) { return R::Truthy(c.Session(0, 1)); };",
        "w.multi = true;",
    ] {
        assert!(
            generated.contains(expected),
            "WinUI 3 generated UI missing `{expected}`:\n{generated}"
        );
    }

    // Only the window declaring `WindowDragArea` sets `w.hasDragArea = true;`.
    assert_eq!(
        generated.matches("w.hasDragArea = true;").count(),
        1,
        "only windows containing WindowDragArea should set hasDragArea:\n{generated}"
    );
    let plain_block = &generated[generated
        .find(r#"w.id = "plain_borderless";"#)
        .expect("plain_borderless WindowDef")..];
    assert!(
        !plain_block.contains("w.hasDragArea"),
        "plain borderless window must not set hasDragArea:\n{plain_block}"
    );

    let base_h = include_str!("../templates/cpp/bern_base.h");
    assert!(
        base_h.contains("BernBuffer bern_window_opened_keyed(BernApp* app, uint32_t kind, uint8_t const* key_ptr, size_t key_len);"),
        "bern_base.h missing bern_window_opened_keyed declaration"
    );

    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    for part in [
        "bool hasDragArea = false;",
        "std::function<bool(Ctx const&)> hideOnDeactivate;",
        "bool multi = false;",
        "std::string key;",
        "bool shownOnce = false;",
        "bool hideOnDeactivateActive = false;",
        "bool hiddenByDeactivate = false;",
        r#"if (name == "key") return Value::Text(win ? win->key : std::string());"#,
        "void ToggleFullscreen(Ctx const& ctx, std::string const& kind, std::string const& key = {});",
        "void Open(Ctx const& ctx, std::string const& kind, std::string const& key = {});",
        "void Activate(Ctx const& ctx, std::string const& kind, std::string const& key = {});",
        "void Close(Ctx const& ctx, std::string const& kind, std::string const& key = {});",
        "inline void WireDragArea(Win* win, xaml::UIElement const& surface);",
    ] {
        assert!(core.contains(part), "bern_ui_core.inl missing `{part}`");
    }

    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    for part in [
        "inline void WindowDragArea(Parent const& p, Ctx const& ctx, Build const& children)",
        "WindowManager::WireDragArea(ctx.win, area);",
    ] {
        assert!(
            features.contains(part),
            "bern_ui_features.inl missing `{part}`"
        );
    }

    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    for part in [
        "if (!def.hasDragArea) WireBackgroundDrag(win);",
        "else WireBorderlessEdgeResize(win);",
        "if (def.noActivate && !def.passThrough) WireNoActivateTextFocus(win);",
        "inline void WireDragArea(Win* rawWin, xaml::UIElement const& surface)",
        "BeginPointerWindowDrag(*rawWin);",
        "surf.CapturePointer(args.Pointer());",
        "PointerCanceledEvent()",
        "case WM_ACTIVATEAPP:",
        "candidate->hiddenByDeactivate = true;",
        "ShowWindow(candidate->hwnd, SW_SHOWNOACTIVATE);",
        "ShowWindow(w->hwnd, SW_SHOWNOACTIVATE);",
        "if (!win->shownOnce && win->window) {",
        "win->window.AppWindow().Show(false);",
        "std::string const effectiveKey = def.multi ? key : std::string();",
        "SetWindowLongPtrW(win.hwnd, GWLP_HWNDPARENT, reinterpret_cast<LONG_PTR>(primaryHwnd));",
        "if (win.Def().noActivate) {",
        "ShowWindow(win.hwnd, SW_SHOWNOACTIVATE);",
        "bern_window_opened_keyed(Host::handle, static_cast<uint32_t>(kind),",
        "inline std::shared_ptr<Win> FindKeyed(int kind, std::string const& key)",
        "inline std::shared_ptr<Win> NamedOrKeyed(std::string const& target, std::string const& key)",
        "if (!reader.AtEnd() && reader.U8() != 0) key = reader.Text();",
    ] {
        assert!(
            windows.contains(part),
            "bern_ui_windows.inl missing `{part}`"
        );
    }
    assert!(
        !windows.contains("SendMessageW(w->hwnd, WM_NCLBUTTONDOWN, HTCAPTION")
            && !windows.contains("SendMessageW(rawWin->hwnd, WM_NCLBUTTONDOWN, HTCAPTION"),
        "WinUI 3 XAML pointer handlers must not synchronously send WM_NCLBUTTONDOWN(HTCAPTION)"
    );
    assert!(
        !windows.contains("ShowWindow(candidate->hwnd, candidate->Def().noActivate ? SW_SHOWNOACTIVATE : SW_SHOW);"),
        "WM_ACTIVATEAPP reactivation must never steal focus via SW_SHOW"
    );
    assert!(
        !windows
            .contains("ShowWindow(w->hwnd, w->Def().noActivate ? SW_SHOWNOACTIVATE : SW_SHOW);"),
        "hideOnDeactivate recovery must never steal focus via SW_SHOW"
    );
    assert!(
        windows
            .matches("std::string const effectiveKey = def.multi ? key : std::string();")
            .count()
            >= 5,
        "Open, Close, Activate, ToggleFullscreen, and NamedOrKeyed must normalize effectiveKey by def.multi"
    );
}

#[test]
fn animated_webp_runtime_hooks_are_wired() {
    let base = include_str!("../templates/cpp/bern_base.h");
    for part in [
        "struct BernAnimatedPicture {",
        "bool bern_animated_webp_is(uint8_t const* data, size_t len);",
        "bool bern_animated_webp_decode(uint8_t const* data, size_t len, uint32_t max_side, BernAnimatedPicture* out);",
        "void bern_animated_webp_free(BernAnimatedPicture picture);",
    ] {
        assert!(base.contains(part), "bern_base.h missing `{part}`");
    }

    let drawing = include_str!("../templates/cpp/bern_ui_drawing.inl");
    assert!(
        drawing.contains("if (bern_animated_webp_is(bytes, size)) return true;"),
        "bern_ui_drawing.inl Decodable must accept animated WebP"
    );

    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    for part in [
        "struct AnimatedWebpBuffer {",
        "struct AnimatedWebpPlayer : std::enable_shared_from_this<AnimatedWebpPlayer> {",
        "inline void StopAnimatedWebp(controls::Grid const& frame)",
        "inline bool PresentAnimatedWebp(",
        "inline winrt::fire_and_forget DecodeAnimatedWebp(",
        "bool const animatedWebp = props.blur < 4.0 && bern_animated_webp_is(bytes->data(), bytes->size());",
        "bool animatedWebp = picture.blur < 4.0 && !bytes->empty() && bern_animated_webp_is(bytes->data(), bytes->size());",
    ] {
        assert!(
            widgets.contains(part),
            "bern_ui_widgets.inl missing `{part}`"
        );
    }
}

/// A `Stack` inside a `SplitView` detail pane (or carrying a `PopoverButton`
/// whose flyout body references an `under_bars: true` component) must never be
/// misclassified as a full-window covering overlay (`covers = true`), while a
/// full-window overlay `Stack` outside `SplitView` with its own `Toolbar` and
/// `under_bars` backdrop must keep `.covers = true`.
#[test]
fn split_detail_stack_and_popover_do_not_trigger_window_covers() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[bern::value]
pub enum Section {
    #[label(tr! { "en" => "Home" })]
    Home,
    #[label(tr! { "en" => "Chat" })]
    Chat,
}

#[bern::session]
pub struct ShellDraft {
    pub section: Section,
    pub overlay: bool,
    pub alt: bool,
}

#[component]
pub fn backdrop_page(app: inline_app::Client) -> impl View {
    ui! {
        Stack(under_bars: true) {
            Text(content: tr! { "en" => "Backdrop" })
        }
    }
}

#[component]
pub fn popover_host_page(app: inline_app::Client) -> impl View {
    ui! {
        Stack {
            Toolbar {
                Spacer
                PopoverButton(id: pop, label: tr! { "en" => "Quick" }) {
                    backdrop_page(app: app)
                }
            }
            Text(content: tr! { "en" => "Host" })
        }
    }
}

#[component]
pub fn detail_toolbar(app: inline_app::Client) -> impl View {
    ui! {
        Toolbar {
            Spacer
            PopoverButton(id: quick, label: tr! { "en" => "Quick" }) {
                backdrop_page(app: app)
            }
            Button(id: open, label: tr! { "en" => "Open" }) => app.bump()
        }
    }
}

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows, #[session] draft: ShellDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Shell" }, initial: open, chrome: unified) {
                Stack {
                    if draft.alt {
                        popover_host_page(app: app)
                    } else {
                        SplitView {
                            Sidebar(id: nav, selection: draft.section) {
                                SidebarItem(value: Section::Home, label: tr! { "en" => "Home" }, icon: "house")
                                SidebarItem(value: Section::Chat, label: tr! { "en" => "Chat" }, icon: "calendar")
                            }
                            Detail(titled: false) {
                                if draft.section == Section::Chat {
                                    Text(content: tr! { "en" => "Chat" })
                                } else {
                                    Stack {
                                        detail_toolbar(app: app)
                                        backdrop_page(app: app)
                                    }
                                }
                            }
                        }
                    }
                    if draft.overlay {
                        Stack {
                            Toolbar {
                                Button(id: close, label: tr! { "en" => "Close" }) => app.bump()
                            }
                            backdrop_page(app: app)
                        }
                    }
                }
            }
        }
    }
}
"#;
    let (problems, files) = generate_inline("split-detail-covers", ui, "", &[]);
    assert!(problems.is_empty(), "{problems:?}");
    let generated = generated_text(&files, "app/app_ui.inl");

    // Extract the `popover_host_page` component function body and verify
    // `PopoverButton` does not leak `backdrop_page`'s `under_bars` into the
    // enclosing `Stack`.
    let popover_fn = generated
        .split("static void c_popover_host_page(")
        .nth(1)
        .and_then(|rest| rest.split("\nstatic void ").next())
        .expect("missing c_popover_host_page");
    assert!(
        !popover_fn.contains(".covers = true"),
        "PopoverButton subtree must not leak under_bars to trigger .covers:\n{popover_fn}"
    );

    // Exactly one `Stack` in the whole window should be `.covers = true`: the
    // full-window overlay sibling outside `SplitView`, NOT the `Stack` inside
    // `SplitView::Detail`.
    let covers_count = generated.matches(".covers = true").count();
    assert_eq!(
        covers_count, 1,
        "expected only the full-window overlay Stack outside SplitView to emit .covers = true:\n{generated}"
    );
}

/// Runtime `Ctx::inShell` guards keep nested `Stack` layers inside `SplitView`,
/// `Tabs`, `Modal`, `BottomSheet`, and popovers (including across component
/// boundaries) from hiding the window title bar or moving the host behind it.
#[test]
fn winui3_shell_and_overlay_runtime_guards_prevent_nested_covers() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    for part in [
        "bool inShell = false;",
        "Ctx WithShell() const { auto child = *this; child.inShell = true; return child; }",
    ] {
        assert!(core.contains(part), "bern_ui_core.inl missing `{part}`");
    }

    let structure = include_str!("../templates/cpp/bern_ui_structure.inl");
    for part in [
        "auto inner = ctx.WithShell();",
        "detail(Parent::Of(content), ctx.WithPage(page).WithShell());",
        "build(region, ctx.WithShell().WithShown(pageShown).WithPageSurfaces(surfaces));",
        "accessory.build(Parent::Of(row), ctx.WithShell());",
    ] {
        assert!(
            structure.contains(part),
            "bern_ui_structure.inl missing `{part}`"
        );
    }

    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");
    for part in [
        "modalCtx.inShell = true;",
        "if (results) results(Parent::Aligned(list, xaml::HorizontalAlignment::Stretch, std::nullopt), ctx.WithShell());",
    ] {
        assert!(scene.contains(part), "bern_ui_scene.inl missing `{part}`");
    }

    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    assert!(
        features.contains("inner.inShell = true;"),
        "bern_ui_features.inl MakePopover must set inner.inShell = true"
    );

    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    for part in [
        "results(rows, ctx.WithShell());",
        "bool const covers = props.covers && !ctx.inShell;",
        "bool const windowUnderBars = props.underBars && !ctx.inShell;",
        "if ((windowUnderBars || covers) && ctx.win)",
        "if (!windowUnderBars && !ctx.inShell && ctx.win)",
        "children(Parent::Of(body), ctx.WithShell());",
    ] {
        assert!(
            widgets.contains(part),
            "bern_ui_widgets.inl missing `{part}`"
        );
    }
}

#[test]
fn keep_below_bars_preserves_nested_under_bars_layers() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");

    assert!(
        core.contains("bool inUnderBars = false;"),
        "bern_ui_core.inl Ctx should track inUnderBars"
    );

    for part in [
        "inline bool UnderBars(xaml::UIElement element, int depth = 0)",
        "if (!framework || framework.Visibility() == xaml::Visibility::Collapsed) return false;",
        "if (element.try_as<controls::NavigationView>() || element.try_as<controls::ScrollViewer>()) return false;",
        "if (auto panel = element.try_as<controls::Panel>()) {",
        "if (UnderBars(child, depth + 1)) return true;",
        "inline void KeepBelowBars(controls::Grid const& layers, Win& win, bool isWindowRoot = true, std::shared_ptr<ShownLink const> shown = nullptr)",
        "bool splitHere = isWindowRoot;",
        "double wanted = (top > 0.0 && splitHere && !under) ? top : 0.0;",
        "if ((windowUnderBars || covers) && ctx.win) childCtx.inUnderBars = true;",
        "if (!ctx.inUnderBars) KeepBelowBars(layers, *ctx.win, p.window, ctx.shown);",
    ] {
        assert!(
            widgets.contains(part),
            "bern_ui_widgets.inl missing `{part}`"
        );
    }
}

#[test]
fn winui_title_bar_syncs_active_visual_states_on_icon_load_and_activation() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");

    for part in [
        "bool syncingTitleBarActive = false;",
        "bool titleBarActiveSyncQueued = false;",
        "winrt::weak_ref<xaml::FrameworkElement> titleBarGuardRoot{nullptr};",
        "std::vector<std::pair<winrt::weak_ref<xaml::VisualStateGroup>, winrt::event_token>> titleBarGuardTokens;",
    ] {
        assert!(core.contains(part), "bern_ui_core.inl missing `{part}`");
    }

    for part in [
        "inline bool IsWindowActiveNow(Win const& win)",
        "inline void DetachTitleBarActiveGuard(Win& win)",
        "inline void AttachTitleBarActiveGuard(Win& win)",
        "xaml::VisualStateManager::GetVisualStateGroups(layoutRoot)",
        "group.CurrentStateChanged([raw, alive](auto&&, xaml::VisualStateChangedEventArgs const& args)",
        "if (std::wstring_view(name).ends_with(L\"Deactivated\"))",
        "inline void SyncTitleBarActive(Win& win, bool active)",
        "AttachTitleBarActiveGuard(win);",
        "xaml::VisualStateManager::GoToState(bar, active ? L\"IconVisible\" : L\"IconDeactivated\", false);",
        "xaml::VisualStateManager::GoToState(bar, active ? L\"ContentVisible\" : L\"ContentDeactivated\", false);",
        "xaml::VisualStateManager::GoToState(bar, active ? L\"SubtitleTextVisible\" : L\"SubtitleTextDeactivated\", false);",
        "SyncTitleBarActive(*win, active);",
        "auto activatedToken = window.Activated([weakWin = std::weak_ptr<Win>(win)](auto&&, xaml::WindowActivatedEventArgs const& args)",
        "args.WindowActivationState() != xaml::WindowActivationState::Deactivated",
        "if (auto current = weakWin.lock()) DetachTitleBarActiveGuard(*current);",
        "titleBar.Loaded([weakWin = std::weak_ptr<Win>(win)](auto&&, auto&&) {",
        "AttachTitleBarActiveGuard(*current);",
        "SyncTitleBarActive(*current, active);",
        "if (IsWindowActiveNow(*win)) win->focused = true;",
        "if (IsWindowActiveNow(win)) win.focused = true;",
        "SyncTitleBarActive(*win, win->focused);",
        "UpdateUnifiedActive(*win, win->focused);",
        "if (contentChanged || rightHeaderChanged) {",
        "SyncTitleBarActive(win, IsWindowActiveNow(win));",
    ] {
        assert!(
            windows.contains(part),
            "bern_ui_windows.inl missing `{part}`"
        );
    }

    // `Open()` / `Show()` must not overwrite `focused = true` (already set by
    // synchronous `WM_ACTIVATE`) back to `false` when `GetForegroundWindow()`
    // lags during startup activation.
    assert!(
        !windows.contains("win->focused = win->hwnd && GetForegroundWindow() == win->hwnd;"),
        "Open() must not overwrite win->focused via GetForegroundWindow() lag"
    );
    assert!(
        !windows.contains("win.focused = win.hwnd && GetForegroundWindow() == win.hwnd;"),
        "Show() must not overwrite win.focused via GetForegroundWindow() lag"
    );

    // `WM_NCACTIVATE` must preserve the IME windowed-popup override on `FALSE`
    // while syncing active title bar state on `TRUE`.
    let ncactivate = windows
        .split_once("if (message == WM_NCACTIVATE)")
        .expect("WM_NCACTIVATE handler in bern_ui_windows.inl")
        .1
        .split_once("if (auto win = OfHwnd(hwnd); win && win->movingOrSizing)")
        .expect("WM_NCACTIVATE section end")
        .0;
    assert!(
        ncactivate.contains("CallWindowProcW(original, hwnd, message, TRUE, lparam)"),
        "WM_NCACTIVATE(FALSE) must preserve IME popup activation override"
    );
    assert!(
        ncactivate.contains("SyncTitleBarActive(*win, true);"),
        "WM_NCACTIVATE(TRUE) must sync active TitleBar visual states"
    );

    // `RestoreTitleBar` must re-sync title bar activation state after
    // re-attaching `SetTitleBar(win.titleBar)` on leaving fullscreen.
    let restore = windows
        .split_once("inline void RestoreTitleBar(Win& win) {")
        .expect("RestoreTitleBar in bern_ui_windows.inl")
        .1
        .split_once("#endif")
        .expect("RestoreTitleBar end")
        .0;
    assert!(
        restore.contains("SyncTitleBarActive(win, IsWindowActiveNow(win));"),
        "RestoreTitleBar must sync TitleBar active visual states after leaving fullscreen"
    );
}

#[test]
fn yields_traverses_styled_stack_content_control_holders_without_shrinking_buttons() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");

    for part in [
        "if (auto holder = inner.try_as<controls::ContentControl>()) {",
        "if (inner.try_as<controls::Primitives::ButtonBase>() || inner.try_as<controls::ScrollViewer>()) return false;",
        "if (auto content = holder.Content().try_as<xaml::UIElement>()) {",
        "auto innerRole = std::wstring(RoleOf(Unwrapped(content)));",
        "if (content.Visibility() == xaml::Visibility::Visible && innerRole.starts_with(L\"bern-layers\")) {",
        "return Yields(content);",
    ] {
        assert!(core.contains(part), "bern_ui_core.inl missing `{part}`");
    }
}

/// Only a `match` on the enclosing `SplitView` sidebar `selection` placed at
/// the top level of `Detail` (or inside an unconstrained page-layer `Stack`)
/// enables `B::Match(..., true)` keep-alive. Matches inside non-page-shell
/// containers (`Toolbar`, `Row`, `Column`, `Modal`, etc.) or matching any
/// unrelated business state must keep standard destructive `B::Match(...)`.
#[test]
fn split_detail_keep_alive_match_scoping() {
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[bern::value]
pub enum Section {
    #[label(tr! { "en" => "Home" })]
    Home,
    #[label(tr! { "en" => "Settings" })]
    Settings,
}

#[bern::value]
pub enum LoadState {
    #[label(tr! { "en" => "Loading" })]
    Loading,
    #[label(tr! { "en" => "Ready" })]
    Ready,
}

#[bern::session]
pub struct NavDraft {
    pub section: Section,
    pub load_state: LoadState,
}

#[component]
pub fn app(_app: inline_app::Client, windows: AppWindows, #[session] draft: NavDraft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: stacked) {
            Window(id: stacked, title: tr! { "en" => "Stacked" }, initial: open) {
                SplitView {
                    Sidebar(id: nav_a, selection: draft.section) {
                        SidebarItem(value: Section::Home, label: tr! { "en" => "Home" }, icon: "house")
                        SidebarItem(value: Section::Settings, label: tr! { "en" => "Settings" }, icon: "calendar")
                    }
                    Detail {
                        Stack {
                            Toolbar {
                                match draft.section {
                                    Section::Home => {
                                        Text(content: tr! { "en" => "ToolbarHome" })
                                    }
                                    Section::Settings => {
                                        Text(content: tr! { "en" => "ToolbarSettings" })
                                    }
                                }
                            }
                            match draft.section {
                                Section::Home => {
                                    Text(content: tr! { "en" => "PageHome" })
                                }
                                Section::Settings => {
                                    Text(content: tr! { "en" => "PageSettings" })
                                }
                            }
                        }
                    }
                }
            }
            Window(id: business_match, title: tr! { "en" => "Business" }) {
                SplitView {
                    Sidebar(id: nav_b, selection: draft.section) {
                        SidebarItem(value: Section::Home, label: tr! { "en" => "Home" }, icon: "house")
                        SidebarItem(value: Section::Settings, label: tr! { "en" => "Settings" }, icon: "calendar")
                    }
                    Detail {
                        match draft.load_state {
                            LoadState::Loading => {
                                Text(content: tr! { "en" => "Loading" })
                            }
                            LoadState::Ready => {
                                Text(content: tr! { "en" => "Ready" })
                            }
                        }
                    }
                }
            }
            Window(id: row_wrapped, title: tr! { "en" => "RowWrapped" }) {
                SplitView {
                    Sidebar(id: nav_c, selection: draft.section) {
                        SidebarItem(value: Section::Home, label: tr! { "en" => "Home" }, icon: "house")
                        SidebarItem(value: Section::Settings, label: tr! { "en" => "Settings" }, icon: "calendar")
                    }
                    Detail {
                        Row {
                            match draft.section {
                                Section::Home => {
                                    Text(content: tr! { "en" => "RowHome" })
                                }
                                Section::Settings => {
                                    Text(content: tr! { "en" => "RowSettings" })
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
"#;
    let (problems, files) = generate_inline("split-detail-keep-alive-scoping", ui, "", &[]);
    assert!(problems.is_empty(), "{problems:?}");
    let generated = generated_text(&files, "app/app_ui.inl");

    // Extract each window function so assertions are isolated per scenario.
    let window_fn = |id: &str| {
        let marker = format!("static void w_{id}(");
        generated
            .split(&marker)
            .nth(1)
            .and_then(|rest| rest.split("\nstatic void ").next())
            .unwrap_or_else(|| panic!("missing `{marker}` in:\n{generated}"))
    };

    // 1) Detail { Stack { Toolbar { match selection } match selection } }:
    //    only the page-level match inside `Stack` gets `keepAlive = true`;
    //    the match inside `Toolbar` stays non-keep-alive.
    let stacked = window_fn("stacked");
    assert_eq!(
        stacked.matches("B::Match(").count(),
        2,
        "expected 2 B::Match calls in stacked window:\n{stacked}"
    );
    assert_eq!(
        stacked.matches("}, true);").count(),
        1,
        "only the page-level selection match inside Detail->Stack must enable keepAlive:\n{stacked}"
    );
    let toolbar_section = stacked
        .split("B::Toolbar(p, c, ")
        .nth(1)
        .and_then(|rest| rest.split("B::Match(p, c, ").nth(1))
        .and_then(|rest| rest.split("PageHome").next())
        .expect("missing toolbar match");
    assert!(
        !toolbar_section.contains("}, true);"),
        "match inside Toolbar must not enable keepAlive:\n{toolbar_section}"
    );

    // 2) Detail { match draft.load_state { ... } }: unrelated business state
    //    must never enable keep-alive even directly under Detail.
    let business = window_fn("business_match");
    assert_eq!(business.matches("B::Match(").count(), 1);
    assert!(
        !business.contains("}, true);"),
        "Detail match on non-sidebar state must not enable keepAlive:\n{business}"
    );

    // 3) Detail { Row { match draft.section { ... } } }: non-page-shell layout
    //    container clears split_detail_selection so match stays non-keep-alive.
    let row_wrapped = window_fn("row_wrapped");
    assert_eq!(row_wrapped.matches("B::Match(").count(), 1);
    assert!(
        !row_wrapped.contains("}, true);"),
        "Detail match inside Row must not enable keepAlive:\n{row_wrapped}"
    );
}

#[test]
fn kept_alive_pages_isolate_hidden_media_native_views_and_focus() {
    let svg = include_str!("../templates/cpp/bern_ui_svg.inl");
    for part in [
        "bool playing = true, interactive = true, loaded = false, pageShown = true, disposed = false, active = true;",
        "if (disposed || !player || !loaded || !pageShown) return;",
        "bool want = !disposed && loaded && pageShown && playing && active;",
        "state->pageShown = ctx.PeekShown();",
        "bool started = false, disposed = false, visible = false, pageShown = true;",
        "bool shown = pageShown && frame.IsLoaded() && frame.Visibility() == xaml::Visibility::Visible;",
        "if (view->pageShown) view->Follow();",
        "if (!shown) v->Unfollow();",
    ] {
        assert!(svg.contains(part), "bern_ui_svg.inl missing `{part}`");
    }

    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    for part in [
        "bool unloaded = false;",
        "bool pageShown = true;",
        "if (stopped || unloaded || !pageShown || Reduced() || !data || !data->valid || data->raw.frame_count < 2) return;",
        "void SetUnloaded(bool next)",
        "void SetPageShown(bool next)",
        "player->pageShown = ctx.PeekShown();",
        "if (auto self = weak.lock()) self->SetPageShown(shown);",
    ] {
        assert!(
            widgets.contains(part),
            "bern_ui_widgets.inl missing `{part}`"
        );
    }

    let structure = include_str!("../templates/cpp/bern_ui_structure.inl");
    for part in [
        "void ReleaseFocusFrom(controls::Panel const& host)",
        "ReleaseFocusFrom(entry->host);",
        "void Suspend()",
        "void AttachMediaEngine()",
        "void DetachMediaEngine()",
        "void SetPageShown(bool nextShown)",
        "if (disposed || !pageShown || !frame || !sprite) return;",
        "Media::Send(MediaOp::Pause, playerId, {}, nullptr);",
    ] {
        assert!(
            structure.contains(part),
            "bern_ui_structure.inl missing `{part}`"
        );
    }

    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    assert!(
        !motion.contains("new media::SolidColorBrush"),
        "bern_ui_motion.inl must not allocate WinRT SolidColorBrush via deleted operator new"
    );
    assert!(
        motion.contains("reusing `Default`/`Dark`/`Light`"),
        "bern_ui_motion.inl ApplyThemeBrushMap comment should match Default/Dark/Light behavior"
    );
}

#[test]
fn winui3_240fps_lazy_menus_blur_slicing_hot_tab_and_memory_budgets() {
    let base_h = include_str!("../templates/cpp/bern_base.h");
    let pictures = include_str!("../templates/cpp/bern_pictures.h");
    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    let structure = include_str!("../templates/cpp/bern_ui_structure.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");

    // 1. Deferred MenuFlyout materialization (ContextMenuOn, Menu, Table) & lazy Popover styling.
    for part in [
        "struct LazyMenuState {",
        "inline void AttachLazyMenu(",
        "flyout.Opening([state, weakFlyout]",
        "flyout.Closed([state, weakFlyout, openOut]",
        "if (!state->open && state->generation == gen) state->Clear(weakFlyout.get());",
        "AttachLazyMenu(*flyout, state);",
        "AttachLazyMenu(flyout, state, open);",
    ] {
        assert!(
            widgets.contains(part),
            "bern_ui_widgets.inl missing `{part}`"
        );
    }
    assert!(
        structure.contains("AttachLazyMenu(flyout, state);"),
        "bern_ui_structure.inl Table context menu must use AttachLazyMenu"
    );
    let popover_start = features
        .find("inline std::shared_ptr<Popover> MakePopover(")
        .expect("MakePopover");
    let popover_end = features[popover_start..]
        .find("struct PopoverButtonProps")
        .map(|o| popover_start + o)
        .expect("end of MakePopover");
    let make_popover = &features[popover_start..popover_end];
    assert!(
        !make_popover.contains("\n    apply(true);\n"),
        "MakePopover must not eagerly run apply(true) / XamlReader::Load on construction"
    );
    assert!(
        make_popover.contains("if (popover->open) apply(true);"),
        "MakePopover theme change should only rebuild style while open"
    );

    // 2. Shared CompositionEffectFactory + lazy/auto-detaching BlurLayer + Nyquist high-blur decode.
    for part in [
        "inline composition::CompositionEffectFactory SharedBlurEffectFactory(",
        "void EnsureAttached()",
        "void Detach()",
        "void SetRadius(double radius)",
        "if (radius > 0.01) {",
        "SetElementChildVisual(target, nullptr);",
        "if (radius > 0.01) layer->SetRadius(radius);",
        "layer->SetRadius(now);",
    ] {
        assert!(motion.contains(part), "bern_ui_motion.inl missing `{part}`");
    }
    for part in [
        "double blurDownsample = 0.0;",
        "inline bool HighBlurDownsample(PictureProps const& props)",
        "inline double HighBlurTargetSide(double displaySide)",
        "(std::clamp)(std::ceil(displaySide / 4.0), 96.0, 320.0)",
        "if (HighBlurDownsample(shown)) {",
    ] {
        assert!(
            widgets.contains(part),
            "bern_ui_widgets.inl missing `{part}`"
        );
    }

    // Verify codegen emits `.blurDownsample` only for static high-blur Images not on static_preblur,
    // never for dynamic blur expressions that could drop below 16.
    let ui = r#"
use bern::prelude::*;
use inline_app_protocol::inline_app;

#[session(id = "main")]
pub struct Draft {
    pub dynamic_blur: f64,
}

#[component]
pub fn app(app: inline_app::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Blur" }, initial: open) {
                Stack {
                    Image(source: "images/poster.png", fit: cover, blur: 90, animate: smooth)
                    Image(source: "images/poster.png", fit: cover, blur: draft.dynamic_blur, animate: smooth)
                }
            }
        }
    }
}
"#;
    let (problems, files) = generate_inline(
        "blur-downsample-codegen",
        ui,
        "[resources]\npaths = [\"images/poster.png\"]\n",
        &[("images/poster.png", "")],
    );
    assert!(problems.is_empty(), "{problems:?}");
    let generated = generated_text(&files, "app/app_ui.inl");
    assert_eq!(
        generated.matches(".blurDownsample = 90.0").count(),
        1,
        "only static animated high-blur Image should emit .blurDownsample:\n{generated}"
    );

    // 3. Frame-budgeted LazyGridPanel build/teardown slicing, tighter buffer, hidden-page trim.
    let core_inl = include_str!("../templates/cpp/bern_ui_core.inl");
    for part in [
        "namespace FrameQueue {",
        "namespace DeferredDispose {",
        "inline constexpr double kBudgetMs = 1.2;",
        "inline void FlushAll()",
    ] {
        assert!(core_inl.contains(part), "bern_ui_core.inl missing `{part}`");
    }
    for part in [
        "static constexpr double kBuildBudgetMs = 1.2;",
        "size_t first = (std::min)(rows, (8 + columns - 1) / columns);",
        "top - sight->Height * 0.15f",
        "top + sight->Height * 1.10f",
        "size_t first = (std::min)(count, size_t{8});",
        "left - port * 0.15f",
        "left + port * 1.10f",
        "std::pair<size_t, size_t> VisibleRange() const",
        "void TrimOffscreen()",
        "elapsed >= kBuildBudgetMs || (elapsed + avgItemMs * 0.75) > kBuildBudgetMs * 1.35",
        "if (sliced) Later();",
        "DeferredDispose::Enqueue(std::move(item->owner), std::move(item->host));",
        "grid->Update(false, &key);",
    ] {
        assert!(
            features.contains(part),
            "bern_ui_features.inl missing `{part}`"
        );
    }

    // 4. Hot tab switch < 1 ms: Reactive::Batch in KeepAlivePages & Win::Write,
    // incremental SidebarRegistry selection updates, coalesced TitleBar IPCs,
    // compact 32-byte bern::Value, Glow cleanup, and bern-trace instrumentation.
    for part in [
        "uint64_t bern_trace_now();",
        "uint32_t bern_trace_mask();",
        "void bern_trace_ui(",
        "inline double QpcMillis()",
        "namespace Trace {",
        "std::shared_ptr<void const> box;",
    ] {
        assert!(base_h.contains(part), "bern_base.h missing `{part}`");
    }
    for part in [
        "bool const traced = bern::Trace::Enabled();",
        "Reactive::Batch([&] {",
        "bern::Trace::UiSpan(hot ? \"ui.keep_alive.activate.hot\" : \"ui.keep_alive.activate.cold\"",
        "std::optional<bool> lastSelected;",
        "if (!one.lastSelected || *one.lastSelected != selected)",
        "DeferredDispose::Enqueue(std::move(dropped->owner), std::move(dropped->host));",
    ] {
        assert!(
            structure.contains(part),
            "bern_ui_structure.inl missing `{part}`"
        );
    }
    for part in [
        "Reactive::Batch([&] { CellOf(field).Set(value); });",
        "inline void ApplyCaptionBarTheme(Win& win, bool dark)",
        "raw->captionSyncQueued = false;",
        "raw->dragRefreshQueued = false;",
        "if (entry.target == target && entry.IsShown())",
    ] {
        assert!(
            windows.contains(part),
            "bern_ui_windows.inl missing `{part}`"
        );
    }
    assert!(
        motion.contains("std::erase_if(owner->glows,"),
        "bern_ui_motion.inl Glow must detach and erase from win.glows on cleanup"
    );

    // 5. Tightened picture memory cache & HTTP concurrency budgets.
    assert!(pictures.contains("inline constexpr size_t kMaxConcurrentRequests = 4;"));
    assert!(pictures.contains("inline constexpr size_t kMaxInflightWorkers = 4;"));
    assert!(pictures.contains("inline constexpr size_t kMaxMemoryCacheBytes = 512u << 10;"));
    assert!(pictures.contains("bytes->size() > kMaxMemoryCacheBytes"));
    assert!(widgets.contains("inline constexpr size_t kMaxBytes = 1024u << 10;"));
    assert!(widgets.contains("inline constexpr size_t kMaxSingleEntryBytes = 768u << 10;"));
}

#[test]
fn keep_alive_pages_preserve_and_replay_root_transitions() {
    let base_h = include_str!("../templates/cpp/bern_base.h");
    let base_cpp = include_str!("../templates/cpp/bern_base.cpp");
    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    let structure = include_str!("../templates/cpp/bern_ui_structure.inl");
    let features = include_str!("../templates/cpp/bern_ui_features.inl");

    assert!(base_h.contains("inline uint64_t drainEpoch = 0;"));
    assert!(base_cpp.contains("if (drainDepth == 0) ++drainEpoch;"));

    for part in [
        "inline Transition const kKeepAlivePageEnter",
        "struct PageAppearTarget",
        "struct PageAppearScope",
        "auto* pageAppears = Structure::pageAppearCapture;",
        "Structure::PageAppearScope stopCapture(nullptr);",
        "pageAppears->push_back(Structure::PageAppearTarget{winrt::make_weak(shown), *props.appear});",
    ] {
        assert!(motion.contains(part), "bern_ui_motion.inl missing `{part}`");
    }

    for part in [
        "bool const samePage = activeKey && *activeKey == key;",
        "bool const switching = (hasShownAny || inherited) && !samePage;",
        "Reactive::drainDepth > 0 ? Reactive::drainEpoch : ((++fallbackTransitionEpoch) | (uint64_t{1} << 63))",
        "if (bindNested && Structure::pageAppearCapture && activeNestedSlot && activeNestedSlot->expired())",
        "KeepAlivePages::Create(2, true);",
        "ResetEntryTransition(*entry);",
        "PlayEntryTransition(*target, epoch);",
        "Structure::Scope structural(switching);",
        "Structure::PageAppearScope capture(&entry->appears);",
        "NestedSlotScope nestedScope(&entry->nested, switching, epoch);",
        "PlayTransition(entry->host, kKeepAlivePageEnter, true);",
        "if (child->lastTransitionEpoch != epoch) child->ReplayActiveTransition(epoch);",
    ] {
        assert!(
            structure.contains(part),
            "bern_ui_structure.inl missing `{part}`"
        );
    }

    // Dynamic lists/grids must clear root appear capture so per-card transitions
    // never replay en masse on hot page switches.
    assert!(
        features
            .matches("Structure::PageAppearScope stopCapture(nullptr);")
            .count()
            >= 2,
        "bern_ui_features.inl must clear PageAppearScope in LazyGrid and LazyRow item builders"
    );
}

#[test]
fn winui3_sub4ms_and_low_memory_runtime_optimizations_are_wired() {
    let base_h = include_str!("../templates/cpp/bern_base.h");
    let base_cpp = include_str!("../templates/cpp/bern_base.cpp");
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let drawing = include_str!("../templates/cpp/bern_ui_drawing.inl");
    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let structure = include_str!("../templates/cpp/bern_ui_structure.inl");
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");

    // 1. Picture 1:1 downsampling for hero images, bounded unmeasured fallback,
    // blur >= 4 downsampling, bounded background DecodePool, and bitmap cleanup.
    for part in [
        "namespace DecodePool {",
        "inline constexpr size_t kMaxConcurrent = 4;",
        "co_await gate.wait->Wait();",
        "struct WaitGuard {",
        "uint8_t sizeMode = 0;",
        "bool trulyUnmeasured = !dipW && !dipH;",
        "inline double LiveFallbackMaxDip(",
        "Reactive::OnImmediateCleanup([scope] { scope->Silence(); });",
        "picture.fixed = !props.animate && !picture.fills && (picture.width || picture.height);",
        "picture.fallbackMaxDip =",
        "double blurCapPx = (std::min)(320.0 * scale, 480.0);",
        "inline bool OwnerEnded(std::shared_ptr<Scope> const& owner)",
        "pixels = nullptr;",
        "ReleasePictureSources(frame);",
        "inline void Clear()",
    ] {
        assert!(
            widgets.contains(part),
            "bern_ui_widgets.inl missing `{part}`"
        );
    }
    assert!(
        !widgets.contains("pixels.Close()"),
        "SoftwareBitmap must be released via COM refcount (pixels = nullptr), never forced Close() while WinUI upload threads may still hold a ref"
    );
    assert!(
        !widgets.contains("picture.fixed = !props.flies"),
        "hero images with explicit dimensions must not bypass background 1:1 downsampling"
    );
    assert!(
        !widgets.contains("(std::max)(target, 256.0)"),
        "explicitly sized hero images must not be upscaled to a 256 DIP floor"
    );

    // 2. AccordionPanel zero-relayout 240 Hz spring animation & immediate modal/timer cleanup.
    for part in [
        "std::vector<float> StableWidths(float total, size_t n) const",
        "panel.InvalidateArrange()",
        "accordion->weights.push_back(Spring::Make(0, [rearrange](double) { rearrange(); }))",
        "bool needClip = corner > 0 || widths[i] < arrangeW - 0.5f;",
        "Reactive::OnImmediateCleanup([close] { (*close)(); });",
    ] {
        assert!(scene.contains(part), "bern_ui_scene.inl missing `{part}`");
    }

    // 3. Reusable auxiliary window hide-keep-alive & stepped caption theme / chrome caches.
    for part in [
        "inline std::vector<std::shared_ptr<Win>> hiddenReusable;",
        "inline bool IsReusableAuxWindow(Win const& win)",
        "inline bool CanHideReusable(Win const& win)",
        "inline void HideReusable(std::shared_ptr<Win> const& win)",
        "inline void DestroyHiddenReusable()",
        "if (win->hiddenReusable) {",
        "if (!w || w->closed || w->hiddenReusable) return 0;",
        "win->hiddenByDeactivate = false;",
        "inline void RunCaptionBarThemeStep(Win& win, bool dark, int step, uint64_t gen)",
        "if (!win.captionSyncQueued && win.captionInitDone && win.appliedCaptionDark && *win.appliedCaptionDark == dark) return;",
        "uint64_t gen = ++win.captionStepGen;",
        "inline double CachedRightInsetDip(Win& win, double scale)",
        "if (content.Visibility() != childVis) content.Visibility(childVis);",
        "if (trailing.Visibility() != childVis) trailing.Visibility(childVis);",
        "B::ClearTintBrushCache();",
        "B::DecodedCache::Clear();",
    ] {
        assert!(
            windows.contains(part),
            "bern_ui_windows.inl missing `{part}`"
        );
    }

    // 4. TintBrushes exclusive UI-thread lease pool (no cross-ResourceDictionary
    // SolidColorBrush sharing) & Hero immediate leave hook.
    for part in [
        "struct TintBrushSet {",
        "inline constexpr size_t kMaxPooledTintBrushSets = 3;",
        "inline std::vector<IInspectable>& TintBrushKeys()",
        "inline std::vector<std::shared_ptr<TintBrushSet>>& TintBrushFreePool()",
        "inline void ClearTintBrushCache()",
        "inline std::shared_ptr<TintBrushSet> AcquireTintBrushSet(",
        "inline void ReleaseTintBrushSet(",
        "bool forcedDark = props.appearance && std::string_view(props.appearance) == \"dark\";",
        "bool forcedLight = props.appearance && std::string_view(props.appearance) == \"light\";",
        "if (resolved) set.themeTickSeen = tick;",
        "Reactive::OnImmediateCleanup(stopListeners);",
        "if (!fw.XamlRoot() || !fw.IsLoaded()) {",
        "bool wantsInitialPosition = false;",
        "Reactive::OnImmediateCleanup([spring] { Frames::Stop(spring.get()); });",
        "Reactive::OnImmediateCleanup([key, weak = winrt::make_weak(shown), win = ctx.win, alive]",
    ] {
        assert!(motion.contains(part), "bern_ui_motion.inl missing `{part}`");
    }
    assert!(
        !motion.contains("CachedTintBrushes("),
        "TintBrushSet must use exclusive per-element leasing instead of cross-dictionary sharing"
    );

    // 5. Slot::Clear / Slot::Fill / When reactive silencing, frame-sliced
    // DeferredDispose with idle HeapCompact, PageSurfaceRegistry, no-upscale
    // image caps, bounded disk cache reads, and LazyRowPanel frame slicing.
    for part in [
        "#include <atomic>",
        "void ReportCurrent(char const* where);",
        "void OnImmediateDispose(std::function<void()> cleanup);",
        "void Silence();",
        "bool DisposeSome(size_t batch);",
        "void OnImmediateCleanup(std::function<void()> cleanup);",
    ] {
        assert!(base_h.contains(part), "bern_base.h missing `{part}`");
    }
    for part in [
        "void Scope::Silence()",
        "bool Scope::DisposeSome(size_t batch)",
        "void Effect::Silence()",
        "void OnImmediateCleanup(std::function<void()> cleanup)",
    ] {
        assert!(base_cpp.contains(part), "bern_base.cpp missing `{part}`");
    }
    for part in [
        "struct PageSurfaceRegistry {",
        "std::erase_if(pendingRestore, match);",
        "ReportCurrent(\"frame\");",
        "std::shared_ptr<PageSurfaceRegistry> pageSurfaces;",
        "std::vector<xaml::UIElement> ClearDetached(bool immediate = false) const",
        "inline bool IsDraining()",
        "inline void ScheduleIdleHeapCompact(Queue& q)",
        "Host::After(std::chrono::milliseconds(250),",
        "if (HANDLE heap = GetProcessHeap()) HeapCompact(heap, 0);",
        "_heapmin();",
        "inline void TrimDxgiDevice(ID3D11Device* device)",
        "dxgi3->Trim();",
        "inline void RequestIdleTrim()",
        "uint64_t RegisterList(controls::Panel const& panel,",
        "inline void ScheduleDrain(Queue& q, bool nextFrame = true)",
        "Host::Post([] { Drain(); });",
        "inline void EnqueueFront(",
        "Scope* frontPtr = entry.scope.get();",
        "bool done = entry.scope->DisposeSome(kCleanupBatch);",
        "if (q.entries.empty() || q.entries.front().scope.get() != frontPtr) continue;",
    ] {
        assert!(core.contains(part), "bern_ui_core.inl missing `{part}`");
    }
    for part in [
        "inline bool IsInHiddenSubtree(xaml::FrameworkElement const& element)",
        "if (shown && !IsShownTracked(shown))",
        "inline constexpr double kMaxDecodeSidePx = 1920.0;",
        "inline void ApplyWindowDecodeBounds(",
        "if (boundedW < width || boundedH < height)",
        "scaledW = (std::min)(scaledW, decoder.PixelWidth());",
        "scaledH = (std::min)(scaledH, decoder.PixelHeight());",
        "if (surfaces && surfaceToken != 0) surfaces->Unregister(surfaceToken);",
        "ReportCurrent(\"image download\");",
    ] {
        assert!(
            widgets.contains(part),
            "bern_ui_widgets.inl missing `{part}`"
        );
    }
    let pictures = include_str!("../templates/cpp/bern_pictures.h");
    for part in [
        "inline constexpr size_t kMaxConcurrentDiskReads = 4;",
        "inline constexpr size_t kMaxInflightWorkers = 4;",
        "inline foundation::IAsyncOperation<bool> AcquireDiskSlot(",
        "inline winrt::fire_and_forget RunInflightWorker() {",
        "inline void EnqueueInflight(std::shared_ptr<Inflight> const& task)",
        "inline winrt::fire_and_forget PauseAndRequeue(",
        "inline void TrimMemoryCache(size_t targetBytes = 0)",
        "DiskSlotGuard disk_slot(co_await AcquireDiskSlot(",
    ] {
        assert!(pictures.contains(part), "bern_pictures.h missing `{part}`");
    }
    for part in [
        "Reactive::OnImmediateCleanup([slot] { slot->Silence(); });",
        "DeferredDispose::EnqueueFront(std::move(current));",
        "Reactive::OnImmediateCleanup([pages] { pages->SilenceAll(); });",
        "Reactive::OnImmediateCleanup([playerId] { Media::Release(playerId); });",
        "static void ScheduleSurfaceRestore(std::shared_ptr<Entry> const& entry)",
        "static void ScheduleSurfaceTrim(std::shared_ptr<Entry> const& entry, bool delayed)",
        "Host::After(std::chrono::milliseconds(180), std::move(run));",
        "void EvictInactive()",
        "DecodedCache::Trim(512u << 10);",
        "bern::pictures::TrimMemoryCache();",
        "auto detached = region.ClearDetached(immediate);",
        "DeferredDispose::Enqueue(std::move(old), nullptr, std::move(detached));",
    ] {
        assert!(
            structure.contains(part),
            "bern_ui_structure.inl missing `{part}`"
        );
    }
    for part in [
        "Reactive::OnImmediateCleanup([previous] { Host::onOpen = previous; });",
        "Reactive::OnImmediateCleanup([recordingActive] { SetShortcutRecordingInstance(recordingActive, false); });",
        "Reactive::OnImmediateCleanup([win = ctx.win, alive, entry]",
        "bool deferInitial = wasFirst && grid->scrolls && (!scroll || !scroll->wantsInitialPosition) && grid->built.empty() && !grid->keys.empty();",
        "bool deferInitial = wasFirst && row->scrolls && (!hook->scroll || !hook->scroll->wantsInitialPosition) && row->built.empty() && !row->keys.empty();",
        "scroll->wantsInitialPosition = props.openAt.has_value() || props.openCenter.Given();",
        "bern::Trace::UiSpan(\"ui.lazy_row.update\"",
    ] {
        assert!(
            features.contains(part),
            "bern_ui_features.inl missing `{part}`"
        );
    }
    assert!(
        features.contains("void TrimOffscreen()")
            && features.matches("void TrimOffscreen()").count() >= 2,
        "both LazyGridPanel and LazyRowPanel must trim offscreen items on hidden pages"
    );
    assert!(
        features
            .matches("static constexpr double kBuildBudgetMs = 1.2;")
            .count()
            >= 2,
        "both LazyGridPanel and LazyRowPanel must enforce a 1.2 ms build budget"
    );

    // 6. Native Border + LinearGradientBrush Canvas fast path, deferred Unloaded
    // image cleanup, cacheable static cover decodes, KeepAlivePages(3), and
    // zero-redundant-work chrome mount/unmount.
    for part in [
        "inline bool IsNativeBorderFastPath(std::vector<DrawOp> const& list)",
        "inline void SetBorderGradientBackground(",
        "media::LinearGradientBrush brush;",
        "media::BrushMappingMode::RelativeToBoundingBox",
        "controls::BackgroundSizing::OuterBorderEdge",
        "inline void ApplyNativeShapeBorder(",
        "inline void RenderNativeBorders(",
        "if (Draw::IsNativeBorderFastPath(list))",
    ] {
        assert!(
            drawing.contains(part),
            "bern_ui_drawing.inl missing `{part}`"
        );
    }
    for part in [
        "auto lastBarTop = std::make_shared<double>(-1.0);",
        "if (!*dirty && *lastBarTop == barTop) return 0;",
        "bool cacheableCover = false;",
        "inline bool UsesBackgroundDecode(PictureProps const& props)",
        "picture.cacheableCover = !props.animate && picture.fills && props.fit && std::string_view(props.fit) == \"cover\";",
        "*token = f.Unloaded([weak, token](auto&&, auto&&) {",
    ] {
        assert!(
            widgets.contains(part),
            "bern_ui_widgets.inl missing `{part}`"
        );
    }
    assert!(
        structure.contains("size_t limit = 3;")
            && structure.contains("KeepAlivePages::Create(2, true);")
            && structure.contains("KeepAlivePages::Create(3);"),
        "KeepAlivePages must cap Match keep-alive to 2 while keeping Tabs default at 3"
    );
    for part in [
        "inline void QueueTitleBarTweaks(",
        "inline void SyncTitleBarSurfaceTheme(",
        "if (win.captionSyncQueued) {",
        "win.captionBarAppearanceDirty = true;",
        "if (controls::Grid::GetRow(raw->holder) != holderRow) controls::Grid::SetRow(raw->holder, holderRow);",
        "if (controls::Grid::GetRowSpan(raw->holder) != holderSpan) controls::Grid::SetRowSpan(raw->holder, holderSpan);",
        "if (raw->titleBar && controls::Canvas::GetZIndex(raw->titleBar) != barZ)",
        "case 8: {",
        "Host::After(std::chrono::milliseconds(300), [weakWin = std::weak_ptr<Win>(win), trimGen]",
        "/*surfaceTheme=*/false, /*titleBarContent=*/true, /*menuBarVisibility=*/true",
        "bool placeHeader = false",
        "if (doPlaceHeader) {",
        "live->window.SystemBackdrop(nullptr);",
        "live->backdropDetached = true;",
        "!live->Def().noActivate",
        "if (reattachAfterShow) ApplyBackdrop(*win);",
    ] {
        assert!(
            windows.contains(part),
            "bern_ui_windows.inl missing `{part}`"
        );
    }
    assert!(
        base_h.contains("#include <malloc.h>"),
        "bern_base.h must include <malloc.h> for _heapmin()"
    );
    assert!(
        features.matches("void TrimWhenHidden()").count() >= 2
            && features.matches("void RestoreAfterHidden()").count() >= 2,
        "both LazyGridPanel and LazyRowPanel must support full hidden-page item reclaim and frame-sliced restore"
    );
    assert!(
        structure.contains("if (ctx.pageSurfaces && ctx.pageSurfaces != win->windowSurfaces) return;")
            && structure.contains("if (!entry->surfaces || (!entry->surfaces->trimmed && entry->surfaces->pendingRestore.empty())) return;"),
        "KeepAlivePages must guard nested window attachment and avoid canceling in-flight surface restore pumps"
    );

    // 7. PageSurfaceRegistry Trim ordering (slots before listSlots), measured
    // 1:1 SDR decoding, bounded ShadowedIconState cache, and O(1) KeepBelowBars.
    let trim_start = core
        .find("void Trim() {")
        .expect("PageSurfaceRegistry::Trim missing");
    let trim_body = &core[trim_start..trim_start + 520];
    let slots_pos = trim_body
        .find("auto snapshot = slots;")
        .expect("PageSurfaceRegistry::Trim must snapshot slots");
    let list_pos = trim_body
        .find("auto listSnapshot = listSlots;")
        .expect("PageSurfaceRegistry::Trim must snapshot listSlots");
    assert!(
        slots_pos < list_pos,
        "PageSurfaceRegistry::Trim must trim image slots synchronously before listSlots unregisters them"
    );
    assert!(
        core.contains("bool backdropDetached = false;")
            && core.contains("bool pendingPlaceHeader = false;")
            && core.contains("underBarLayers;")
            && core.contains("bern::pictures::TrimMemoryCache();"),
        "bern_ui_core.inl missing R2 v6 Win/idle-trim fields"
    );
    assert!(
        drawing.contains("static constexpr size_t kMaxCacheEntries = 64;")
            && drawing.contains("if (cache.size() >= kMaxCacheEntries) cache.clear();"),
        "ShadowedIconState::Cache must be bounded to 64 entries"
    );
    for part in [
        "inline std::vector<xaml::UIElement> CollectUnderBarChildren(",
        "auto underBarsKey = winrt::box_value(L\"bern.underBars\");",
        "fe && fe.Resources().HasKey(underBarsKey)",
        "underChildren = CollectUnderBarChildren(grid, *raw);",
        "win->underBarLayers.emplace_back(token,",
        "inline void ApplyMeasuredDecodeBounds(PictureProps& props, controls::Grid const& frame)",
        "DeferredDispose::RegisterIdleTrimHook([] { Trim(256u << 10); });",
        "inline void Trim(size_t targetBytes)",
        "picture.decodeMax = 384.0;",
        "bool const skipSurfaceTrim = tinyIcon && isPrimaryWindow;",
    ] {
        assert!(
            widgets.contains(part),
            "bern_ui_widgets.inl missing `{part}`"
        );
    }

    // 8. Zero-handle C++20 coroutine awaiters (zero ThreadPool wait bursts),
    // PreviewList hidden-page trimming, off-UI-thread HeapCompact/_heapmin,
    // and deferred unified TitleBar cover visibility sync.
    assert!(
        base_h.contains("#include <coroutine>"),
        "bern_base.h must include <coroutine>"
    );
    for part in [
        "#include <coroutine>",
        "#include <utility>",
        "struct CoroutineResumeQueue {",
        "struct CallerWait : std::enable_shared_from_this<CallerWait> {",
        "auto keep = std::move(self);",
        "if (h) CoroutineResumeQueue::Post(h);",
        "co_await caller->Wait();",
        "if (c.signal) c.signal->Signal();",
        "for (auto const& cw : callers) cw->Signal();",
        "if (already_ended && caller) caller->Signal();",
    ] {
        assert!(pictures.contains(part), "bern_pictures.h missing `{part}`");
    }
    assert!(
        !pictures.contains("co_await winrt::resume_on_signal(caller->event.get());"),
        "bern_pictures.h Until() must use zero-handle C++20 awaiter instead of winrt::resume_on_signal"
    );
    assert!(
        !widgets.contains("resume_on_signal"),
        "bern_ui_widgets.inl DecodePool must not create OS wait handles via winrt::resume_on_signal"
    );
    assert!(
        widgets.contains("struct DecodeResumeQueue {")
            && widgets.contains(
                "struct DecodeGateSignal : std::enable_shared_from_this<DecodeGateSignal> {"
            )
            && widgets.contains("if (h) DecodeResumeQueue::Post(h);"),
        "DecodeGateSignal must keep shared_ptr ownership across await_suspend and resume via serialized DecodeResumeQueue"
    );
    assert!(
        widgets.matches("co_await gate.wait->Wait();").count() == 3,
        "DecodePicture, DecodeAnimatedWebp, and ShowLater must all await gate.wait->Wait()"
    );
    for part in [
        "namespace PreviewListPace {",
        "Cell<bool> hiddenTrimmed(surfaces && surfaces->trimmed);",
        "if (hiddenTrimmed.Get()) return Value::List({});",
        "if (surfaces && listSurfaceToken != 0) surfaces->UnregisterList(listSurfaceToken);",
    ] {
        assert!(
            structure.contains(part),
            "bern_ui_structure.inl missing `{part}`"
        );
    }
    for part in [
        "bool pendingUnifiedCoverSync = false;",
        "inline VOID CALLBACK BackgroundHeapTrimCallback(PTP_CALLBACK_INSTANCE, PVOID)",
        "TrySubmitThreadpoolCallback(BackgroundHeapTrimCallback, nullptr, nullptr)",
        "QueueBackgroundHeapTrim();",
    ] {
        assert!(core.contains(part), "bern_ui_core.inl missing `{part}`");
    }
    for part in [
        "inline void SyncUnifiedCoverVisibility(Win& win)",
        "bool unifiedCoverSync = false",
        "if (doUnifiedCoverSync) {",
        "bool onlyCoveredChanged = raw->captionInitDone",
        "/*unifiedCoverSync=*/onlyCoveredChanged",
    ] {
        assert!(
            windows.contains(part),
            "bern_ui_windows.inl missing `{part}`"
        );
    }
}

#[test]
fn stacked_modals_serialize_content_dialogs_and_popovers_lift_flyout_max_width() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");

    // 1. Stacked Modal/Alert dialogs share a per-root-window ModalHost so the
    // active ContentDialog hides cleanly (without firing dismiss) before the
    // newer ContentDialog calls ShowAsync(), and restores after it closes.
    for part in [
        "struct ModalEntry {",
        "struct ModalHost {",
        "std::shared_ptr<ModalHost> modalHost = std::make_shared<ModalHost>();",
    ] {
        assert!(core.contains(part), "bern_ui_core.inl missing `{part}`");
    }
    for part in [
        "inline std::shared_ptr<ModalHost> ModalHostOf(Win* win)",
        "inline winrt::fire_and_forget RunModalEntry(",
        "inline void SyncModalHost(std::shared_ptr<ModalHost> const& host)",
        "inline void ScheduleModalSync(std::shared_ptr<ModalHost> const& host)",
        "inline void PushModalEntry(",
        "inline void RemoveModalEntry(",
        "if (*closing || *suspended) return;",
        "if (*closing || *suspended || *didAct) return;",
    ] {
        assert!(scene.contains(part), "bern_ui_scene.inl missing `{part}`");
    }
    assert!(
        !scene.contains("ShowModal("),
        "Modal and Alert must route through ModalHost rather than uncoordinated ShowModal()"
    );

    // 2. MakePopover lifts DefaultFlyoutPresenterStyle's 456 DIP MaxWidth cap
    // and disables horizontal scrolling on its own FlyoutPresenter style
    // without mutating PresenterTheme or default popover padding.
    let popover_start = features
        .find("inline double PopoverMaxWidth(")
        .expect("PopoverMaxWidth definition");
    let popover_end = features[popover_start..]
        .find("struct PopoverButtonProps")
        .map(|o| popover_start + o)
        .expect("end of MakePopover");
    let popover = &features[popover_start..popover_end];
    for part in [
        "MonitorFromWindow(win->hwnd, MONITOR_DEFAULTTONEAREST)",
        "xaml::FrameworkElement::MaxWidthProperty()",
        "controls::ScrollViewer::HorizontalScrollModeProperty()",
        "controls::ScrollMode::Disabled",
        "controls::ScrollViewer::HorizontalScrollBarVisibilityProperty()",
        "controls::ScrollBarVisibility::Disabled",
        "popover->cachedMaxWidth = maxW;",
    ] {
        assert!(
            popover.contains(part),
            "PopoverMaxWidth/MakePopover missing `{part}`"
        );
    }
    assert!(
        !popover.contains("controls::Control::PaddingProperty()"),
        "MakePopover must preserve DefaultFlyoutPresenterStyle padding for existing popovers"
    );
    let presenter_start = widgets
        .find("inline xaml::Style PresenterTheme(")
        .expect("PresenterTheme definition");
    let presenter_end = widgets[presenter_start..]
        .find("struct ThemedAcrylicBackdrop")
        .map(|o| presenter_start + o)
        .expect("end of PresenterTheme");
    let presenter = &widgets[presenter_start..presenter_end];
    assert!(
        !presenter.contains("MaxWidthProperty()"),
        "PresenterTheme must remain shared and unmodified"
    );
}

#[test]
fn winui3_lazy_grid_tracks_scrollviewer_viewport_through_ancestor_transitions() {
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    let lazy_grid_start = features
        .find("inline void LazyGrid(")
        .expect("LazyGrid definition");
    let lazy_grid_end = features[lazy_grid_start..]
        .find("struct LazyRowPanel")
        .map(|o| lazy_grid_start + o)
        .expect("end of LazyGrid");
    let lazy_grid = &features[lazy_grid_start..lazy_grid_end];

    for part in [
        "if (grid->blind || (grid->scrolls && scroll && scroll->viewer.get())) look();",
        "loadedToken = panel.Loaded(follow);",
        "if (loadedToken.value) impl->Loaded(loadedToken);",
        "if (port > 0) grid->sight = Rect{0, y, static_cast<float>(panel.ActualWidth()), port};",
    ] {
        assert!(lazy_grid.contains(part), "LazyGrid missing `{part}`");
    }
    assert!(
        !lazy_grid.contains("if (grid->disposed || !grid->blind) return;"),
        "LazyGrid scroll follow handler must not skip ScrollViewer updates when EffectiveViewport is non-negative"
    );

    let panel_start = features
        .find("struct LazyGridPanel")
        .expect("LazyGridPanel definition");
    let panel_section = &features[panel_start..lazy_grid_start];
    assert_eq!(
        panel_section
            .matches("if (!sight || sight->Height <= 0 || laidWidth < 0) return {0, first};")
            .count(),
        2,
        "LazyGridPanel VisibleRange and Wanted must both guard non-positive sight height"
    );
    assert_eq!(
        panel_section
            .matches("if (guess <= 0 && !CellHeight(cell)) return {0, (std::min)(rows, MeasuredZeroRows() + first)};")
            .count(),
        2,
        "LazyGridPanel VisibleRange and Wanted must probe past zero-height leading rows"
    );

    let row_panel_start = features
        .find("struct LazyRowPanel")
        .expect("LazyRowPanel definition");
    let row_fn_start = features[row_panel_start..]
        .find("inline void LazyRow(")
        .map(|o| row_panel_start + o)
        .expect("LazyRow definition");
    let row_panel_section = &features[row_panel_start..row_fn_start];
    assert_eq!(
        row_panel_section
            .matches("if (guess <= 0) return {0, (std::min)(count, MeasuredZeroItems() + first)};")
            .count(),
        2,
        "LazyRowPanel VisibleRange and Wanted must probe past zero-width leading items"
    );
}

#[test]
fn winui3_lazy_row_tracks_scrollviewer_viewport_through_ancestor_transitions() {
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    let lazy_row_start = features
        .find("inline void LazyRow(")
        .expect("LazyRow definition");
    let lazy_row_end = features[lazy_row_start..]
        .find("struct WheelTarget")
        .map(|o| lazy_row_start + o)
        .expect("end of LazyRow");
    let lazy_row = &features[lazy_row_start..lazy_row_end];

    for part in [
        "auto content = viewer.Content().try_as<xaml::UIElement>();",
        "if (port > 0) row->sight = Rect{x, 0, port, static_cast<float>(panel.ActualHeight())};",
        "if (hook->viewer.get()) {\n            look();\n            if (!row->Current()) row->Later();\n            return;\n        }",
        "if (row->blind || hook->viewer.get()) look();",
    ] {
        assert!(lazy_row.contains(part), "LazyRow missing `{part}`");
    }
    assert!(
        !lazy_row.contains("if (row->disposed || hook->viewer.get()) return;"),
        "LazyRow Loaded handler must still refresh viewport and schedule update when ScrollViewer is already attached"
    );
    assert!(
        !lazy_row.contains("viewer.Content().as<xaml::UIElement>()"),
        "LazyRow must use try_as<xaml::UIElement>() instead of throwing as<>()"
    );
}

#[test]
fn first_frame_caption_height_waits_for_native_title_bar() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let fit = windows
        .split_once("inline void FitCaptionHeight(Win& win) {")
        .unwrap()
        .1
        .split_once("\n}")
        .unwrap()
        .0;
    let finish = windows
        .split_once("inline void FinishInitialChrome(")
        .unwrap()
        .1
        .split_once("\n}")
        .unwrap()
        .0;
    let extend = finish
        .find("win->window.ExtendsContentIntoTitleBar(true);")
        .unwrap();
    let set = finish
        .find("win->window.SetTitleBar(win->titleBar);")
        .unwrap();
    let height = finish
        .find("FitCaptionHeight(*win);")
        .expect("synchronize caption height once the title bar is extended");
    assert!(extend < set && set < height);
    assert!(
        fit.contains("if (win.initialChromePending || !win.window || !UnifiedHeader(win)) return;")
    );
    assert!(fit.contains(
        "win.unifiedTall.Peek() ? TitleBarHeightOption::Tall : TitleBarHeightOption::Standard"
    ));
    assert!(fit.contains("if (bar.PreferredHeightOption() != wanted)"));
}

#[test]
fn first_frame_startup_is_single_use_and_scoped_to_plain_primary_windows() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let guard = windows
        .split_once("inline bool CanStagePrimary(")
        .unwrap()
        .1;
    let guard = guard
        .split_once("inline void RevealMountedWindow(")
        .unwrap()
        .0;
    for check in [
        "#if BERN_WINUI && BERN_FIRST_FRAME",
        "app->statusItem",
        "Host::openedFiles",
        "app->catalog.primary",
        "!def.unified",
        "def.icon",
        "def.dialog",
        "def.multi",
        "def.noActivate",
        "other.dialog",
        "other.attachTo",
        "other.initialOpen",
    ] {
        assert!(guard.contains(check), "missing startup guard {check}");
    }
    let open = windows.split_once("inline std::string Open(").unwrap().1;
    let open = open.split_once("inline void Show(").unwrap().0;
    let menu = open.find("MenuBarArea::Mount").unwrap();
    let icons = open.find("composeFirst = BeginInitialChrome(win)").unwrap();
    let reveal = open
        .find("if (composeFirst) RevealOnFirstFrame(win)")
        .unwrap();
    assert!(menu < icons && icons < reveal);
    // A Watch can perform these operations synchronously while mounting.
    // Finish title-bar setup before the operation, never after fullscreen.
    let ops = windows.split_once("namespace WindowOps {").unwrap().1;
    for action in ["ToggleFullscreen", "Open", "Activate", "Close"] {
        let signature = format!("inline void {action}(Ctx const&");
        let body = ops
            .split_once(&signature)
            .unwrap()
            .1
            .split_once("\n}")
            .unwrap()
            .0;
        let finish = body.find("FinishInitialChrome(ctx.win);").unwrap();
        let operation = body.find(&format!("WindowManager::{action}(")).unwrap();
        assert!(finish < operation);
    }
    for check in [
        "initial && CanStagePrimary(*win)",
        "if (!detach()) return",
        "current->generation != generation",
        "source.Content(root)",
        "Open(def.id, {}, true)",
        "Open(app->catalog.primary)",
        "else RevealMountedWindow(win)",
    ] {
        assert!(windows.contains(check), "missing startup safeguard {check}");
    }
}

#[test]
fn winui_initial_split_claims_once_and_attaches_both_panes_before_activation() {
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let split = widgets.split_once("inline void SplitPane(").unwrap().1;
    let split = split.split_once("auto lastAppliedEff").unwrap().0;
    for guard in [
        "#if BERN_WINUI && BERN_FIRST_FRAME",
        "ctx.win->initialChromePending",
        "ctx.win->unifiedMenuBar",
        "ctx.win->menuBar",
        "if (stage && ctx.win->initialChromePending && !ctx.win->closed)",
        "Reactive::OnImmediateCleanup(",
        "win->attachInitialPanes = nullptr",
    ] {
        assert!(split.contains(guard), "missing split guard {guard}");
    }
    let claim = split
        .find("std::exchange(ctx.win->initialSplitClaimed, true)")
        .unwrap();
    let first = split.find("first(Parent::Aligned").unwrap();
    let second = split.find("second(Parent::Aligned").unwrap();
    let defer = split
        .find("attachInitialPanes = [weakGrid, pane1, pane2]")
        .unwrap();
    assert!(claim < first && first < second && second < defer);
    assert!(split[defer..].contains("target.Children().Append(pane2)"));
    assert!(split[defer..].contains("target.Children().InsertAt(0, pane1)"));
    assert!(core.contains("std::exchange(attachInitialPanes, {})()"));
    assert!(
        windows
            .contains("if (!stagePanes || win->initialFocusRequested) win->AttachInitialPanes()")
    );
    let reveal = windows
        .split_once("inline void RevealOnFirstFrame(")
        .unwrap()
        .1;
    let reveal = reveal.split_once("inline std::string Open(").unwrap().0;
    let attach = reveal
        .find("FinishInitialChrome(current.get());")
        .expect("mount both panes before allowing native input");
    let activate = reveal.find("RevealMountedWindow(current);").unwrap();
    let recheck = reveal.find("current->generation != generation").unwrap();
    assert!(attach < recheck && recheck < activate);
    assert_eq!(reveal.matches("AfterInitialFrame(").count(), 2);
    assert!(!reveal[activate..].contains("AttachInitialPanes"));
    assert!(windows.contains("DispatcherQueuePriority::Low, run"));
    assert!(windows.contains("CompositionTarget::Rendered(state->token)"));
    let show = windows
        .split_once("inline void Show(Win& win) {")
        .unwrap()
        .1;
    let finish = show.find("FinishInitialChrome(&win);").unwrap();
    assert!(show[..finish].contains("InitialMount rollback"));
    assert!(show[finish..].starts_with(
        "FinishInitialChrome(&win);\n    if (win.closed) return;\n    ResumeInitialRedraw(win);"
    ));
    let session = windows
        .split_once("inline void Handle(uint64_t request,")
        .unwrap()
        .1;
    let attach = session
        .find("WindowManager::FinishInitialChrome(primary.get());")
        .unwrap();
    assert!(attach < session.find("Run(request, index, reader);").unwrap());
}

#[test]
fn winui_initial_split_joins_loading_and_rechecks_before_reveal() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let loading = windows.split_once("*token = win->root.Loading(").unwrap().1;
    let loading = loading
        .split_once("win->initialContentSet = true;")
        .unwrap()
        .0;
    let finish = loading
        .find("FinishInitialChrome(current.get(), true);")
        .unwrap();
    let attach = loading.find("current->AttachInitialPanes();").unwrap();
    assert!(loading[finish..attach].contains(
        "!current->closed && !current->hiddenReusable && current->generation == generation"
    ));
    let frame = windows
        .split_once("inline void AfterInitialFrame(")
        .unwrap()
        .1;
    let (frame, reveal) = frame.split_once("inline void RevealOnFirstFrame(").unwrap();
    for guard in [
        "if (!std::exchange(state->active, false)) return false;",
        "if (!detach()) return;",
        "current->closed || current->hiddenReusable || current->generation != generation",
        "|| !current->hwnd || current->shownOnce) return;",
        "win->scope->OnDispose([detach] { detach(); });",
        "DispatcherQueuePriority::Low, run",
    ] {
        assert!(frame.contains(guard), "missing frame guard {guard}");
    }
    for event in ["Rendering", "Rendered"] {
        assert!(frame.contains(&format!("CompositionTarget::{event}(state->token);")));
        assert!(frame.contains(&format!(
            "state->token = media::CompositionTarget::{event}([run]"
        )));
    }
    let first = reveal
        .find("AfterInitialFrame(win, InitialPass::Composed,")
        .unwrap();
    let guard = reveal.find("if (current->initialSplitClaimed)").unwrap();
    let next = reveal
        .find("AfterInitialFrame(current, InitialPass::Arranged, RevealMountedWindow);")
        .unwrap();
    assert!(first < guard && guard < next);
    assert!(reveal[next..].contains(
        "else
            RevealMountedWindow(current);"
    ));
}

#[test]
fn a_one_shot_default_focus_timer_keeps_synchronous_activation() {
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let focus = widgets.split_once("inline void DefaultFocus(").unwrap().1;
    let flag = focus
        .find("if (ctx.win->initialChromePending) ctx.win->initialFocusRequested = true;")
        .unwrap();
    assert!(
        flag < focus
            .find("Host::After(std::chrono::milliseconds(0)")
            .unwrap()
    );
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let finish = windows
        .split_once("inline void FinishInitialChrome(")
        .unwrap()
        .1;
    let attach = finish
        .find("win->initialFocusRequested) win->AttachInitialPanes();")
        .unwrap();
    let synchronous = finish.find("if (win->initialFocusRequested) {\n        FinishInitialChrome(win.get());\n        return false;").unwrap();
    assert!(attach < synchronous);
    assert!(windows.contains("else RevealMountedWindow(win);"));
}

#[test]
fn winui_prepares_registered_views_only_on_first_launch_and_balances_initial_redraw() {
    let main = include_str!("../templates/cpp/bern_main.cpp");
    let claim = main.find("if (!bern::Host::Claim(").unwrap();
    let start = main.find("if (auto code = RunWinUI())").unwrap();
    assert!(claim < start);
    let run = main
        .split_once("static std::optional<int> RunWinUI() {")
        .unwrap()
        .1;
    let found = run
        .find("if (!bootstrapped && !inbox) return std::nullopt;")
        .unwrap();
    let prepare = run.find("bern::Host::WinUIStartup::Run();").unwrap();
    assert!(found < prepare && prepare < run.find("int code = BernRunWinUI(").unwrap());
    assert!(run[found..prepare].contains("#if BERN_FIRST_FRAME"));
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let open = windows.split_once("inline std::string Open(").unwrap().1;
    assert!(open.contains("firstFrame && hwnd && !IsWindowVisible(hwnd)"));
    assert!(open.contains("SendMessageW(hwnd, WM_SETREDRAW, FALSE, 0);"));
    let resume = windows
        .split_once("inline void ResumeInitialRedraw(")
        .unwrap()
        .1;
    assert!(resume.contains("std::exchange(win.initialRedrawSuspended, false)"));
    assert!(resume.contains("SendMessageW(win.hwnd, WM_SETREDRAW, TRUE, 0);"));
    assert!(resume.contains("ResumeInitialRedraw(*win);\n        win->window.Activate();"));
    assert!(windows.contains("if (!initialChromePending && !full"));
    assert!(windows.contains("current->root.Loading(*token);"));
    assert!(windows.contains("FinishInitialChrome(current.get(), true);"));
}

#[test]
fn early_return_uses_only_members_available_to_the_compiled_frontend() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let open = windows.split_once("inline std::string Open(").unwrap().1;
    let end = open
        .split_once("if (composeFirst) RevealOnFirstFrame(win);")
        .unwrap()
        .0;
    // Islands has no shownOnce, including when an opt-in dual build
    // defines BERN_FIRST_FRAME for both translation units.
    let (guard, code) = end
        .rsplit_once("#if BERN_WINUI && BERN_FIRST_FRAME\n")
        .unwrap();
    assert!(guard.contains("#if !BERN_WINUI"));
    assert_eq!(
        code.trim(),
        "if (firstFrame && (win->closed || win->hiddenReusable || win->shownOnce)) return win->id;\n#endif"
    );
}

#[test]
fn parallel_engine_is_optional_and_callbacks_wait_for_the_ui_thread() {
    let base = include_str!("../templates/cpp/bern_base.cpp");
    let ui = include_str!("../templates/cpp/bern_ui_windows.inl");
    let run = ui
        .split_once("inline int Run(AppDef const& definition, std::wstring")
        .unwrap()
        .1;
    let start = run
        .find("boot.emplace(app->catalog, ResourcesDirectory());")
        .unwrap();
    assert!(run[..start].contains("#if BERN_PARALLEL_ENGINE"));
    assert!(run[..start].contains("WindowManager::all.empty()"));
    assert!(run[..start].contains("CanStagePrimary(def)"));
    assert!(run[..start].contains("bern::Text::Install(app->catalog);"));
    assert!(start < run.find("xaml::Application::Start(").unwrap());
    let fallback = run
        .split_once("inline int Run(AppDef const& definition) {")
        .unwrap()
        .1;
    assert!(!fallback.contains("boot.emplace"));
    assert!(ui.contains("firstFrame && preparedPrimary"));
    let launch = ui.split_once("inline bool Launch(").unwrap().1;
    assert!(
        launch.find("preparedPrimary = xaml::Window()").unwrap()
            < launch.find("Host::Start(").unwrap()
    );
    let ready = launch.find("Host::InitialEngine::Ready()").unwrap();
    assert!(launch.find("bool launched = Launch(Resources())").unwrap() < ready);
    assert!(launch[..ready].contains(
        "launched && Host::InitialEngine::Pending() && WindowManager::CanReceiveStartup()"
    ));
    let can_receive = ui
        .split_once("inline bool CanReceiveStartup()")
        .unwrap()
        .1
        .split_once("inline void ReleasePreparedPrimary")
        .unwrap()
        .0;
    assert!(can_receive.contains("!quitting && std::any_of(all.begin(), all.end()"));
    assert!(can_receive.contains("win && !win->closed && !win->hiddenReusable && win->hwnd"));
    assert!(!can_receive.contains("PrimaryHwnd()"));
    let rollback = ui.split_once("inline void AbortInitialWindow(").unwrap().1;
    assert!(
        rollback.find("win->initialOpenFailed = true;").unwrap()
            < rollback.find("Ended(win);").unwrap()
    );
    assert!(rollback.find("Ended(win);").unwrap() < rollback.find("win->window.Close();").unwrap());
    assert!(rollback.contains("std::uncaught_exceptions() > exceptions"));
    assert!(ui.contains("if (win.initialOpenFailed) return;"));
    let mount = ui
        .split_once("InitialMount rollback{firstFrame ? win : nullptr};")
        .unwrap()
        .1;
    assert!(
        mount
            .find("std::exchange(preparedPrimary, nullptr)")
            .unwrap()
            < mount.find("Mount(win, host, page)").unwrap()
    );
    assert!(mount.contains(
        "bool const composeFirst = BeginInitialChrome(win);\n    if (firstFrame && win->closed)"
    ));
    assert_eq!(
        ui.matches("if (current->generation == generation) AbortInitialWindow(current)")
            .count(),
        2
    );
    assert!(ui.contains("WindowManager::InitialMount rollback{primary};"));
    assert!(ui.contains("InitialMount rollback{win->initialChromePending || win->attachInitialPanes ? Find(win) : nullptr}"));
    let gate = base.split_once("case kRun:").unwrap().1;
    assert!(
        gate.find("if (InitialEngine::Pending()) return 0;")
            .unwrap()
            < gate.find("Drain();").unwrap()
    );
    assert!(gate.contains("Post([] { if (onActivate) onActivate(); });"));
    let start = base.split_once("InitialEngine::InitialEngine(").unwrap().1;
    let worker = start
        .split_once("worker = std::thread(")
        .unwrap()
        .1
        .split_once("});")
        .unwrap()
        .0;
    assert!(worker.contains("RoInitialize(RO_INIT_MULTITHREADED)"));
    assert!(worker.contains("RoUninitialize();"));
    assert!(worker.contains("result = MakeEngine("));
    for disallowed in ["ReceiveState", "xaml::", "handle =", "PrepareEngine("] {
        assert!(!worker.contains(disallowed));
    }
    let take = start
        .split_once("bool InitialEngine::TakeResult(")
        .unwrap()
        .1;
    assert!(
        take.find("worker.join();").unwrap() < take.find("if (!invoked) return false;").unwrap()
    );
    assert!(take.contains("out = std::exchange(result, nullptr)"));
    assert!(take.contains("failure = std::exchange(error, BernBuffer{})"));
    let teardown = start
        .split_once("InitialEngine::~InitialEngine()")
        .unwrap()
        .1;
    assert!(
        teardown.find("worker.join();").unwrap() < teardown.find("bern_app_stop(result);").unwrap()
    );
    assert!(teardown.contains("if (error.ptr) bern_buffer_free(error)"));
    let install = base
        .split_once("std::optional<std::string> Start(Catalog const& app")
        .unwrap()
        .1;
    assert!(
        install.find("initialEngine->TakeResult(").unwrap()
            < install.find("handle = app_handle;").unwrap()
    );
    assert!(install.find("handle = app_handle;").unwrap() < install.find("ReceiveState(").unwrap());
}

#[test]
fn status_item_source_template_title_and_panel_generate_for_winui3() {
    let protocol = r#"
#[bern::protocol(namespace = "statuspanel", version = 1)]
pub mod statuspanel {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub badge: Option<MediaSource>,
        pub monochrome: bool,
        #[content]
        pub status_title: String,
    }

    #[commands]
    pub trait Commands {
        fn refresh(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use statuspanel_protocol::statuspanel;

#[component]
pub fn app(app: statuspanel::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Text(content: tr! { "en" => "Main body" })
            }
            Window(id: popover, title: tr! { "en" => "Quick Panel" }, role: utility, width: 320, height: 240) {
                Text(content: tr! { "en" => "Panel body" })
            }
            StatusItem(
                label: tr! { "en" => "Status" },
                source: app.badge,
                template: app.monochrome,
                title: app.status_title,
                panel: popover,
            ) {
                CommandItem(id: refresh, label: tr! { "en" => "Refresh" }) => app.refresh()
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-status-item-props-project");
    let _ = std::fs::remove_dir_all(&dir);
    for (package, source) in [
        ("statuspanel-protocol", protocol),
        ("statuspanel-ui", ui),
        ("statuspanel-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "statuspanel"
bundle_id = "dev.bern.statuspanel"
version = "0.1.0"
name = { "en" = "Status Panel" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "statuspanel-protocol"
source = "statuspanel-protocol/src/lib.rs"

[engine]
package = "statuspanel-core"
type = "statuspanel_core::Engine"

[ui]
package = "statuspanel-ui"
sources = ["statuspanel-ui/src/lib.rs"]
root = "app"

[targets.windows]
platform = "windows"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let problems = WinUi3Windows.check(&compiled.app, &windows_target(&config));
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    let output = root.join("target/bern-test/winui3-status-item-props");
    let _ = std::fs::remove_dir_all(&output);
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target: windows_target(&config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated_ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    for expected in [
        "item.source = [](Ctx const& c) { return R::Url(",
        "item.templated = [](Ctx const& c) -> bool { return R::Truthy(",
        "item.title = [](Ctx const& c) { return R::Plain(",
        "item.panel = \"popover\";",
    ] {
        assert!(
            generated_ui.contains(expected),
            "missing `{expected}`:\n{generated_ui}"
        );
    }
    let rc = std::fs::read_to_string(output.join("app/app.rc")).unwrap();
    assert!(
        !rc.contains("status-light.ico"),
        "source-only StatusItem must not emit static status-light.ico resource:\n{rc}"
    );

    // Runtime templates must support dynamic WIC icon decoding/tinting, tooltip
    // title concatenation, anchored panel toggling, and safe GDI icon cleanup.
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    for expected in [
        "std::function<std::optional<std::string>(Ctx const&)> source;",
        "bool (*templated)(Ctx const&) = nullptr;",
        "Str title;",
        "std::string panel;",
    ] {
        assert!(
            core.contains(expected),
            "bern_ui_core.inl missing `{expected}`"
        );
    }
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    for expected in [
        "inline HICON CreateSourceIcon(",
        "GUID_WICPixelFormat32bppBGRA",
        "CreateIconIndirect(&info)",
        "inline void SyncSource(bool notify)",
        "DestroyIcon(previous);",
        "DestroyIcon(sourceIconHandle);",
        "inline POINT ComputePanelPosition(",
        "inline void TogglePanel(std::string const& panelId)",
        "Shell_NotifyIconGetRect(&niid, &iconRect)",
        "WindowManager::ReopenPrimary();",
        "case WM_CONTEXTMENU:",
        "L\" \\u00B7 \"",
    ] {
        assert!(
            windows.contains(expected),
            "bern_ui_windows.inl missing `{expected}`"
        );
    }
    compile(&output);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn winui3_covering_caption_buttons_keep_awake_and_avoid_button_click_fallthrough() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");

    for part in [
        "bool pendingCaptionRestore = false;",
        "bool coveringCaptionSet = false;",
        "winrt::Windows::Graphics::RectInt32 coveringCaptionRect{};",
        "#if BERN_WINUI\ninline bool IsPointInCaptionButtons(Win const& win, winrt::Windows::Foundation::Point const& pt);\ninline void QueueTitleBarPassthrough(Win* win);",
    ] {
        assert!(core.contains(part), "bern_ui_core.inl missing `{part}`");
    }

    for part in [
        "inline bool PointerHitsCaptionButtons(Win* win, xaml::UIElement const& element, xaml::Input::PointerRoutedEventArgs const& args)",
        "win->covering.Peek() <= 0 && win->underBars.Peek() <= 0",
        "WindowManager::IsPointInCaptionButtons(*win, pos)",
        "inline void ButtonClicks(Win* win, controls::Button const& button,",
        "ButtonClicks(ctx.win, button, run.activate, Run(ctx, props.doubleTap), drag, repeat, props.repeatDelay, props.repeatInterval);",
        "if (guard->suppressedGen == gen) guard->suppressed = false;",
        "if (state->suppressedGen == gen) state->suppressed = false;",
    ] {
        assert!(
            widgets.contains(part),
            "bern_ui_widgets.inl missing `{part}`"
        );
    }

    for part in [
        "inline double FallbackCaptionRightInsetDip(Win const& win) {",
        "return (def.settings || def.utility) ? kTitleBarButtonWidth : (kTitleBarButtonWidth * 3.0);",
        "inline bool IsPointInCaptionButtons(Win const& win, winrt::Windows::Foundation::Point const& pt) {",
        "if (rightInset <= 0) rightInset = FallbackCaptionRightInsetDip(win);",
        "if (win.mouse == Win::Mouse::At && IsPointInCaptionButtons(win, win.mousePoint)) return std::nullopt;",
        "win.root.XamlRoot().RasterizationScale()",
        "if (fallbackRight <= 0) fallbackRight = FallbackCaptionRightInsetDip(win);",
        "if (win.coveringCaptionSet) {",
        "win.coveringCaptionSet = false;",
        "win.coveringCaptionRect = {};",
        "QueueTitleBarCaptionRestore(win);",
        "bool doCaptionRestore = raw->pendingCaptionRestore;",
        "if (doCaptionRestore && !liveCovered && !raw->chromeHidden && !raw->fullscreen.Peek() && raw->titleBar) {",
        "if ((doTitleBarContent || drag.has_value() || doUnifiedCoverSync)",
        "winrt::Microsoft::UI::Input::NonClientRegionKind::Caption",
    ] {
        assert!(
            windows.contains(part),
            "bern_ui_windows.inl missing `{part}`"
        );
    }

    // `SyncTitleBarPassthrough` must stay in `BERN_WINUI` without referencing
    // Islands-only `kCaptionButtonWidth` and must delegate ordinary-page
    // `SetTitleBar` rebinding to `QueueTitleBarTweaks` rather than racing it.
    let passthrough = windows
        .split_once("inline void SyncTitleBarPassthrough(Win& win) {")
        .expect("SyncTitleBarPassthrough in bern_ui_windows.inl")
        .1
        .split_once("inline void QueueTitleBarPassthrough(Win* win) {")
        .expect("SyncTitleBarPassthrough end")
        .0;
    assert!(
        !passthrough.contains("kCaptionButtonWidth"),
        "SyncTitleBarPassthrough must not reference Islands-only kCaptionButtonWidth"
    );
    assert!(
        !passthrough.contains("SetTitleBar("),
        "SyncTitleBarPassthrough must not directly rebind SetTitleBar"
    );
}

#[test]
fn marquee_overflow_mode_and_text_box_yields() {
    let protocol = r#"
#[bern::protocol(namespace = "banner", version = 1)]
pub mod banner {
    use bern::prelude::*;

    #[state]
    pub struct State {
        #[content]
        pub title: String,
        #[content]
        pub track_key: String,
        pub paused: bool,
        pub effect: String,
    }

    #[commands]
    pub trait Commands {
        fn noop(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;
use banner_protocol::banner;

#[component]
pub fn main_view(app: banner::Client) -> impl View {
    ui! {
        Column(gap: 8) {
            Marquee(duration: 8) {
                Text(content: tr! { "en" => "Ticker line" })
            }
            Marquee(duration: 10, paused: app.paused, mode: overflow, align: center, reset_key: app.track_key) {
                Text(content: app.title, effect: app.effect)
            }
        }
    }
}

#[component]
pub fn app(app: banner::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Banner" }, initial: open) {
                main_view(app: app)
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-marquee-overflow-src");
    let output = root.join("target/bern-test/winui3-marquee-overflow");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&output);
    for (package, source) in [
        ("banner-protocol", protocol),
        ("banner-ui", ui),
        ("banner-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        r#"
[app]
id = "banner"
bundle_id = "dev.bern.banner"
version = "0.1.0"
name = { "en" = "Banner" }

[languages]
supported = ["en"]
default = "en"

[protocol]
package = "banner-protocol"
source = "banner-protocol/src/lib.rs"

[engine]
package = "banner-core"
type = "banner_core::Engine"

[ui]
package = "banner-ui"
sources = ["banner-ui/src/lib.rs"]
root = "app"

[targets.windows]
platform = "windows"
"#,
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let target = windows_target(&config);
    let problems = WinUi3Windows.check(&compiled.app, &target);
    assert!(
        problems.iter().all(|problem| !problem.is_error()),
        "{problems:?}"
    );
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: output.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    for file in &files {
        let path = output.join(&file.path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, &file.contents).unwrap();
    }
    let generated_ui = std::fs::read_to_string(output.join("app/app_ui.inl")).unwrap();
    for expected in [
        "B::Marquee(p, c, {.duration = B::Len(8.0)}, ",
        ".duration = B::Len(10.0), .paused = [](Ctx const& c)",
        ".mode = \"overflow\", .align = \"center\", .resetKey = [](Ctx const& c)",
    ] {
        assert!(
            generated_ui.contains(expected),
            "missing `{expected}`:\n{generated_ui}"
        );
    }

    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    for expected in [
        "selfRole == L\"bern-text-box\"",
        "if (selfRole == L\"bern-colored\")",
        "presenter.Content().try_as<xaml::UIElement>()",
        "Yields(content)",
    ] {
        assert!(
            core.contains(expected),
            "bern_ui_core.inl missing `{expected}`"
        );
    }
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    for expected in [
        "SetRole(presenter, L\"bern-colored\");",
        "SetRole(container, L\"bern-text-box\");",
        "SetRole(holder, L\"bern-text-box\");",
    ] {
        assert!(
            widgets.contains(expected),
            "bern_ui_widgets.inl missing `{expected}`"
        );
    }
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");
    for expected in [
        "char const* mode = nullptr;",
        "char const* align = nullptr;",
        "Get resetKey;",
        "std::function<void(bool)> onOverflowChanged;",
        "clip.Rect(Rect{0.0f, -4.0f, final.Width, final.Height + 8.0f});",
    ] {
        assert!(
            scene.contains(expected),
            "bern_ui_scene.inl missing `{expected}`"
        );
    }
    compile(&output);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn modal_dismiss_covers_container_border_smoke_layer_and_escape_without_focusable_children() {
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");

    let helpers_start = scene
        .find("inline void MakeModalBackdropHitTestable(")
        .expect("MakeModalBackdropHitTestable definition");
    let modal_end = scene[helpers_start..]
        .find("// Alerts")
        .map(|o| helpers_start + o)
        .expect("end of Modal section");
    let modal_section = &scene[helpers_start..modal_end];

    for part in [
        // Container Border + inner Panel hit-testing for WinUI 3 DefaultContentDialogStyle
        "if (auto border = child.try_as<controls::Border>())",
        "if (!border.Background()) border.Background(transparent());",
        "if (auto panel = inner.try_as<controls::Panel>(); panel && !panel.Background())",
        "else if (auto panel = child.try_as<controls::Panel>(); panel && !panel.Background())",
        // Nested popup / ComboBox guard for Escape and outside clicks (top-to-bottom Z-order)
        "inline bool HasOverlayPopupAboveModal(",
        "if (isSelf) break;",
        "if (child.try_as<xaml::Shapes::Rectangle>()) continue;",
        "if (child.try_as<controls::ToolTip>()) continue;",
        "if (auto combo = node.try_as<controls::ComboBox>(); combo && combo.IsDropDownOpen())",
        // Focus fallback when Modal content has no focusable children (temporary IsTabStop + no focus ring)
        "inline void EnsureModalFocus(",
        "xaml::Input::FocusManager::FindFirstFocusableElement(content)",
        "dialog.IsTabStop(true);",
        "if (!dialog.Focus(xaml::FocusState::Programmatic))",
        "dialog.UseSystemFocusVisuals(false);",
        "lostFocusToken = dialog.LostFocus(",
        "if (lostFocusToken.value) dialog.LostFocus(lostFocusToken);",
        "dialog.IsTabStop(false);",
        // ShortcutInput recording & handled-key guard on Escape
        "if (args.Handled() || shortcutRecording || *closing || *suspended || args.Key() != winrt::Windows::System::VirtualKey::Escape) return;",
        // Sibling SmokeLayer Shapes::Rectangle PointerPressed + dedup + cleanup
        "struct ModalSmokeBinding {",
        "winrt::weak_ref<xaml::Shapes::Rectangle> rect{nullptr};",
        "auto rect = popup.Child().try_as<xaml::Shapes::Rectangle>();",
        "if (auto bound = item.rect.get(); bound && bound == rect)",
        "auto token = rect.PointerPressed(",
        "if (!h || !e || h->showing != e) return;",
        "MakeModalBackdropHitTestable(d);",
        "attachSmoke();",
        "EnsureModalFocus(d, weakContent.get());",
        // Root PreviewKeyDown fallback + strict cleanup revocation
        "rootEscToken = root.PreviewKeyDown(handleEscape);",
        "if (rootEscToken.value) root.PreviewKeyDown(rootEscToken);",
        "rect.PointerPressed(item.token);",
        "smokeBindings->clear();",
    ] {
        assert!(
            modal_section.contains(part),
            "bern_ui_scene.inl Modal section missing `{part}`"
        );
    }
}

#[test]
fn quit_waits_for_the_current_save_and_fullscreen_restore() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let body = windows
        .split_once("inline void ContinueQuit() {")
        .unwrap()
        .1;
    assert!(body.contains("WindowManager::RequestQuit();"));
    assert!(body.find("ChangeFullscreen(win, true);").unwrap() < body.find("Quit();").unwrap());
    assert!(body.contains("step->save = target->closeAfterSave;"));
    assert!(body.contains("if (result.outcome != CloseResult::Closed) return;"));
    assert!(windows.contains("quitPending->save == ticket"));
    assert!(windows.contains("quitPending->confirmation == confirmation"));
    assert!(windows.contains("quitPending->confirmation != pending.id"));
    assert!(body.contains("step->confirmation = pending->id;"));
    assert!(windows.contains("quit->confirmation = pending.id;"));
    assert!(windows.contains("step != quitPending"));
    assert!(windows.contains("if (waiting) quitPending.reset();"));
    assert!(windows.contains("NextQuitStep(waiting, result);"));
    assert!(!windows.contains("if (quitPending) ContinueQuit();"));
}

#[test]
fn presentation_timeout_is_scoped_to_one_command_and_generation() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let perform = windows
        .split_once("inline void Win::Perform(")
        .unwrap()
        .1
        .split_once("namespace WindowManager {")
        .unwrap()
        .0;
    assert!(perform.contains("auto const id = ++nextPresentation;"));
    assert!(perform.contains("wait.id == id"));
    assert!(perform.contains("waits.erase(it);"));
    assert!(perform.contains("generation != instance"));
    assert!(!perform.contains("std::move(waits)"));
    assert!(!perform.contains("waits.clear()"));
}

#[test]
fn superseded_or_failed_close_dialog_does_not_lock_a_reopened_window() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let close = windows
        .split_once("inline CloseResult RequestClose(")
        .unwrap()
        .1;
    let immediate = close
        .split_once("if (close) FinishClose(win, result);")
        .unwrap()
        .0;
    assert!(immediate.contains("win->pending.Set(std::nullopt);"));
    assert!(immediate.contains("DismissDialog(*win);"));
    let failed = close
        .split_once("result = co_await dialog.ShowAsync();")
        .unwrap()
        .1
        .split_once("co_return;")
        .unwrap()
        .0;
    assert!(failed.contains("win->dialog == dialog && win->dialogConfirmation == pending.id"));
    assert!(failed.contains("win->dialog = nullptr;"));
    assert!(failed.contains("win->dialogConfirmation.clear();"));
    assert!(failed.contains("current && current->id == pending.id"));
    assert!(failed.contains("ConfirmClose(win, pending.id, 2u,"));
    assert!(!failed.contains("win->pending.Set(std::nullopt);"));
    assert!(close.contains("if (!presented || presented->id != pending.id)"));
    let parked = windows
        .split_once("win->hiddenReusable = true;")
        .unwrap()
        .1
        .split_once("win->windowShown.Set(false);")
        .unwrap()
        .0;
    assert!(parked.contains("win->pending.Set(std::nullopt);"));
}

#[test]
fn restore_reapplies_the_declared_frame_before_reuse() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let frame = windows
        .split_once("inline void ApplyBorderlessFrame(Win& win) {")
        .unwrap()
        .1
        .split_once("inline void RestoreTitleBar(Win& win) {")
        .unwrap();
    assert!(
        frame
            .0
            .contains("presenter.SetBorderAndTitleBar(false, false);")
    );
    assert!(
        frame
            .0
            .contains("presenter.IsAlwaysOnTop(win.alwaysOnTopActive)")
    );
    assert!(frame.0.contains("WS_POPUP"));
    assert!(frame.0.contains("SWP_NOACTIVATE"));
    assert!(frame.1.contains("ApplyBorderlessFrame(*win);"));
    let restore = frame
        .1
        .split_once("win.titleBar.UpdateLayout();")
        .unwrap()
        .0;
    assert!(restore.contains("if (def.borderless) {"));
    assert!(restore.contains("ApplyBorderlessFrame(win);"));
    assert!(restore.contains("SyncBorderlessResizeRegions(win);"));
    assert!(restore.contains("if (def.resizable == 3) presenter.IsResizable(false);"));
}

#[test]
fn dialog_editor_is_disabled_only_for_its_own_close_decision() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let binding = windows
        .split_once("inline void BindSheetEditor(")
        .unwrap()
        .1
        .split_once("inline void SheetConfirmation(")
        .unwrap()
        .0;
    assert!(windows.contains("if (def.close) BindSheetEditor(win, dialog);"));
    assert!(windows.contains("else dialog.Content(root);"));
    assert!(binding.contains("editor.Content(win->root);"));
    assert!(binding.contains("editor.IsTabStop(false);"));
    assert!(binding.contains("editor.IsEnabled(!pending);"));
    assert!(binding.contains("inside(control)) *previous = winrt::make_weak(control)"));
    assert!(binding.contains("live->generation != instance"));
    assert!(binding.contains("current->id != pending->id"));
    assert!(binding.contains("== dialog.CloseButtonText()"));
    assert!(binding.contains("inside(control) && control.Focus("));
}

#[test]
fn retained_dialog_waits_for_opened_and_tracks_language_and_appearance() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    assert!(
        windows.contains(
            "facts.visibility = !sheetOpened || retrySheet || !windowShown.Peek() ? 2 : 0;"
        )
    );
    assert!(windows.contains("facts.focused = facts.visibility == 0 && owner->focused;"));
    let opened = windows.split_once("target->sheetOpened = true;").unwrap().1;
    assert!(opened.starts_with(
        "\n        target->windowShown.Set(true);\n        target->ScheduleReport();"
    ));
    let failed = windows
        .split_once("win->retrySheet = std::exchange(")
        .unwrap()
        .1;
    assert!(failed.contains("win->windowShown.Set(false);\n        win->ScheduleReport();"));
    assert!(windows.contains("win->sheet ? win->sheet : win->retrySheet) sheet.Language(tag)"));
    assert!(
        windows.contains(
            "win->sheet ? win->sheet : win->retrySheet) B::ApplyLanguageToTree(sheet, tag)"
        )
    );
    assert!(windows.contains("auto sheet = w->sheet ? w->sheet : w->retrySheet;"));
    assert!(windows.contains("if (w->sheet) B::SyncModalSmokeTheme(ownerRoot, theme);"));
}

#[test]
fn sheet_decisions_share_the_original_native_dialog_and_close_protocol() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    assert!(windows.contains("SheetConfirmation(dialog, title, sheet->pending.Get());"));
    assert!(windows.contains("QueueSheetDecision(win, *pending, args.Result());"));
    let show = windows
        .split_once("inline winrt::fire_and_forget ShowDialog(")
        .unwrap()
        .1;
    let guard = show.find("if (win->sheet) {").unwrap();
    assert!(show.contains("!win->root.IsLoaded()"));
    assert!(windows.contains("!other->closed && other->owner == owner.get()"));
    assert!(windows.contains("bool occupied = SheetRootBusy(*owner)"));
    assert!(windows.contains("!win->closed && !win->retrySheet && Host::handle"));
    assert!(windows.contains("SheetUnavailable(win, instance, dialog, win->sheetOpened);"));
    assert!(windows.contains("if (live->retrySheet) RetrySheet(live, owner);"));
    assert!(windows.contains("win->retrySheet = std::exchange(win->sheet, nullptr);"));
    assert!(windows.contains("QueueSheetClose(win);"));
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");
    assert!(scene.contains("host->stack.empty() || !host->presentedSheet.expired()"));
    assert!(windows.contains("B::ScheduleModalSync(owner->modalHost);"));
    assert!(show.contains("win->generation != instance || win->sheet != dialog"));
    assert!(show.contains("!opened && !win->closeRevision && !win->closeAfterSave"));
    assert!(show.contains("ConfirmClose(win, pending->id, 2u,"));
    assert!(show.contains("win->owner ? win->owner->root : win->root"));
    assert!(guard < show.find("dialog.ShowAsync()").unwrap());
    let post = show
        .split_once("inline void QueueSheetDecision(")
        .unwrap()
        .1
        .split_once("using Complete")
        .unwrap()
        .0;
    assert!(post.contains("Host::Post("));
    assert!(post.contains("target->generation != instance"));
    assert!(post.contains("!current || current->id != id"));
    assert!(post.contains("ConfirmClose(target, id, decision,"));
}

#[test]
fn owner_close_checks_dialog_drafts_before_the_session_and_after_restore() {
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let request = windows
        .split_once("inline CloseResult RequestClose(")
        .unwrap()
        .1;
    let ffi = request.find("bern_window_request_close(").unwrap();
    assert!(request[..ffi].contains("SheetBlocksClose(win, result, needs)"));
    assert!(request[..ffi].contains("save_in_progress"));
    let finish = windows.split_once("inline void FinishClose(").unwrap().1;
    let restore = finish.find("ChangeFullscreen(win, true);").unwrap();
    let allow = finish.find("win->allowClose = true;").unwrap();
    assert!(finish[..restore].contains("SheetBlocksClose(win, result)"));
    assert!(finish[restore..allow].contains("SheetBlocksClose(win, result)"));
    let show = windows
        .split_once("inline winrt::fire_and_forget ShowSheet(")
        .unwrap()
        .1;
    let native = show.find("co_await dialog.ShowAsync();").unwrap();
    assert!(
        native
            < show
                .find("Host::Post([owner, win] { SheetReleased(owner.lock(), win); });")
                .unwrap()
    );
}

#[cfg(not(windows))]
#[test]
fn quitting_waits_for_the_matching_native_dialog_to_release_the_root() {
    // Exercise the template's actual guards, quit walk and continuation.
    // Stand in only for transport, presenter operations and native UI.
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let section = |start: &str, end: &str| {
        let tail = &windows[windows.find(start).unwrap()..];
        &tail[..tail.find(end).unwrap()]
    };
    let source = [
        r#"
#include <cassert>
#include <functional>
#include <utility>
#include <cstdint>
#include <memory>
#include <optional>
#include <string>
#include <vector>
struct Fault { std::string code, message; };
using Failure = Fault;
struct CloseResult {
    enum { Closed, Rejected, ConfirmationRequired } outcome = Closed;
    std::string reason;
};
struct Pending { std::string id; };
template<class T> struct Cell { T value{}; T Peek() const { return value; } };
struct Facts { int visibility = 0; bool focused = false; };
struct Win;
struct ModalHost {
    std::weak_ptr<Win> presentedSheet;
    std::vector<int> stack;
    bool showing = false;
};
struct Win {
    Win* owner = nullptr;
    std::shared_ptr<ModalHost> modalHost = std::make_shared<ModalHost>();
    std::shared_ptr<int> sheet, retrySheet, dialog;
    bool closed = false, hiddenReusable = false, allowClose = false;
    uint64_t closeRevision = 0;
    int requests = 0;
    bool attachedHost = false, changingFullscreen = false, needsConfirmation = false;
    uint64_t generation = 1;
    Cell<bool> fullscreen;
    Cell<std::optional<Pending>> pending;
    std::shared_ptr<bool> closeAfterSave;
    void Fail(Fault) { assert(false); }
    bool focused = false, sheetOpened = false;
    int reports = 0;
    Cell<bool> windowShown{true};
    void ScheduleReport() { ++reports; }
    Facts DialogFacts() const {
        Facts facts;
"#,
        section(
            "        facts.visibility = !sheetOpened",
            "        RECT rect{};",
        ),
        r#"
        return facts;
    }
    void NotifyDialog() {
"#,
        section(
            "    if (auto child = modalHost->presentedSheet.lock();",
            "    decltype(waits) done;",
        ),
        r#"
    }
};
using Window = std::shared_ptr<Win>;
std::vector<Window> all;
bool quitting = false;
Win* Evaluate(Win& win) { return &win; }
void RevealQuitTarget(Window const&) {}
void ChangeFullscreen(Window const&, bool) { assert(false); }
void ReportCurrent(char const*) { assert(false); }
void Quit() { quitting = true; }
namespace B { void ScheduleModalSync(std::shared_ptr<ModalHost> const&) {} }
namespace Host {
    std::function<void()> task;
    void Post(std::function<void()> action) { task = std::move(action); }
}
void RequestCloseSafely(Window const& win) { ++win->requests; }
void ShowSheet(Window const& win) { ++win->requests; }
"#,
        section(
            "inline bool SheetRootBusy(",
            "/// A dialog window: a content dialog over",
        ),
        section("inline bool SheetBlocksClose(", "inline void FinishClose("),
        section("struct QuitStep {", "/// Run the window's close check"),
        r#"
CloseResult RequestClose(Window const& win, bool, std::shared_ptr<QuitStep> const&) {
    CloseResult result;
    if (SheetBlocksClose(win, result, win->needsConfirmation)) return result;
    if (win->needsConfirmation) {
        assert(win->modalHost->presentedSheet.expired());
        win->pending.value = Pending{"confirmation"};
        result.outcome = CloseResult::ConfirmationRequired;
    } else {
        win->closed = true;
        std::erase(all, win);
    }
    return result;
}
"#,
        section(
            "inline void ContinueQuit() {",
            "inline winrt::fire_and_forget ShowDialog(",
        ),
        r#"
int main() {
    // Owner activation changes without layout. A hidden draft only becomes
    // focusable again after the native dialog opens on retry.
    {
        auto host = std::make_shared<Win>(), child = std::make_shared<Win>();
        child->owner = host.get();
        child->sheet = std::make_shared<int>();
        host->modalHost->presentedSheet = child;
        host->focused = true;
        host->NotifyDialog();
        assert(!child->reports && !child->DialogFacts().focused);
        child->sheetOpened = true;
        for (bool active : {true, false, true}) {
            host->focused = active;
            host->NotifyDialog();
            assert(child->DialogFacts().focused == active);
        }
        assert(child->reports == 3);
        child->retrySheet = std::exchange(child->sheet, nullptr);
        child->windowShown.value = false;
        host->NotifyDialog();
        assert(child->reports == 3 && child->DialogFacts().visibility == 2);
        child->sheet = std::exchange(child->retrySheet, nullptr);
        host->NotifyDialog();
        assert(child->reports == 3 && !child->DialogFacts().focused);
        child->windowShown.value = true;
        host->NotifyDialog();
        assert(child->reports == 4 && child->DialogFacts().focused);
        child->closed = true;
        host->NotifyDialog();
        assert(child->reports == 4);
    }
    // Esc must unwind Closing first. A more recent event wins.
    for (int mode = 0; mode < 6; ++mode) {
        auto child = std::make_shared<Win>();
        child->sheet = std::make_shared<int>();
        QueueSheetClose(child);
        assert(!child->requests && Host::task);
        if (mode == 1) ++child->generation;
        if (mode == 2) ++child->closeRevision;
        if (mode == 3) child->sheet = std::make_shared<int>();
        if (mode == 4) child->pending.value = Pending{"new"};
        if (mode == 5) child->closeAfterSave = std::make_shared<bool>(true);
        Host::task();
        assert(child->requests == (mode == 0));
    }
    // Retry the original mounted controls only after the modal slot is free.
    {
        auto owner = std::make_shared<Win>(), child = std::make_shared<Win>();
        auto original = std::make_shared<int>();
        child->retrySheet = original;
        child->owner = owner.get();
        owner->modalHost->stack.push_back(1);
        try { RetrySheet(child, owner); assert(false); }
        catch (Fault const& fault) { assert(fault.code == "target_unavailable"); }
        assert(child->retrySheet == original && child->requests == 0);
        owner->modalHost->stack.clear();
        owner->modalHost->showing = true;
        assert(SheetRootBusy(*owner));
        owner->modalHost->showing = false;
        RetrySheet(child, owner);
        assert(child->sheet == original && !child->retrySheet && child->requests == 1);
    }
    for (int mode = 0; mode < 6; ++mode) {
        quitPending.reset();
        auto owner = std::make_shared<Win>(), child = std::make_shared<Win>();
        child->owner = owner.get();
        child->sheet = std::make_shared<int>();
        owner->modalHost->presentedSheet = child;
        all = {owner, child};
        CloseResult direct;
        assert(!SheetBlocksClose(owner, direct));
        child->needsConfirmation = true;
        assert(SheetBlocksClose(owner, direct) && direct.reason == "dialog_close_required");
        child->needsConfirmation = false;
        child->pending.value = Pending{"decision"};
        assert(SheetBlocksClose(owner, direct));
        child->pending.value.reset();
        child->closeAfterSave = std::make_shared<bool>(true);
        ++child->closeRevision;
        child->needsConfirmation = false;
        assert(SheetBlocksClose(owner, direct));
        RequestQuit();
        assert(quitPending && quitPending->save == child->closeAfterSave);
        assert(!quitting && !owner->closed && !child->closed);
        quitPending.reset();
        child->closeAfterSave.reset();
        owner->needsConfirmation = true;
        assert(SheetBlocksClose(owner, direct, true) && direct.reason == "dialog_open");
        if (mode == 5) child->needsConfirmation = true;
        RequestQuit();
        if (mode == 5) {
            assert(child->pending.Peek() && !owner->pending.Peek());
            child->closed = true;
            std::erase(all, child);
            auto current = quitPending;
            NextQuitStep(current, CloseResult{});
        }
        auto waiting = quitPending;
        assert(waiting && waiting->releasingSheet.lock() == child);
        assert(child->closed && !owner->pending.Peek() && !quitting);
        RequestQuit();
        SheetReleased(owner, std::make_shared<Win>());
        assert(quitPending == waiting && owner->modalHost->presentedSheet.lock() == child);
        if (mode == 1) ++owner->generation;
        if (mode == 2) owner->hiddenReusable = true;
        if (mode == 3) owner->closed = true;
        if (mode == 4) quitPending.reset();
        SheetReleased(owner, child);
        bool resume = mode == 0 || mode == 5;
        assert(owner->pending.Peek().has_value() == resume);
        assert(static_cast<bool>(quitPending) == resume);
        assert(!quitting);
    }
}
"#,
    ]
    .concat();
    let dir = std::env::temp_dir().join(format!("bern-owner-quit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cpp = dir.join("owner.cpp");
    let binary = dir.join("owner");
    std::fs::write(&cpp, source).unwrap();
    let compiled = std::process::Command::new("c++")
        .arg("-std=c++20")
        .arg(&cpp)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let result = std::process::Command::new(binary).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn winui3_hover_brush_isolation_and_transparent_transition_colors() {
    let motion = include_str!("../templates/cpp/bern_ui_motion.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");

    // 1. TrackState must clear hover when pointer is canceled, control unloads,
    // or control becomes disabled so hover transforms/shadows never stick.
    let track_start = motion
        .find("inline void TrackState(")
        .expect("TrackState definition");
    let track_end = motion[track_start..]
        .find("inline std::vector<std::pair<std::wstring, Paint>> ButtonResources(")
        .map(|offset| track_start + offset)
        .expect("end of TrackState");
    let track_fn = &motion[track_start..track_end];
    for expected in [
        "xaml::UIElement::PointerCanceledEvent()",
        "fe.Unloaded([set, mask]",
        "if (mask & (kTrackDisabled | kTrackHover | kTrackPressed))",
        "if (mask & kTrackHover) set(&StyleState::hover, false);",
    ] {
        assert!(
            track_fn.contains(expected),
            "TrackState missing `{expected}`:\n{track_fn}"
        );
    }

    // 2. StyleButton call sites for subtle/frameless Button, ContentButton, and
    // IconButton pass `transparentBase` so SeedTransparentButtonBase runs.
    for expected in [
        "inline void SeedTransparentButtonBase(",
        "bool transparentBase = false",
        "if (transparentBase && !resources.empty()) SeedTransparentButtonBase(resources, prefix);",
        "StyleButton(button, wrapper, props.style, shadow, cast, nullptr, Paint{\"icon.primary\"}, accentStyle, plain);",
        "StyleButton(button, wrapper, props.style, shadow, cast, nullptr, Paint{\"icon.primary\"}, accentStyle, !framed);",
        "StyleButton(button, wrapper, props.style, shadow, cast, selfShadowedIcon, baseFg, accentStyle, !accent && (plain || !drawsSurface));",
    ] {
        assert!(
            widgets.contains(expected),
            "bern_ui_widgets.inl missing `{expected}`"
        );
    }

    // 3. Compile and execute the real brush allocation, transparent-RGB matching,
    // ResourceDictionary ownership isolation, and live SyncRoleBrushes logic.
    let role_start = motion
        .find("struct LiveRoleBrushSlot {")
        .expect("LiveRoleBrushSlot definition");
    let role_end = motion[role_start..]
        .find("/// The color of `paint`")
        .map(|offset| role_start + offset)
        .expect("end of SyncRoleBrushes");
    let role_section = &motion[role_start..role_end];

    let map_start = motion
        .find("struct ThemeBrushPair {")
        .expect("ThemeBrushPair definition");
    let map_end = motion[map_start..]
        .find("/// The pointer and focus state")
        .map(|offset| map_start + offset)
        .expect("end of ApplyThemedPaints");
    let map_section = &motion[map_start..map_end];

    let isolated_start = motion
        .find("inline void ApplyIsolatedThemeBrushes(")
        .expect("ApplyIsolatedThemeBrushes definition");
    let isolated_end = motion[isolated_start..]
        .find("/// A button whose text and icon use the critical color")
        .map(|offset| isolated_start + offset)
        .expect("end of MakeSubtle");
    let isolated_section = &motion[isolated_start..isolated_end];

    let seed_start = widgets
        .find("inline void SeedTransparentButtonBase(")
        .expect("SeedTransparentButtonBase definition");
    let seed_end = widgets[seed_start..]
        .find("/// Show `style!`'s look on a button")
        .map(|offset| seed_start + offset)
        .expect("end of SeedTransparentButtonBase");
    let seed_section = &widgets[seed_start..seed_end];

    let source = format!(
        r#"#include <algorithm>
#include <array>
#include <cassert>
#include <cstdint>
#include <cstdio>
#include <initializer_list>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

namespace winrt {{
namespace Windows::UI {{
struct Color {{ uint8_t A = 0, R = 0, G = 0, B = 0; }};
}}
struct hresult {{ uint32_t value = 0; }};
struct hresult_error {{
    hresult err{{0x80070057u}};
    hresult code() const {{ return err; }}
    std::wstring message() const {{ return L"err"; }}
}};
template <class T> struct weak_ref {{
    std::weak_ptr<typename T::Impl> w;
    T get() const {{ return T::FromShared(w.lock()); }}
}};
template <class T> weak_ref<T> make_weak(T const& v) {{ return {{v.impl}}; }}
}}

struct BoxedValue;
namespace xaml {{ struct ResourceDictionary; }}

namespace media {{
struct SolidColorBrush {{
    struct Impl {{
        winrt::Windows::UI::Color color{{0, 0, 0, 0}};
        double opacity = 1.0;
        void const* dictOwner = nullptr;
    }};
    std::shared_ptr<Impl> impl;
    SolidColorBrush() : impl(std::make_shared<Impl>()) {{}}
    SolidColorBrush(std::nullptr_t) : impl(nullptr) {{}}
    explicit SolidColorBrush(winrt::Windows::UI::Color c) : impl(std::make_shared<Impl>()) {{ impl->color = c; }}
    static SolidColorBrush FromShared(std::shared_ptr<Impl> p) {{ SolidColorBrush b(nullptr); b.impl = std::move(p); return b; }}
    explicit operator bool() const {{ return static_cast<bool>(impl); }}
    winrt::Windows::UI::Color Color() const {{ return impl->color; }}
    void Color(winrt::Windows::UI::Color c) const {{ impl->color = c; }}
    double Opacity() const {{ return impl->opacity; }}
    void Opacity(double o) const {{ impl->opacity = o; }}
    void const* RawId() const {{ return impl.get(); }}
}};
}}

struct BoxedValue {{
    std::wstring text;
    media::SolidColorBrush brush{{nullptr}};
    std::shared_ptr<xaml::ResourceDictionary> dict;
    BoxedValue() = default;
    BoxedValue(std::wstring s) : text(std::move(s)) {{}}
    BoxedValue(wchar_t const* s) : text(s) {{}}
    BoxedValue(media::SolidColorBrush b) : brush(std::move(b)) {{}}
    BoxedValue(xaml::ResourceDictionary d);
    template <class T> T try_as() const;
}};

namespace winrt {{
inline BoxedValue box_value(std::wstring const& s) {{ return BoxedValue(s); }}
inline BoxedValue box_value(wchar_t const* s) {{ return BoxedValue(s); }}
inline BoxedValue box_value(media::SolidColorBrush const& b) {{ return BoxedValue(b); }}
}}

namespace xaml {{
struct ResourceDictionary {{
    struct Impl {{
        std::map<std::wstring, BoxedValue> entries;
        std::map<std::wstring, ResourceDictionary> themes;
        ~Impl() {{
            for (auto& [k, v] : entries) {{
                if (v.brush && v.brush.impl->dictOwner == this) v.brush.impl->dictOwner = nullptr;
            }}
        }}
    }};
    std::shared_ptr<Impl> impl;
    ResourceDictionary() : impl(std::make_shared<Impl>()) {{}}
    ResourceDictionary(std::nullptr_t) : impl(nullptr) {{}}
    explicit operator bool() const {{ return static_cast<bool>(impl); }}
    struct ThemeMap {{
        std::shared_ptr<Impl> impl;
        bool HasKey(BoxedValue const& k) const {{ return impl->themes.count(k.text) != 0; }}
        BoxedValue Lookup(BoxedValue const& k) const {{ return BoxedValue(impl->themes.at(k.text)); }}
        void Insert(BoxedValue const& k, ResourceDictionary const& d) const {{ impl->themes[k.text] = d; }}
    }};
    ThemeMap ThemeDictionaries() const {{ return {{impl}}; }}
    bool HasKey(BoxedValue const& k) const {{ return impl->entries.count(k.text) != 0; }}
    BoxedValue Lookup(BoxedValue const& k) const {{ return impl->entries.at(k.text); }}
    void Remove(BoxedValue const& k) const {{
        auto it = impl->entries.find(k.text);
        if (it != impl->entries.end()) {{
            if (it->second.brush && it->second.brush.impl->dictOwner == impl.get()) {{
                it->second.brush.impl->dictOwner = nullptr;
            }}
            impl->entries.erase(it);
        }}
    }}
    void Insert(BoxedValue const& k, media::SolidColorBrush const& b) const {{
        // Enforce WinUI 3's single ResourceDictionary owner rule per SolidColorBrush.
        if (b && b.impl->dictOwner && b.impl->dictOwner != impl.get()) {{
            throw winrt::hresult_error{{}};
        }}
        Remove(k);
        if (b) b.impl->dictOwner = impl.get();
        impl->entries[k.text] = BoxedValue(b);
    }}
}};
struct FrameworkElement {{
    xaml::ResourceDictionary resources;
    explicit operator bool() const {{ return true; }}
    xaml::ResourceDictionary Resources() const {{ return resources; }}
}};
}}

inline BoxedValue::BoxedValue(xaml::ResourceDictionary d)
    : dict(std::make_shared<xaml::ResourceDictionary>(std::move(d))) {{}}
template <> inline media::SolidColorBrush BoxedValue::try_as<media::SolidColorBrush>() const {{ return brush; }}
template <> inline xaml::ResourceDictionary BoxedValue::try_as<xaml::ResourceDictionary>() const {{
    return dict ? *dict : xaml::ResourceDictionary(nullptr);
}}

constexpr bool kWinUI = true;
inline int reportCount = 0;
inline void Report(std::string const&) {{ ++reportCount; }}
inline std::string Utf8(std::wstring const&) {{ return "err"; }}

struct Paint {{
    char const* role = nullptr;
    uint32_t light = 0, dark = 0;
    bool fixed = false;
}};

struct ThemedBrushSpec {{
    wchar_t const* key;
    char const* role;
    wchar_t const* systemKey;
    winrt::Windows::UI::Color darkFallback;
    winrt::Windows::UI::Color lightFallback;
}};

namespace Styles {{
inline void Restyle(xaml::FrameworkElement const&, std::wstring const&) {{}}
}}

namespace B {{
inline bool hasRuntimePalette = false;
inline std::map<std::string, std::pair<uint32_t, uint32_t>> customPalette;
inline std::map<std::pair<std::string, int>, media::SolidColorBrush> roleBrushes;
inline winrt::Windows::UI::Color Rgb(uint32_t rgb, uint8_t alpha = 255) {{
    return winrt::Windows::UI::Color{{alpha, static_cast<uint8_t>(rgb >> 16), static_cast<uint8_t>(rgb >> 8), static_cast<uint8_t>(rgb)}};
}}
inline wchar_t const* RoleKey(std::string_view role) {{
    if (role == "surface.raised") return L"SolidBackgroundFillColorTertiaryBrush";
    if (role == "fill.subtle") return L"SubtleFillColorSecondaryBrush";
    if (role == "fill.strong") return L"ControlAltFillColorQuarternaryBrush";
    return nullptr;
}}
inline std::optional<std::pair<uint32_t, uint32_t>> RoleFallback(std::string_view) {{ return std::nullopt; }}
inline std::optional<winrt::Windows::UI::Color> SystemRoleColor(std::string_view role, bool dark) {{
    if (role == "surface.raised") return dark ? Rgb(0x2B2B2B) : Rgb(0xF2F2F2);
    return std::nullopt;
}}
inline winrt::Windows::UI::Color CachedSystemBrushColor(wchar_t const*, bool, winrt::Windows::UI::Color fallback) {{ return fallback; }}
inline std::wstring ThemedXaml(std::vector<std::pair<std::wstring, Paint>> const&) {{ return L""; }}
inline winrt::Windows::UI::Color ResolvedRoleColor(std::string const& role, bool dark) {{
    if (auto it = customPalette.find(role); it != customPalette.end()) return Rgb(dark ? it->second.second : it->second.first);
    if (auto color = SystemRoleColor(role, dark)) return *color;
    return Rgb(dark ? 0xFFFFFF : 0x000000);
}}

{role_section}

{map_section}

{seed_section}
}}

namespace Styles {{
{isolated_section}
}}

static media::SolidColorBrush Lookup(xaml::FrameworkElement const& el, wchar_t const* theme, wchar_t const* key) {{
    auto themes = el.Resources().ThemeDictionaries();
    auto dict = themes.Lookup(winrt::box_value(theme)).try_as<xaml::ResourceDictionary>();
    assert(dict && dict.HasKey(winrt::box_value(key)));
    return dict.Lookup(winrt::box_value(key)).try_as<media::SolidColorBrush>();
}}

int main() {{
    // 1. Runtime palette: two adjacent subtle buttons with hover override.
    B::hasRuntimePalette = true;
    B::customPalette["surface.raised"] = {{0xF4F4F6, 0x3A3A3A}};
    B::customPalette["fill.subtle"] = {{0xE0E0E6, 0x464646}};
    B::customPalette["fill.strong"] = {{0xD4D4DC, 0x4E4E4E}};

    xaml::FrameworkElement btnA;
    {{
        xaml::FrameworkElement btnB;
        auto styleBtn = [](xaml::FrameworkElement& btn) {{
            Styles::MakeSubtle(btn);
            std::vector<std::pair<std::wstring, Paint>> res = {{
                {{L"ButtonBackgroundPointerOver", Paint{{"surface.raised"}}}},
                {{L"ButtonBackgroundPressed", Paint{{"fill.strong"}}}},
            }};
            B::SeedTransparentButtonBase(res, L"Button");
            B::ApplyThemedPaints(btn, res);
        }};
        styleBtn(btnA);
        styleBtn(btnB);
        assert(reportCount == 0);

        // Every ResourceDictionary slot (Default/Dark/Light across both buttons)
        // must own a distinct SolidColorBrush instance.
        std::set<void const*> ids;
        for (auto const* btn : {{&btnA, &btnB}}) {{
            for (auto const* theme : {{L"Default", L"Dark", L"Light"}}) {{
                for (auto const* key : {{L"ButtonBackground", L"ButtonBackgroundPointerOver", L"ButtonBackgroundDisabled"}}) {{
                    auto b = Lookup(*btn, theme, key);
                    assert(b);
                    assert(ids.insert(b.RawId()).second);
                }}
            }}
        }}

        // Resting & disabled transparent brushes must match hover RGB with A=0.
        auto restLightA = Lookup(btnA, L"Light", L"ButtonBackground").Color();
        auto overLightA = Lookup(btnA, L"Light", L"ButtonBackgroundPointerOver").Color();
        assert(restLightA.A == 0 && restLightA.R == 0xF4 && restLightA.G == 0xF4 && restLightA.B == 0xF6);
        assert(overLightA.A == 0xFF && overLightA.R == 0xF4 && overLightA.G == 0xF4 && overLightA.B == 0xF6);

        auto restDarkA = Lookup(btnA, L"Dark", L"ButtonBackground").Color();
        assert(restDarkA.A == 0 && restDarkA.R == 0x3A && restDarkA.G == 0x3A && restDarkA.B == 0x3A);

        // Live palette update repaints both hover (A=255) and transparent base (A=0).
        B::customPalette["surface.raised"] = {{0xFAFAFC, 0x505050}};
        B::SyncRoleBrushes();
        auto restLightA2 = Lookup(btnA, L"Light", L"ButtonBackground").Color();
        auto overLightA2 = Lookup(btnA, L"Light", L"ButtonBackgroundPointerOver").Color();
        assert(restLightA2.A == 0 && restLightA2.R == 0xFA && restLightA2.G == 0xFA && restLightA2.B == 0xFC);
        assert(overLightA2.A == 0xFF && overLightA2.R == 0xFA && overLightA2.G == 0xFA && overLightA2.B == 0xFC);
        auto restDarkB2 = Lookup(btnB, L"Dark", L"ButtonBackground").Color();
        assert(restDarkB2.A == 0 && restDarkB2.R == 0x50 && restDarkB2.G == 0x50 && restDarkB2.B == 0x50);
    }}

    // After btnB unmounts, SyncRoleBrushes prunes dead weak_refs cleanly.
    size_t beforePrune = B::liveRoleBrushSlots.size();
    B::customPalette["surface.raised"] = {{0xEEEEEE, 0x222222}};
    B::SyncRoleBrushes();
    assert(B::liveRoleBrushSlots.size() < beforePrune);
    auto restLightA3 = Lookup(btnA, L"Light", L"ButtonBackground").Color();
    assert(restLightA3.A == 0 && restLightA3.R == 0xEE && restLightA3.G == 0xEE && restLightA3.B == 0xEE);

    // 2. Non-runtime-palette MakeSubtle: dark transparent rest carries white RGB
    // (#00FFFFFF) matching subtle dark hover (#0FFFFFFF).
    B::hasRuntimePalette = false;
    xaml::FrameworkElement sysBtn;
    Styles::MakeSubtle(sysBtn);
    assert(reportCount == 0);
    auto sysDarkRest = Lookup(sysBtn, L"Dark", L"ButtonBackground").Color();
    auto sysLightRest = Lookup(sysBtn, L"Light", L"ButtonBackground").Color();
    assert(sysDarkRest.A == 0 && sysDarkRest.R == 0xFF && sysDarkRest.G == 0xFF && sysDarkRest.B == 0xFF);
    assert(sysLightRest.A == 0 && sysLightRest.R == 0x00 && sysLightRest.G == 0x00 && sysLightRest.B == 0x00);
    return 0;
}}
"#
    );

    let dir = std::env::temp_dir().join(format!("bern-hover-brush-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let cpp = dir.join("hover_brush.cpp");
    let binary = dir.join("hover_brush");
    std::fs::write(&cpp, source).unwrap();
    let compiled = std::process::Command::new("c++")
        .arg("-std=c++20")
        .arg(&cpp)
        .arg("-o")
        .arg(&binary)
        .output()
        .unwrap();
    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
    let result = std::process::Command::new(binary).output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn set_tooltip_is_defined_before_all_call_sites_in_pch_include_order() {
    let pch = include_str!("../templates/cpp/bern_pch.h");
    let ordered_files: [(&str, &str); 9] = [
        (
            "bern_ui_core.inl",
            include_str!("../templates/cpp/bern_ui_core.inl"),
        ),
        (
            "bern_ui_motion.inl",
            include_str!("../templates/cpp/bern_ui_motion.inl"),
        ),
        (
            "bern_ui_drawing.inl",
            include_str!("../templates/cpp/bern_ui_drawing.inl"),
        ),
        (
            "bern_ui_widgets.inl",
            include_str!("../templates/cpp/bern_ui_widgets.inl"),
        ),
        (
            "bern_ui_svg.inl",
            include_str!("../templates/cpp/bern_ui_svg.inl"),
        ),
        (
            "bern_ui_structure.inl",
            include_str!("../templates/cpp/bern_ui_structure.inl"),
        ),
        (
            "bern_ui_features.inl",
            include_str!("../templates/cpp/bern_ui_features.inl"),
        ),
        (
            "bern_ui_scene.inl",
            include_str!("../templates/cpp/bern_ui_scene.inl"),
        ),
        (
            "bern_ui_windows.inl",
            include_str!("../templates/cpp/bern_ui_windows.inl"),
        ),
    ];

    // Confirm bern_pch.h includes the `.inl` units in this exact order.
    let mut last_include = 0usize;
    for (name, _) in ordered_files {
        let needle = format!("#include \"{name}\"");
        let pos = pch[last_include..]
            .find(&needle)
            .unwrap_or_else(|| panic!("bern_pch.h missing `{needle}` after byte {last_include}"));
        last_include += pos + needle.len();
    }

    let mut combined = String::new();
    for (name, contents) in ordered_files {
        assert!(
            !contents.contains("winrt::IInspectable"),
            "{name} must use `IInspectable` instead of invalid `winrt::IInspectable`"
        );
        combined.push_str("\n// --- ");
        combined.push_str(name);
        combined.push_str(" ---\n");
        combined.push_str(contents);
    }

    // `bern_ui_windows.inl` is outside `namespace B`, so every call must be `B::SetToolTip(`.
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");
    let mut win_cursor = 0usize;
    let mut qualified_windows_calls = 0usize;
    while let Some(rel) = windows[win_cursor..].find("SetToolTip(") {
        let pos = win_cursor + rel;
        win_cursor = pos + "SetToolTip(".len();
        if pos >= "ToolTipService::".len()
            && &windows[pos - "ToolTipService::".len()..pos] == "ToolTipService::"
        {
            continue;
        }
        assert!(
            pos >= 3 && &windows[pos - 3..pos] == "B::",
            "unqualified SetToolTip( in bern_ui_windows.inl at byte {pos}; must use B::SetToolTip("
        );
        qualified_windows_calls += 1;
    }
    assert!(
        qualified_windows_calls >= 2,
        "expected B::SetToolTip calls in bern_ui_windows.inl"
    );

    for (symbol, def_needle, call_needle) in [
        ("SetToolTip", "inline void SetToolTip(", "SetToolTip("),
        (
            "UnregisterToolTip",
            "inline void UnregisterToolTip(",
            "UnregisterToolTip(",
        ),
        (
            "TooltipsEnabled",
            "inline bool TooltipsEnabled()",
            "TooltipsEnabled(",
        ),
        (
            "SetTooltipsEnabled",
            "inline void SetTooltipsEnabled(",
            "SetTooltipsEnabled(",
        ),
    ] {
        let def_pos = combined
            .find(def_needle)
            .unwrap_or_else(|| panic!("missing definition `{def_needle}` in WinUI 3 runtime"));
        let mut cursor = 0usize;
        let mut call_count = 0usize;
        while let Some(rel) = combined[cursor..].find(call_needle) {
            let pos = cursor + rel;
            cursor = pos + call_needle.len();
            // Skip identifier suffixes such as `SetTooltipsEnabled(` when checking `TooltipsEnabled(`.
            if pos > 0 {
                let prev = combined.as_bytes()[pos - 1];
                if prev.is_ascii_alphanumeric() || prev == b'_' {
                    continue;
                }
            }
            // Skip `ToolTipService::SetToolTip(` WinRT API calls and the definition itself.
            if pos >= "ToolTipService::".len()
                && &combined[pos - "ToolTipService::".len()..pos] == "ToolTipService::"
            {
                continue;
            }
            if pos >= def_pos && pos < def_pos + def_needle.len() {
                continue;
            }
            call_count += 1;
            assert!(
                pos > def_pos,
                "{symbol} used at byte {pos} before its definition at byte {def_pos}"
            );
        }
        if symbol != "SetTooltipsEnabled" {
            assert!(
                call_count > 0,
                "expected at least one call site for {symbol}"
            );
        }
    }
}

#[test]
fn dynamic_menu_items_generate_for_winui3() {
    let protocol = r#"
#[bern::protocol(namespace = "dynmenu", version = 1)]
pub mod dynmenu {
    use bern::prelude::*;

    #[value]
    pub struct Entry {
        pub id: i64,
        #[content]
        pub name: String,
        pub active: bool,
    }

    #[value]
    pub enum Mode {
        #[label(tr! { "en" => "Basic" })]
        Basic,
        #[label(tr! { "en" => "Tagged {tag}" })]
        Tagged {
            #[content]
            tag: String,
        },
    }

    #[state]
    pub struct State {
        pub show_extra: bool,
        pub entries: Vec<Entry>,
        pub current: Option<Entry>,
        pub mode: Mode,
    }

    #[commands]
    pub trait Commands {
        fn ping(&mut self) -> Result<(), CommandError>;
        fn select(&mut self, id: i64) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;

#[component]
pub fn app(app: dynmenu::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Dynamic Menu" }, initial: open) {
                Row {
                    Menu(id: static_menu, label: tr! { "en" => "Static" }) {
                        MenuItem(id: static_ping, label: tr! { "en" => "Ping" }) => app.ping()
                    }
                    Menu(id: dynamic_menu, label: tr! { "en" => "Actions" }, hide_disabled: true) {
                        MenuItem(id: always_ping, label: tr! { "en" => "Ping" }, shortcut: "cmd+r") => app.ping()
                        if app.show_extra {
                            Divider
                            MenuItem(id: extra_ping, label: tr! { "en" => "Extra" }) => app.ping()
                        } else {
                            MenuItem(id: fallback_ping, label: tr! { "en" => "Fallback" }, enabled: false) => app.ping()
                        }
                        ForEach(items: app.entries, key: id) |entry| {
                            MenuItem(id: pick_entry, label: entry.name, checked: entry.active) => app.select(entry.id)
                        }
                        if let Some(cur) = app.current {
                            MenuItem(id: current_entry, label: cur.name) => app.select(cur.id)
                        }
                        match app.mode {
                            Mode::Tagged { tag } => {
                                MenuItem(id: tagged_mode, label: tag) => app.ping()
                            }
                            _ => {
                                Divider
                            }
                        }
                    }
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-dynamic-menu-src");
    let out_dir = root.join("target/bern-test/winui3-dynamic-menu");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out_dir);
    for (package, source) in [
        ("dynmenu-protocol", protocol),
        ("dynmenu-ui", ui),
        ("dynmenu-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"dynmenu\"\nbundle_id = \"dev.bern.dynmenu\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Dynamic Menu\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"dynmenu-protocol\"\nsource = \"dynmenu-protocol/src/lib.rs\"\n[engine]\npackage = \"dynmenu-core\"\ntype = \"dynmenu_core::Engine\"\n[ui]\npackage = \"dynmenu-ui\"\nsources = [\"dynmenu-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap_or_else(|errors| {
        panic!(
            "{}",
            errors
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        )
    });
    let target = windows_target(&config);
    let problems = WinUi3Windows.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: out_dir.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    let app_ui = files
        .iter()
        .find(|f| f.path == Path::new("app/app_ui.inl"))
        .map(|f| std::str::from_utf8(&f.contents).unwrap())
        .unwrap();
    // Static menus keep the vector overload unchanged.
    assert!(
        app_ui.contains("\"static_menu\",")
            && app_ui.contains("std::vector<std::optional<B::MenuItemDef>>{"),
        "{app_ui}"
    );
    // Dynamic menus emit an on-demand builder callback with control flow and per-item context.
    for expected in [
        "\"dynamic_menu\",",
        "B::MenuLook{.hideDisabled = true}, [](Ctx const& c) {",
        "std::vector<std::optional<B::MenuItemDef>> items;",
        ".shortcut = \"cmd+r\"",
        "items.emplace_back(std::nullopt);",
        "items.back()->ctx = c;",
        "for (auto const& row : R::AsList(",
        "c.WithLocal(\"entry\", [row] { return row; }).WithKey([k = R::KeyText(R::At(row, {0}))] { return k; })",
        "value.IsSome()",
        "c.WithLocal(\"cur\", [value] { return R::Some(value).value_or(Value::Unit()); })",
        "auto tag = R::Tag(value);",
        "R::Payload(value, 0)",
        "return items;",
    ] {
        assert!(app_ui.contains(expected), "missing `{expected}`:\n{app_ui}");
    }
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    assert!(
        widgets.contains("std::optional<Ctx> ctx;"),
        "bern_ui_widgets.inl missing `std::optional<Ctx> ctx;`"
    );
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    for expected in [
        "inline void Menu(Parent const& p, Ctx const& ctx, char const* id, Str const& label, char const* icon, MenuLook look,",
        "std::function<std::vector<std::optional<MenuItemDef>>(Ctx const&)> buildItems)",
        "state->plan = MenuPlan(ctx, items);",
        "Shortcut(itemCtx, item->boundShortcut, item->id, \"activate\");",
        "Shortcut(itemCtx, item->shortcut, item->id, \"activate\");",
    ] {
        assert!(
            features.contains(expected),
            "bern_ui_features.inl missing `{expected}`"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn text_input_and_search_auto_focus_generate_isolated_calls_for_winui3() {
    let protocol = r#"
#[bern::protocol(namespace = "autofocus", version = 1)]
pub mod autofocus {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub title: String,
    }

    #[commands]
    pub trait Commands {
        fn rename(&mut self, title: String) -> Result<(), CommandError>;
        fn submit(&mut self) -> Result<(), CommandError>;
    }
}
"#;
    let ui = r#"
use bern::prelude::*;

#[bern::session]
pub struct Draft {
    pub query: String,
    pub note: String,
}

#[component]
pub fn app(app: autofocus::Client, windows: AppWindows, #[session] draft: Draft) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Auto Focus" }, initial: open) {
                Column {
                    Button(id: go, label: tr! { "en" => "Go" }, default_focus: true) => app.submit()
                    TextInput(id: focused_note, label: tr! { "en" => "Note" }, value: draft.note, auto_focus: true) => app.submit()
                    TextInput(id: plain_note, label: tr! { "en" => "Plain" }, value: draft.note)
                    TextInput(id: focused_title, label: tr! { "en" => "Title" }, current: app.title, auto_focus: true) => app.rename(app.title)
                    Search(id: focused_search, value: draft.query, prompt: tr! { "en" => "Find" }, auto_focus: true)
                    Search(id: plain_search, value: draft.query, prompt: tr! { "en" => "Other" })
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-auto-focus-src");
    let out_dir = root.join("target/bern-test/winui3-auto-focus");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out_dir);
    for (package, source) in [
        ("autofocus-protocol", protocol),
        ("autofocus-ui", ui),
        ("autofocus-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"autofocus\"\nbundle_id = \"dev.bern.autofocus\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Auto Focus\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"autofocus-protocol\"\nsource = \"autofocus-protocol/src/lib.rs\"\n[engine]\npackage = \"autofocus-core\"\ntype = \"autofocus_core::Engine\"\n[ui]\npackage = \"autofocus-ui\"\nsources = [\"autofocus-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = windows_target(&config);
    assert!(WinUi3Windows.check(&compiled.app, &target).is_empty());
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: out_dir.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    let app_ui = files
        .iter()
        .find(|f| f.path == Path::new("app/app_ui.inl"))
        .map(|f| std::str::from_utf8(&f.contents).unwrap())
        .unwrap();
    assert!(app_ui.contains("B::DefaultFocus(c, \"go\");"), "{app_ui}");
    assert!(
        app_ui.contains("B::AutoFocus(c, \"focused_note\");"),
        "{app_ui}"
    );
    assert!(
        app_ui.contains("B::AutoFocus(c, \"focused_title\");"),
        "{app_ui}"
    );
    assert!(
        app_ui.contains("B::AutoFocus(c, \"focused_search\");"),
        "{app_ui}"
    );
    assert!(
        !app_ui.contains("B::AutoFocus(c, \"plain_note\");"),
        "{app_ui}"
    );
    assert!(
        !app_ui.contains("B::AutoFocus(c, \"plain_search\");"),
        "{app_ui}"
    );
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    assert!(widgets.contains("inline void AutoFocus("));
    assert!(widgets.contains("focus = FocusOf(box);"));
    assert!(widgets.contains(".focus = std::move(focus)"));
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn escape_shortcut_fires_in_text_input_while_yielding_to_popups_and_palettes() {
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let scene = include_str!("../templates/cpp/bern_ui_scene.inl");

    assert!(
        features.contains("inline bool FocusedEditorHasOpenPopup(")
            && features.contains("suggest.IsSuggestionListOpen()")
            && features.contains("combo.IsDropDownOpen()")
            && features.contains("current.try_as<controls::ComboBoxItem>()")
            && features.contains("child.try_as<controls::FlyoutPresenter>()"),
        "WinUI 3 must detect open AutoSuggestBox, ComboBox, ComboBoxItem, and FlyoutPresenter popups"
    );
    assert!(
        features.contains("if (fromPopover && targetKey == VirtualKey::Escape) return false;"),
        "popover Escape dismissal guard must remain intact"
    );
    assert!(
        features.contains(
            "bool plainEscape = held == VirtualKeyModifiers::None && targetKey == VirtualKey::Escape;"
        ) && features.contains(
            "if (plainEscape && (win->openSearchPalettes > 0 || FocusedEditorHasOpenPopup(scopeRoot))) return false;"
        ) && features.contains(
            "if ((plain || standardTextEdit) && !plainEscape && TextControlFocused(scopeRoot)) return false;"
        ),
        "DispatchWindowShortcut must exempt pure Escape from TextControlFocused while yielding to open popups and SearchPalette"
    );
    assert!(
        core.contains("int openSearchPalettes = 0;")
            && scene.contains(
                "host.Children().Append(layer);\n        if (!open->counted) {\n            open->counted = true;\n            ++win->openSearchPalettes;\n        }"
            )
            && scene.contains("releaseCount();\n        if (!open->layer || open->closing) return;")
            && scene.contains("--win->openSearchPalettes;")
            && scene.contains("Reactive::OnImmediateCleanup([close] { (*close)(); });"),
        "SearchPalette must maintain win->openSearchPalettes after mounting layer and always release it on close/cleanup"
    );
}

#[test]
fn stack_hover_scale_and_shadow_generate_and_drive_motion_for_winui3() {
    let protocol = r#"
#[bern::protocol(namespace = "hoverstack", version = 1)]
pub mod hoverstack {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub active: bool,
    }

    #[commands]
    pub trait Commands {}
}
"#;
    let ui = r#"
use bern::prelude::*;
use hoverstack_protocol::hoverstack;

style! {
    Stack.poster {
        corner: 10,
        hover: scale(1.03, snappy) + shadow(16, y: 6, opacity: 0.3),
        settle: snappy,
    }
    Stack.card {
        background: surface.panel,
        corner: 12,
        shadow: shadow(4, y: 1, opacity: 0.12),
        hover: background(fill.subtle) + scale(1.02, snappy) + shadow(18, y: 6, opacity: 0.28),
        settle: snappy,
    }
    Stack.bare_hover {
        hover: shadow(12, y: 4, opacity: 0.35),
    }
}

#[component]
pub fn app(app: hoverstack::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Hover Stack" }, initial: open) {
                Column(gap: 12) {
                    Stack(variant: poster, enabled: app.active) {
                        Text(content: tr! { "en" => "Poster" })
                    }
                    Stack(variant: card) {
                        Text(content: tr! { "en" => "Card" })
                    }
                    Stack(variant: bare_hover) {
                        Text(content: tr! { "en" => "Bare" })
                    }
                }
            }
        }
    }
}
"#;
    let root = workspace();
    let dir = root.join("target/bern-test/winui3-stack-hover-scale-shadow-src");
    let out_dir = root.join("target/bern-test/winui3-stack-hover-scale-shadow");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out_dir);
    for (package, source) in [
        ("hoverstack-protocol", protocol),
        ("hoverstack-ui", ui),
        ("hoverstack-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(package).join("src")).unwrap();
        std::fs::write(
            dir.join(package).join("Cargo.toml"),
            format!("[package]\nname = \"{package}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(package).join("src/lib.rs"), source).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"hoverstack\"\nbundle_id = \"dev.bern.hoverstack\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Hover Stack\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"hoverstack-protocol\"\nsource = \"hoverstack-protocol/src/lib.rs\"\n[engine]\npackage = \"hoverstack-core\"\ntype = \"hoverstack_core::Engine\"\n[ui]\npackage = \"hoverstack-ui\"\nsources = [\"hoverstack-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = windows_target(&config);
    let problems = WinUi3Windows.check(&compiled.app, &target);
    assert!(problems.is_empty(), "{problems:?}");
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: out_dir.clone(),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&compiled.app, &context).unwrap();
    let combined: String = files
        .iter()
        .filter(|f| f.path.starts_with("app/"))
        .filter_map(|f| std::str::from_utf8(&f.contents).ok())
        .collect();
    for expected in [
        "s.hover->scaleX = 1.03;",
        "s.hover->scaleY = 1.03;",
        "s.hover->motion = &M_snappy;",
        "s.hover->shadow = std::array<double, 3>{16.0, 6.0, 0.3};",
        "s.settle = &M_snappy;",
        "s.hover->scaleX = 1.02;",
        "s.hover->shadow = std::array<double, 3>{18.0, 6.0, 0.28};",
        "s.hover->shadow = std::array<double, 3>{12.0, 4.0, 0.35};",
    ] {
        assert!(
            combined.contains(expected),
            "WinUI 3 generated output lacks `{expected}`:\n{combined}"
        );
    }
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let start = widgets
        .find("bool const needsWrapper = hasTransform || outerShadow;")
        .expect("Layers wrapper condition");
    let end = widgets[start..]
        .find("Place(p, placed);")
        .map(|offset| start + offset)
        .expect("Layers placement");
    let block = &widgets[start..end];
    for expected in [
        "auto wrapper = Wrap(holder);",
        "wrapper.Children().InsertAt(0, shadowImage->host);",
        "wrapper.Children().InsertAt(0, outerCast->host);",
        "MoveTo(moving, *style, effective);",
        "LayerTo(shown, \"state\", 0, 0, 1, 1, targetOpacity, &fade);",
        "TrackState(layers, hoverState, syncHover, kTrackHover);",
        "holder.IsEnabledChanged(",
    ] {
        assert!(
            block.contains(expected),
            "WinUI 3 Layers hover motion/shadow block lacks `{expected}`:\n{block}"
        );
    }
    let drawing = include_str!("../templates/cpp/bern_ui_drawing.inl");
    let shadow_start = drawing
        .find("struct ShadowImage {")
        .expect("ShadowImage struct");
    let shadow_end = drawing[shadow_start..]
        .find("struct ShadowedIconState")
        .map(|offset| shadow_start + offset)
        .expect("ShadowImage end");
    let shadow_block = &drawing[shadow_start..shadow_end];
    for expected in [
        "controls::Canvas host;",
        "host.Children().Append(image);",
        "image.Margin(xaml::Thickness{0, 0, 0, 0});",
        "image.Width(totalWidth);",
        "image.Height(totalHeight);",
        "controls::Canvas::SetLeft(image, -pad);",
        "controls::Canvas::SetTop(image, -pad);",
    ] {
        assert!(
            shadow_block.contains(expected),
            "WinUI 3 ShadowImage lacks logical sizing / Canvas isolation `{expected}`:\n{shadow_block}"
        );
    }
    assert!(
        widgets.contains("wrapper.Children().InsertAt(0, shadow->host);")
            && !widgets.contains("wrapper.Children().InsertAt(0, shadow->image);")
            && !widgets.contains("wrapper.Children().InsertAt(0, shadowImage->image);"),
        "WinUI 3 widgets must host ShadowImage via its zero-measure Canvas rather than inserting shadow image directly into wrapper Grid"
    );
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&out_dir);
}

#[test]
fn winui3_win10_attached_windows_pointer_drag_and_popover_theme_regressions() {
    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let features = include_str!("../templates/cpp/bern_ui_features.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");

    // 1. No static global WinRT maps or dead ApplyRoundedRegion helper remain;
    // attached window state lives directly on `Win` and is released before
    // DesktopWindowXamlSource::Close / DestroyWindow.
    for forbidden in [
        "AttachedBackdropBorderMap",
        "AttachedAnimOffsetMap",
        "AttachedPlacementMap",
        "ApplyRoundedRegion",
    ] {
        assert!(
            !windows.contains(forbidden),
            "bern_ui_windows.inl must not contain `{forbidden}`"
        );
    }
    for expected in [
        "struct AttachedPlacementCache {",
        "AttachedPlacementCache attachedPlacement;",
        "controls::Border attachedBackdrop{nullptr};",
        "double attachedAnimOffsetDip = 0.0;",
        "inline bool IsPointerDragStillPressed(xaml::Input::PointerRoutedEventArgs const& args);",
        "inline void RepositionAttached(Win& host, bool forceZOrder = false);",
    ] {
        assert!(
            core.contains(expected),
            "bern_ui_core.inl missing `{expected}`"
        );
    }

    let close_start = windows
        .find("inline void CloseAttachedWindows(Win& host) {")
        .expect("CloseAttachedWindows definition");
    let close_end = windows[close_start..]
        .find("inline void OpenAttachedWindows(")
        .map(|o| close_start + o)
        .expect("end of CloseAttachedWindows");
    let close_fn = &windows[close_start..close_end];
    let clear_backdrop_pos = close_fn
        .find("child->attachedBackdrop = nullptr;")
        .expect("attachedBackdrop reset in CloseAttachedWindows");
    let close_source_pos = close_fn
        .find("child->source.Close();")
        .expect("source.Close in CloseAttachedWindows");
    assert!(
        clear_backdrop_pos < close_source_pos,
        "attachedBackdrop must be cleared before source.Close() in CloseAttachedWindows"
    );

    // 2. RepositionAttached supports forceZOrder for Z-order/visibility paths
    // and Win10 attached solid backdrop uses `surface.panel` matching Win11.
    let repos_start = windows
        .find("inline void RepositionAttached(Win& host, bool forceZOrder) {")
        .expect("RepositionAttached definition");
    let repos_end = windows[repos_start..]
        .find("inline void CloseAttachedWindows(")
        .map(|o| repos_start + o)
        .expect("end of RepositionAttached");
    let repos = &windows[repos_start..repos_end];
    assert!(
        repos.contains(
            "bool zChanged = forceZOrder || !cached.valid || cached.insertAfter != insertAfter;"
        ),
        "RepositionAttached must honor forceZOrder:\n{repos}"
    );
    assert!(
        windows.contains("RepositionAttached(win, true);"),
        "ApplyAlwaysOnTop / Show must force Z-order refresh in RepositionAttached"
    );
    let backdrop_start = windows
        .find("inline void ApplyBackdrop(Win& win) {")
        .expect("ApplyBackdrop definition");
    let backdrop_end = windows[backdrop_start..]
        .find("inline void ApplyAlwaysOnTop(")
        .map(|o| backdrop_start + o)
        .expect("end of ApplyBackdrop");
    let backdrop = &windows[backdrop_start..backdrop_end];
    let win10_attached_start = backdrop
        .find("if (win.attachedHost) {")
        .expect("Win10 attachedHost branch in ApplyBackdrop");
    let win10_attached = &backdrop[win10_attached_start..];
    assert!(
        win10_attached.contains(r#"B::Paint("surface.panel")"#),
        "Win10 attached solid backdrop must use surface.panel matching Win11"
    );

    // 3. Attached window slide animation keeps GPU TranslateTransform on Win11
    // (`#if BERN_WINUI`) and isolates HWND Y-offset stepping to `#else`.
    let anim_start = windows
        .find("auto animateShown = [weakChild](bool show) {")
        .expect("animateShown definition");
    let anim_end = windows[anim_start..]
        .find("if (cdef.shown) {")
        .map(|o| anim_start + o)
        .expect("end of animateShown");
    let anim = &windows[anim_start..anim_end];
    let winui_branch = anim
        .find("#if BERN_WINUI")
        .expect("#if BERN_WINUI in animateShown");
    let islands_branch = anim.find("#else").expect("#else in animateShown");
    assert!(
        anim[winui_branch..islands_branch].contains("media::TranslateTransform tr;"),
        "Win11 animateShown must keep TranslateTransform animation"
    );
    assert!(
        !anim[winui_branch..islands_branch].contains("attachedAnimOffsetDip"),
        "Win11 animateShown must not use HWND attachedAnimOffsetDip"
    );
    assert!(
        anim[islands_branch..].contains("c->attachedAnimOffsetDip"),
        "Win10 animateShown must step attachedAnimOffsetDip"
    );

    // 4. ButtonWindowDragState::Move shares WindowManager::IsPointerDragStillPressed
    // and omits redundant RepositionAttached.
    let btn_drag_start = widgets
        .find("struct ButtonWindowDragState {")
        .expect("ButtonWindowDragState definition");
    let btn_drag_end = widgets[btn_drag_start..]
        .find("inline bool IsPrimaryPointerPress(")
        .map(|o| btn_drag_start + o)
        .expect("end of ButtonWindowDragState");
    let btn_drag = &widgets[btn_drag_start..btn_drag_end];
    assert!(
        btn_drag.contains("WindowManager::IsPointerDragStillPressed(args)"),
        "ButtonWindowDragState::Move must reuse WindowManager::IsPointerDragStillPressed"
    );
    assert!(
        !btn_drag.contains("RepositionAttached"),
        "ButtonWindowDragState::Move must not call redundant RepositionAttached"
    );
    assert!(
        windows.contains("GetSystemMetrics(SM_SWAPBUTTON) ? VK_RBUTTON : VK_LBUTTON"),
        "IsPointerDragStillPressed must respect SM_SWAPBUTTON"
    );

    // 5. Win10 InAppAcrylic, MakePopover LivePresenterState brush reuse,
    // and ThemeMenu window appearanceMode fallback keep Win11 defaults untouched.
    let acrylic_start = features
        .find("inline media::Brush InAppAcrylic(bool dark) {")
        .expect("InAppAcrylic definition");
    let acrylic_end = features[acrylic_start..]
        .find("inline double PopoverMaxWidth(")
        .map(|o| acrylic_start + o)
        .expect("end of InAppAcrylic");
    let acrylic = &features[acrylic_start..acrylic_end];
    for expected in [
        "#if !BERN_WINUI",
        "media::AcrylicBrush brush;",
        "brush.FallbackColor(color);",
        r#"RoleBrush("surface.raised", dark)"#,
        "L\"AcrylicInAppFillColorDefaultBrush\"",
    ] {
        assert!(
            acrylic.contains(expected),
            "InAppAcrylic missing `{expected}`:\n{acrylic}"
        );
    }

    let popover_start = features
        .find("inline std::shared_ptr<Popover> MakePopover(")
        .expect("MakePopover definition");
    let popover_end = features[popover_start..]
        .find("struct PopoverButtonProps")
        .map(|o| popover_start + o)
        .expect("end of MakePopover");
    let popover = &features[popover_start..popover_end];
    for expected in [
        "struct LivePresenterState {",
        "bool brushesValid = false;",
        "liveState->brushesValid = true;",
        "liveState->bg = nullptr;",
    ] {
        assert!(
            popover.contains(expected),
            "MakePopover missing LivePresenterState brush caching `{expected}`"
        );
    }

    let menu_start = widgets
        .find("inline void ThemeMenu(")
        .expect("ThemeMenu definition");
    let menu_end = widgets[menu_start..]
        .find("inline void Search(")
        .map(|o| menu_start + o)
        .expect("end of ThemeMenu");
    let menu = &widgets[menu_start..menu_end];
    assert!(
        menu.contains("win->appearanceMode"),
        "ThemeMenu must follow win->appearanceMode on !BERN_WINUI when ctx.appearance is empty"
    );
}

#[test]
fn winui3_snap_to_edges_and_pinned_foreground_reassertion_hardening() {
    let dir = std::env::temp_dir().join(format!("bern-winui3-snap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (pkg, src) in [
        (
            "snap-protocol",
            r#"
#[bern::protocol(namespace = "snap", version = 1)]
pub mod snap {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub snap_enabled: bool,
        pub pinned: bool,
    }

    #[commands]
    pub trait Commands {
        fn noop(&mut self) -> Result<(), CommandError>;
    }
}
"#,
        ),
        (
            "snap-ui",
            r#"
use bern::prelude::*;
use snap_protocol::snap;

#[component]
pub fn app(app: snap::Client, windows: AppWindows) -> impl View {
    ui! {
        WindowSet(handle: AppWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Main" }, initial: open) {
                Text(content: tr! { "en" => "Main" })
            }
            Window(
                id: tool,
                title: tr! { "en" => "Tool" },
                initial: closed,
                chrome: borderless,
                always_on_top: app.pinned,
                snap_to_edges: app.snap_enabled
            ) {
                Text(content: tr! { "en" => "Tool" })
            }
        }
    }
}
"#,
        ),
        ("snap-core", ""),
    ] {
        std::fs::create_dir_all(dir.join(pkg).join("src")).unwrap();
        std::fs::write(
            dir.join(pkg).join("Cargo.toml"),
            format!("[package]\nname = \"{pkg}\"\n"),
        )
        .unwrap();
        std::fs::write(dir.join(pkg).join("src/lib.rs"), src).unwrap();
    }
    std::fs::write(
        dir.join("Bern.toml"),
        "[app]\nid = \"snapwin\"\nbundle_id = \"dev.bern.snapwin\"\nversion = \"0.1.0\"\nname = { \"en\" = \"Snap Win\" }\n[languages]\nsupported = [\"en\"]\ndefault = \"en\"\n[protocol]\npackage = \"snap-protocol\"\nsource = \"snap-protocol/src/lib.rs\"\n[engine]\npackage = \"snap-core\"\ntype = \"snap_core::Engine\"\n[ui]\npackage = \"snap-ui\"\nsources = [\"snap-ui/src/lib.rs\"]\nroot = \"app\"\n[targets.windows]\nplatform = \"windows\"\nui = \"winui3\"\n",
    )
    .unwrap();
    let config = bern_compiler::config::load(&dir.join("Bern.toml")).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let app = compiled.app.on_platform("windows");
    let root = workspace();
    let target = config.targets[0].clone();
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: dir.join("out"),
        target,
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    };
    let files = WinUi3Windows.generate(&app, &context).unwrap();
    let generated: String = files
        .iter()
        .filter(|f| f.path.starts_with("app/"))
        .filter_map(|f| std::str::from_utf8(&f.contents).ok())
        .collect();
    assert!(
        generated.contains("w.snapToEdges = [](Ctx const& c) { return R::Truthy(c.Engine(0)); };"),
        "WinUI 3 window interface lacks snapToEdges binding:\n{generated}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let core = include_str!("../templates/cpp/bern_ui_core.inl");
    let widgets = include_str!("../templates/cpp/bern_ui_widgets.inl");
    let windows = include_str!("../templates/cpp/bern_ui_windows.inl");

    assert!(
        core.contains(
            "inline void SnapFloatingWindowPos(Win const& win, int& x, int& y, int w, int h);"
        ),
        "bern_ui_core.inl must forward-declare SnapFloatingWindowPos"
    );

    let btn_drag_start = widgets
        .find("struct ButtonWindowDragState {")
        .expect("ButtonWindowDragState");
    let btn_drag_end = widgets[btn_drag_start..]
        .find("inline bool IsPrimaryPointerPress(")
        .map(|o| btn_drag_start + o)
        .expect("end of ButtonWindowDragState");
    let btn_drag = &widgets[btn_drag_start..btn_drag_end];
    assert!(
        btn_drag.contains("WindowManager::SnapFloatingWindowPos(*win, nx, ny, cur.right - cur.left, cur.bottom - cur.top);"),
        "ButtonWindowDragState::Move must snap floating windows before SetWindowPos"
    );

    let snap_start = windows
        .find("inline double MonitorScaleForSnap(")
        .expect("MonitorScaleForSnap");
    let snap_end = windows[snap_start..]
        .find("inline std::wstring FrameRegPath(")
        .map(|o| snap_start + o)
        .expect("end of snap & pinned hook block");
    let block = &windows[snap_start..snap_end];
    for expected in [
        "GetDpiForMonitor",
        "MonitorScaleForSnap(mon, win.Scale())",
        "if (win.fullscreen.Peek() || (win.hwnd && IsZoomed(win.hwnd))) return;",
        "IsShellTaskbarOrDesktop",
        "IsSystemShellFlyout",
        "XamlExplorerHostIslandWindow",
        "NotifyIconOverflowWindow",
        "HasFullscreenExternalWindowOnMonitor",
        "DWMWA_CLOAKED",
        "LowestActiveOverlayHwnd",
        "auto snapshot = all;",
        "KeepBelowOverlay(*w);",
        "RepositionAttached(*w, true);",
        "if (!IsShellTaskbarOrDesktop(fg)) return;",
        "!w->hiddenReusable",
    ] {
        assert!(
            block.contains(expected),
            "WinUI 3 snap/pinned reassertion block missing `{expected}`"
        );
    }
    let repos_start = windows
        .find("inline void RepositionAttached(Win& host, bool forceZOrder) {")
        .expect("RepositionAttached definition");
    let repos_end = windows[repos_start..]
        .find("struct Pending {")
        .map(|o| repos_start + o)
        .expect("RepositionAttached insertAfter block");
    let repos_head = &windows[repos_start..repos_end];
    assert!(
        repos_head.contains("LowestActiveOverlayHwnd(host.hwnd)")
            && repos_head.contains("OverlayHwnd(host.Def().overlay)")
            && repos_head.contains("insertAfter = overlayAfter ? overlayAfter : HWND_TOPMOST;"),
        "RepositionAttached must keep attached children below active overlays:\n{repos_head}"
    );
    assert!(
        windows.contains("hiddenReusable.push_back(win);\n    SyncPinnedForegroundHook();"),
        "HideReusable must refresh SyncPinnedForegroundHook to prevent hook leaks"
    );
    assert!(
        windows.contains("Show(*win);\n            SyncPinnedForegroundHook();"),
        "Reusable window Show path must refresh SyncPinnedForegroundHook"
    );
}

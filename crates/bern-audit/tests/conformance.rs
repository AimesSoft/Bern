use base64::Engine as _;
use bern_audit::{
    AuditCategory, AuditFinding, AuditReport, AuditSeverity, AuditVerdict, ConformancePolicy,
    GPUI_KIT_DOMAINS, KitAuditOptions, KitDomainState, KitDomainStatus, L2Options,
    PropsSchemaRegistry, SpecMatrix, analyze_light_dark_screenshots, assert_kit_conformance,
    audit_kit_crate, audit_target_descriptor, audit_target_with_sources, build_kitchen_sink_app,
    build_supported_subset_app, build_unsupported_probe_apps, compare_with_baseline,
    decode_base64_png, inspect_layout_dump, run_l2_target_audit, validate_app_shapes,
};
use bern_ir::{Application, IR_VERSION};
use bern_target_api::{
    BuildContext, BuildPlan, ColorSource, Diagnostic, GeneratedFile, Target, TargetConfig,
    TargetDescriptor, WindowCapabilities, check_common, feature,
};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

fn temp_test_dir(tag: &str) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let dir =
        std::env::temp_dir().join(format!("bern-audit-test-{tag}-{}-{id}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp test dir");
    dir
}

struct TempDirGuard(PathBuf);

impl TempDirGuard {
    fn new(tag: &str) -> Self {
        Self(temp_test_dir(tag))
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn encode_rgba_png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("png header");
        writer.write_image_data(rgba).expect("png pixels");
    }
    bytes
}

// =========================================================================
// L0: Canonical IR Spec Matrix & Dynamic Props Schema Extraction
// =========================================================================

#[test]
fn l0_canonical_spec_matrix_loads_all_121_components_and_82_features() {
    let matrix = SpecMatrix::canonical();
    assert_eq!(
        matrix.components.len(),
        121,
        "expected 121 canonical IR components"
    );
    assert_eq!(
        matrix.features.len(),
        82,
        "expected 82 canonical TargetDescriptor features"
    );
    assert!(!matrix.motion_props.is_empty());
    assert!(!matrix.placement_props.is_empty());
    assert_eq!(GPUI_KIT_DOMAINS.len(), 15);

    let button = matrix.component("Button").expect("Button spec present");
    assert!(button.interactive);
    let prom = button
        .props
        .iter()
        .find(|p| p.name == "prominence")
        .expect("Button prominence prop");
    assert!(!prom.keywords.is_empty());
}

#[test]
fn l0_props_registry_parses_live_bern_gpui_src_with_syn() {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let gpui_src = manifest_dir
        .parent()
        .expect("crates dir")
        .join("bern-gpui/src");
    assert!(gpui_src.is_dir(), "expected bern-gpui/src directory");

    let registry = PropsSchemaRegistry::load_from_bern_gpui_src(&gpui_src);
    assert!(registry.len() >= 35, "expected at least 35 *Props structs");

    let btn_fields = registry
        .fields_for("ButtonProps")
        .expect("ButtonProps fields");
    for expected in ["label", "prominence", "role", "enabled", "shortcut"] {
        assert!(
            btn_fields.iter().any(|f| f == expected),
            "ButtonProps should contain `{expected}`"
        );
    }

    let slider_fields = registry
        .fields_for("SliderProps")
        .expect("SliderProps fields");
    for expected in ["min", "max", "step", "vertical", "hover"] {
        assert!(
            slider_fields.iter().any(|f| f == expected),
            "SliderProps should contain `{expected}`"
        );
    }
}

// =========================================================================
// L1 AST: GPUI Kit Honesty, Props Consumption, Control Registration, Hygiene
// =========================================================================

#[test]
fn l1_ast_catches_stubs_unconsumed_props_missing_control_colors_and_path_leaks() {
    let dir = TempDirGuard::new("l1-defects");
    let src_dir = dir.path().join("src");
    std::fs::create_dir_all(&src_dir).unwrap();

    // Manifest intentionally omits `form` and wrongly claims `table` is delegated.
    std::fs::write(
        dir.path().join("bern-kit.toml"),
        r#"
id = "demo-kit"
name = "Demo Kit"
version = "0.1.0"
entry = "demo_kit::DemoKit"
color_source = "bern_theme"
delegated_domains = ["table"]
"#,
    )
    .unwrap();

    let leaked_path = format!(
        "const BAD_PATH: &str = \"{}\";",
        concat!("/", "Users", "/developer/secret/repo")
    );

    let controls_rs = format!(
        r#"
{leaked_path}

pub struct DemoKit;

delegate_gpui_kit!(DemoKit, form);

impl ControlsKit for DemoKit {{
    // (a) todo!() stub
    fn switch(&self, _c: &Ctx, _id: &str, _props: SwitchProps) -> El {{
        todo!()
    }}

    // (b) destructuring with `..` + discarded field + missing Control registration + hardcoded hex color
    fn button(&self, c: &Ctx, id: &str, ButtonProps {{ label, icon: _, .. }}: ButtonProps) -> El {{
        let _color = rgb(0xFF00AA);
        render_text(c, id, label)
    }}

    // (c) explicit `let _ = props.field` discard + empty container shell
    fn icon_button(&self, _c: &Ctx, _id: &str, props: IconButtonProps) -> El {{
        let _ = props.label;
        div().into_any_element()
    }}

    // (d) honest interactive control reading all props via helper and registering Control
    fn picker(&self, c: &Ctx, id: &str, props: TableProps) -> El {{
        let _ = (id, &props.label);
        c.list(Control {{ target: id.into() }});
        render_picker(props.label, props.selection)
    }}
}}
"#
    );
    std::fs::write(src_dir.join("controls.rs"), controls_rs).unwrap();

    // Hardcoded colors inside `theme.rs` must NOT trigger KIT050.
    std::fs::write(
        src_dir.join("theme.rs"),
        r#"
impl ThemeKit for DemoKit {
    fn palette(&self) -> u32 {
        let _ok = rgb(0x112233);
        0x112233
    }
}
"#,
    )
    .unwrap();

    let report = audit_kit_crate(dir.path(), &KitAuditOptions::default());
    assert_eq!(report.verdict, AuditVerdict::Fail);

    // (a) Stub detected
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "KIT020" && f.subject.contains("switch")),
        "expected KIT020 stub defect on switch, got:\n{}",
        report.to_terminal_string()
    );

    // (b) Empty container shell detected on icon_button
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "KIT021" && f.subject.contains("icon_button")),
        "expected KIT021 empty shell defect on icon_button"
    );

    // (c) Destructured `..` and discarded fields detected on button & icon_button
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "KIT031" && f.subject.contains("ButtonProps.icon")),
        "expected KIT031 discarded field defect for ButtonProps.icon"
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "KIT030" && f.subject.contains("ButtonProps.prominence")),
        "expected KIT030 unconsumed field defect for ButtonProps.prominence omitted via `..`"
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "KIT031" && f.subject.contains("IconButtonProps.label")),
        "expected KIT031 discarded field defect for `let _ = props.label`"
    );

    // (d) Interactive control missing Control registration detected on button, NOT on picker
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "KIT040" && f.subject.contains("button")),
        "expected KIT040 missing Control registration on button"
    );
    assert!(
        !report
            .findings
            .iter()
            .any(|f| f.code == "KIT040" && f.subject.contains("picker")),
        "picker registers Control and must not trigger KIT040"
    );

    // (e) Hardcoded rgb(0x...) warned in controls.rs, NOT in theme.rs
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "KIT050" && f.file.as_deref() == Some("src/controls.rs")),
        "expected KIT050 hardcoded hex color warning in controls.rs"
    );
    assert!(
        !report
            .findings
            .iter()
            .any(|f| f.code == "KIT050" && f.file.as_deref() == Some("src/theme.rs")),
        "theme.rs should be exempt from KIT050"
    );

    // (f) Local absolute path leak detected as Critical
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "HYG001" && f.severity == AuditSeverity::Critical),
        "expected HYG001 critical path leak finding"
    );

    // (g) delegate_gpui_kit! cross-check against bern-kit.toml
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "KIT010" && f.subject.contains("table")),
        "expected KIT010 mismatch for manifest-declared but un-delegated `table`"
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "KIT011" && f.subject.contains("form")),
        "expected KIT011 mismatch for macro-delegated but undeclared `form`"
    );

    let form_status = report
        .kit_domains
        .iter()
        .find(|d| d.domain == "form")
        .expect("form domain");
    assert_eq!(form_status.state, KitDomainState::Delegated);
    let controls_status = report
        .kit_domains
        .iter()
        .find(|d| d.domain == "controls")
        .expect("controls domain");
    assert_eq!(controls_status.state, KitDomainState::Implemented);
}

#[test]
fn l1_ast_missing_manifest_warns_and_honest_delegated_kit_passes_policy() {
    let dir = TempDirGuard::new("l1-clean-delegated");
    let src_dir = dir.path().join("src");
    std::fs::create_dir_all(&src_dir).unwrap();

    // First verify missing `bern-kit.toml` yields KIT001 warning without aborting.
    std::fs::write(
        src_dir.join("lib.rs"),
        r#"
pub struct CleanKit;

impl TableKit for CleanKit {
    fn table(&self, _c: &Ctx, props: TableProps) -> El {
        render_table(props.label, props.selection)
    }
}

delegate_gpui_kit!(CleanKit, all);
"#,
    )
    .unwrap();

    let without_manifest = audit_kit_crate(dir.path(), &KitAuditOptions::default());
    assert_eq!(without_manifest.verdict, AuditVerdict::Warn);
    assert!(
        without_manifest
            .findings
            .iter()
            .any(|f| f.code == "KIT001" && f.severity == AuditSeverity::Warn)
    );
    assert_eq!(
        without_manifest
            .kit_domains
            .iter()
            .filter(|d| d.state == KitDomainState::Missing)
            .count(),
        0
    );

    // Now add a matching `bern-kit.toml` declaring the 14 delegated domains.
    let delegated_list: Vec<String> = GPUI_KIT_DOMAINS
        .iter()
        .filter(|d| d.id != "table")
        .map(|d| format!("\"{}\"", d.id))
        .collect();
    std::fs::write(
        dir.path().join("bern-kit.toml"),
        format!(
            r#"
id = "clean-kit"
name = "Clean Kit"
version = "1.0.0"
entry = "clean_kit::CleanKit"
color_source = "bern_theme"
delegated_domains = [{}]
"#,
            delegated_list.join(", ")
        ),
    )
    .unwrap();

    // Passes `allow_delegated()` policy.
    assert_kit_conformance(dir.path(), ConformancePolicy::allow_delegated());

    // Fails `strict()` policy because delegated domains exist.
    let strict_outcome = std::panic::catch_unwind(|| {
        assert_kit_conformance(dir.path(), ConformancePolicy::strict());
    });
    assert!(
        strict_outcome.is_err(),
        "strict policy must reject delegated domains"
    );
}

// =========================================================================
// L1 Static Scan & L2 Kitchen Sink Target Audits
// =========================================================================

struct MockTarget {
    honest_check: bool,
}

impl Target for MockTarget {
    fn descriptor(&self) -> TargetDescriptor {
        TargetDescriptor {
            id: "mock-desktop",
            ui: "mock",
            platforms: &["macos", "linux"],
            version: "0.1.0",
            ir_versions: IR_VERSION..=IR_VERSION,
            color_source: ColorSource::BernTheme,
            components: &[
                "Column",
                "Row",
                "Spacer",
                "Divider",
                "Text",
                "Label",
                "Button",
                "IconButton",
                "Switch",
                "TextInput",
                "Slider",
                "Picker",
                "Progress",
                "ScrollView",
                "Form",
                "Section",
                "Menu",
                "MenuItem",
                "Tabs",
                "Tab",
                "Disclosure",
                "EmptyState",
            ],
            windows: WindowCapabilities {
                native: true,
                virtual_windows: false,
                floating: false,
            },
            channels: &["ipc"],
            media: None,
            styles: &[],
            motion: &[],
            window_chrome: false,
            text_marks: false,
            dynamic_items: false,
            features: &[feature::SESSION_ACTIONS, feature::TEXT_LINES],
        }
    }

    fn check(&self, app: &Application, _config: &TargetConfig) -> Vec<Diagnostic> {
        if self.honest_check {
            check_common(self, app)
        } else {
            // Dishonest target: silently accepts everything.
            Vec::new()
        }
    }

    fn generate(
        &self,
        _app: &Application,
        _context: &BuildContext,
    ) -> Result<Vec<GeneratedFile>, Vec<Diagnostic>> {
        Ok(vec![GeneratedFile::text("main.txt", "generated ok")])
    }

    fn plan(
        &self,
        _app: &Application,
        _context: &BuildContext,
    ) -> Result<BuildPlan, Vec<Diagnostic>> {
        Ok(BuildPlan {
            steps: Vec::new(),
            run: None,
            products: Vec::new(),
            notes: Vec::new(),
        })
    }
}

#[test]
fn l1_static_scan_computes_coverage_and_detects_keep_native_signals() {
    let spec = SpecMatrix::canonical();
    let target = MockTarget { honest_check: true };
    let report = audit_target_descriptor(&target, &spec);
    let cov = report.target_coverage.as_ref().expect("coverage present");
    assert_eq!(cov.components.total, 121);
    assert_eq!(cov.components.supported, 22);
    assert_eq!(cov.components.missing.len(), 99);
    assert_eq!(cov.features.total, 82);
    assert_eq!(cov.features.supported, 2);
    assert_eq!(report.verdict, AuditVerdict::Pass);

    // Scan synthetic backend source tree with a keep-native signal & placeholder.
    let dir = TempDirGuard::new("l1-backend-src");
    std::fs::write(
        dir.path().join("window.swift"),
        "func hack(win: NSWindow) {\n    win.toolbar = nil\n}\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("emit.rs"), "pub fn emit() { todo!() }\n").unwrap();

    let src_report = audit_target_with_sources(&target, &spec, &[dir.path().to_path_buf()]);
    assert!(src_report.findings.iter().any(|f| f.code == "NAT001"));
    assert!(src_report.findings.iter().any(|f| f.code == "SRC001"));
    assert_eq!(src_report.verdict, AuditVerdict::Warn);
}

#[test]
fn l2_kitchen_sink_is_shape_valid_and_detects_silent_unsupported_components() {
    let full = build_kitchen_sink_app();
    let full_errors = validate_app_shapes(&full);
    assert!(
        full_errors.is_empty(),
        "kitchen-sink IR must pass check_shape cleanly: {full_errors:?}"
    );

    let honest = MockTarget { honest_check: true };
    let subset = build_supported_subset_app(&honest.descriptor());
    assert!(validate_app_shapes(&subset).is_empty());

    let probes = build_unsupported_probe_apps(&honest.descriptor());
    assert!(
        !probes.is_empty(),
        "expected unsupported component probes for partial target"
    );
    for (name, probe_app) in &probes {
        let errs = validate_app_shapes(probe_app);
        assert!(
            errs.is_empty(),
            "probe app for `{name}` failed shape validation: {errs:?}"
        );
    }

    let honest_res = run_l2_target_audit(&honest, &L2Options::default());
    assert_eq!(honest_res.supported_check_errors, 0);
    assert!(honest_res.silent_unsupported_components.is_empty());
    assert_eq!(honest_res.generated_files, 1);
    assert!(
        honest_res.findings.iter().all(|f| !f.severity.is_failure()),
        "honest target should have zero L2 failures: {:?}",
        honest_res.findings
    );

    let dishonest = MockTarget {
        honest_check: false,
    };
    let dishonest_res = run_l2_target_audit(&dishonest, &L2Options::default());
    assert!(
        !dishonest_res.silent_unsupported_components.is_empty(),
        "dishonest target must be caught silently accepting unsupported components"
    );
    assert!(dishonest_res.findings.iter().any(|f| f.code == "L202"));
}

// =========================================================================
// L3 Runtime Probe Helpers: Layout Dump & Light/Dark PNG Contrast Analysis
// =========================================================================

#[test]
fn l3_layout_dump_catches_zero_area_collapsed_controls() {
    let ok_json = r#"{
        "nodes": [
            { "target": "main.btn_ok", "width": 120.0, "height": 36.0 },
            { "target": "main.panel", "frame": { "width": 400.0, "height": 200.0 }, "children": [
                { "target": "main.input", "bounds": { "width": 240.0, "height": 32.0 } }
            ]}
        ]
    }"#;
    assert!(inspect_layout_dump(ok_json).is_empty());

    let collapsed_json = r#"{
        "controls": [
            { "target": "main.btn_ok", "width": 100.0, "height": 32.0 },
            { "target": "main.broken_slider", "width": 0.0, "height": 20.0 },
            { "target": "main.broken_picker", "frame": { "width": 80.0, "height": 0.0 } }
        ]
    }"#;
    let findings = inspect_layout_dump(collapsed_json);
    assert_eq!(findings.len(), 2);
    assert!(
        findings
            .iter()
            .any(|f| f.code == "RT020" && f.subject == "main.broken_slider")
    );
    assert!(
        findings
            .iter()
            .any(|f| f.code == "RT020" && f.subject == "main.broken_picker")
    );
}

#[test]
fn l3_screenshot_contrast_validates_light_dark_switch_dead_frames_and_unchanged_frames() {
    // Build 16x16 realistic light & dark frames with distinct UI regions (non-zero stddev).
    let make_frame = |bg: [u8; 4], fg: [u8; 4]| -> Vec<u8> {
        let mut rgba = Vec::with_capacity(16 * 16 * 4);
        for y in 0..16 {
            for x in 0..16 {
                let px = if (4..12).contains(&x) && (4..12).contains(&y) {
                    fg
                } else {
                    bg
                };
                rgba.extend_from_slice(&px);
            }
        }
        encode_rgba_png(16, 16, &rgba)
    };

    let light_png = make_frame([245, 246, 250, 255], [40, 80, 180, 255]);
    let dark_png = make_frame([24, 26, 32, 255], [130, 175, 250, 255]);

    // Roundtrip base64 decoding with data-URI prefix.
    let b64 = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&light_png)
    );
    assert_eq!(decode_base64_png(&b64).expect("decode b64"), light_png);

    // 1. Valid light/dark switch passes with zero findings.
    let ok = analyze_light_dark_screenshots(&light_png, &dark_png).expect("analyze ok");
    assert!(ok.theme_switch_detected);
    assert!(!ok.light_is_dead_frame);
    assert!(!ok.dark_is_dead_frame);
    assert!(ok.light_mean_luma > ok.dark_mean_luma + 0.4);
    assert!(
        ok.findings.is_empty(),
        "unexpected findings: {:?}",
        ok.findings
    );

    // 2. Hardcoded unchanged theme fails with RT032.
    let unchanged = analyze_light_dark_screenshots(&light_png, &light_png).expect("analyze same");
    assert!(!unchanged.theme_switch_detected);
    assert!(unchanged.findings.iter().any(|f| f.code == "RT032"));

    // 3. Solid black dead frame fails with RT030.
    let black_rgba = vec![0u8; 16 * 16 * 4]
        .chunks(4)
        .flat_map(|_| [0, 0, 0, 255])
        .collect::<Vec<_>>();
    let black_png = encode_rgba_png(16, 16, &black_rgba);
    let dead = analyze_light_dark_screenshots(&light_png, &black_png).expect("analyze dead");
    assert!(dead.dark_is_dead_frame);
    assert!(dead.findings.iter().any(|f| f.code == "RT030"));
}

// =========================================================================
// Baseline Regression Comparison & Report Formatting
// =========================================================================

#[test]
fn baseline_comparison_detects_coverage_drop_domain_drop_and_new_defects() {
    let spec = SpecMatrix::canonical();
    let target = MockTarget { honest_check: true };
    let mut base_report = audit_target_descriptor(&target, &spec);
    base_report.kit_domains = vec![KitDomainStatus {
        domain: "controls".into(),
        trait_name: "ControlsKit".into(),
        state: KitDomainState::Implemented,
        implemented_methods: vec!["button".into()],
        file: Some("src/controls.rs".into()),
        line: Some(1),
    }];
    let baseline = base_report.to_baseline();

    // Identical report -> no regression.
    let same = compare_with_baseline(&base_report, &baseline);
    assert!(!same.regressed);
    assert_eq!(same.component_delta, 0);
    assert!(same.new_failures.is_empty());

    // Regressed report: lower component coverage + domain dropped + new Defect.
    let mut regressed_report = base_report.clone();
    regressed_report
        .target_coverage
        .as_mut()
        .unwrap()
        .components
        .supported -= 3;
    regressed_report.kit_domains[0].state = KitDomainState::Delegated;
    regressed_report.push(AuditFinding::new(
        "KIT020",
        AuditSeverity::Defect,
        AuditCategory::Defect,
        "controls::button",
        "introduced todo!() stub",
    ));

    let diff = compare_with_baseline(&regressed_report, &baseline);
    assert!(diff.regressed);
    assert_eq!(diff.component_delta, -3);
    assert_eq!(diff.regressed_domains, vec!["controls".to_string()]);
    assert_eq!(diff.new_failures.len(), 1);

    // Formatters render cleanly.
    let term = regressed_report.to_terminal_string();
    let md = regressed_report.to_markdown();
    let json = regressed_report.to_json_pretty();
    assert!(term.contains("FAIL"));
    assert!(md.contains("## Findings"));
    let reparsed: AuditReport = serde_json::from_str(&json).expect("valid report JSON");
    assert_eq!(reparsed.verdict, AuditVerdict::Fail);
}

#[test]
fn l1_ast_traces_props_stored_in_render_once_element_struct() {
    let dir = TempDirGuard::new("render-once-props");
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(
        dir.path().join("src/lib.rs"),
        r#"
pub struct StructKit;

struct CustomSliderElement {
    props: SliderProps,
}

impl RenderOnce for CustomSliderElement {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        let p = self.props;
        let _range = (p.min, p.max, p.step, p.tint);
        div()
    }
}

impl BehaviorKit for StructKit {
    fn slider(&self, c: &Ctx, id: &'static str, _label: String, _model: Model, props: SliderProps) -> El {
        c.list(Control { target: id.into() });
        CustomSliderElement { props }.into_any_element()
    }
}
"#,
    )
    .unwrap();

    let gpui_src = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../bern-gpui/src");
    let props = PropsSchemaRegistry::load_from_bern_gpui_src(&gpui_src);
    let ast = bern_audit::ast_kit::audit_kit_sources(dir.path(), &props, None);
    let slider_prop_defects: Vec<&str> = ast
        .findings
        .iter()
        .filter(|f| (f.code == "KIT030" || f.code == "KIT031") && f.subject.contains("slider"))
        .map(|f| f.subject.as_str())
        .collect();
    for consumed in ["min", "max", "step", "tint"] {
        let needle = format!("(SliderProps.{consumed})");
        assert!(
            !slider_prop_defects.iter().any(|s| s.contains(&needle)),
            "{needle} was consumed via RenderOnce struct + local alias and must not trigger KIT030: {slider_prop_defects:?}"
        );
    }
    assert!(
        slider_prop_defects
            .iter()
            .any(|s| s.contains("(SliderProps.continuous)")),
        "unconsumed field SliderProps.continuous must still be flagged: {slider_prop_defects:?}"
    );
}

#[test]
fn l1_ast_traces_struct_update_rest_and_macro_token_props() {
    let dir = TempDirGuard::new("rest-and-macro-props");
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(
        dir.path().join("src/lib.rs"),
        r#"
pub struct MacroRestKit;

struct RecorderEl {
    props: ShortcutInputProps,
}

impl RenderOnce for RecorderEl {
    fn render(self, _w: &mut Window, _cx: &mut App) -> impl IntoElement {
        let _ = (self.props.enabled, self.props.prompt, self.props.empty);
        div()
    }
}

impl BehaviorKit for MacroRestKit {
    fn shortcut_input(&self, c: &Ctx, id: &'static str, _current: String, props: ShortcutInputProps, _choose: Commit) -> El {
        c.list(Control { target: id.into() });
        RecorderEl { props: ShortcutInputProps { enabled: true, ..props } }.into_any_element()
    }
}

impl LayoutKit for MacroRestKit {
    fn accordion(&self, c: &Ctx, props: AccordionProps, _children: Vec<El>) -> El {
        let _k = format!("{}#open", c.key(props.id));
        div().into_any_element()
    }
}
"#,
    )
    .unwrap();

    let gpui_src = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../bern-gpui/src");
    let props = PropsSchemaRegistry::load_from_bern_gpui_src(&gpui_src);
    let ast = bern_audit::ast_kit::audit_kit_sources(dir.path(), &props, None);
    let subjects: Vec<&str> = ast
        .findings
        .iter()
        .filter(|f| f.code == "KIT030" || f.code == "KIT031")
        .map(|f| f.subject.as_str())
        .collect();
    assert!(
        !subjects
            .iter()
            .any(|s| s.contains("(ShortcutInputProps.prompt)")),
        "struct update `..props` must trace into RenderOnce: {subjects:?}"
    );
    assert!(
        !subjects
            .iter()
            .any(|s| s.contains("(ShortcutInputProps.empty)")),
        "struct update `..props` must trace into RenderOnce: {subjects:?}"
    );
    assert!(
        !subjects.iter().any(|s| s.contains("(AccordionProps.id)")),
        "macro invocation `format!(..., c.key(props.id))` must mark props.id consumed: {subjects:?}"
    );
}

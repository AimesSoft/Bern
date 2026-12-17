//! L3: Offscreen GPUI runtime contract probe (IPC window/control verification,
//! layout-dump 0x0 collapse detection, and light/dark screenshot contrast analysis).

use crate::kitchen_sink::make_temp_dir;
use crate::report::{AuditCategory, AuditFinding, AuditSeverity};
use base64::Engine as _;
use bern_adapter_json::{ClientMessage, ServerMessage};
use bern_target_api::KitConfig;
use bern_transport_ipc::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// RAII process guard that always terminates the child process and removes
/// isolated temporary directories when dropped.
pub struct ChildGuard {
    child: Child,
    cleanup_dirs: Vec<PathBuf>,
}

impl ChildGuard {
    pub fn new(child: Child, cleanup_dirs: Vec<PathBuf>) -> Self {
        Self {
            child,
            cleanup_dirs,
        }
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.child.try_wait()
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        for dir in &self.cleanup_dirs {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}

/// How the L3 runtime probe locates or builds the offscreen GPUI binary.
#[derive(Clone, Debug)]
pub enum ProbeBinarySource {
    /// Use an already-compiled GPUI probe application executable.
    Executable { path: PathBuf, bundle_id: String },
    /// Generate a minimal interactive kitchen-sink GPUI probe project from
    /// `bern_root` + `kit` and build it via `bern-cli` (or `cargo`).
    GenerateAndBuild {
        bern_root: PathBuf,
        kit: Box<KitConfig>,
        bern_cli_binary: Option<PathBuf>,
        cargo_target_dir: Option<PathBuf>,
    },
}

/// One interactive assertion executed over IPC against the running probe app.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct InteractionCheck {
    pub target: String,
    pub command: String,
    pub params: Map<String, Json>,
    /// Optional expected substring/value in `ui.inspect` after the command runs.
    pub expect_value_change: bool,
}

/// Configuration for [`run_gpui_runtime_probe`].
#[derive(Clone, Debug)]
pub struct RuntimeProbeConfig {
    pub source: ProbeBinarySource,
    /// Control targets expected to be present in `ui.inspect`.
    pub expected_controls: Vec<String>,
    /// Interactive commands (`ui.activate`, `ui.set_bool`, `ui.edit`, etc.) to execute and verify.
    pub interactions: Vec<InteractionCheck>,
    /// Timeout while waiting for the IPC socket to become ready.
    pub startup_timeout: Duration,
    /// Delay after launch before taking screenshots so initial layout settles.
    pub settle_delay: Duration,
}

impl Default for RuntimeProbeConfig {
    fn default() -> Self {
        Self {
            source: ProbeBinarySource::Executable {
                path: PathBuf::new(),
                bundle_id: "com.bern.audit.probe".into(),
            },
            expected_controls: vec![
                "probe_button".into(),
                "probe_switch".into(),
                "probe_input".into(),
                "probe_slider".into(),
                "probe_picker".into(),
            ],
            interactions: vec![
                InteractionCheck {
                    target: "probe_button".into(),
                    command: "ui.activate".into(),
                    params: Map::new(),
                    expect_value_change: false,
                },
                InteractionCheck {
                    target: "probe_switch".into(),
                    command: "ui.set_bool".into(),
                    params: {
                        let mut m = Map::new();
                        m.insert("value".into(), Json::Bool(true));
                        m
                    },
                    expect_value_change: true,
                },
                InteractionCheck {
                    target: "probe_input".into(),
                    command: "ui.edit".into(),
                    params: {
                        let mut m = Map::new();
                        m.insert("value".into(), Json::String("audit-ok".into()));
                        m
                    },
                    expect_value_change: true,
                },
            ],
            startup_timeout: Duration::from_secs(20),
            settle_delay: Duration::from_millis(400),
        }
    }
}

/// Metrics and findings from comparing a Light-mode screenshot against a Dark-mode screenshot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ThemeContrastReport {
    pub light_width: u32,
    pub light_height: u32,
    pub dark_width: u32,
    pub dark_height: u32,
    /// Average relative luminance in `[0.0, 1.0]` for the light screenshot.
    pub light_mean_luma: f64,
    /// Average relative luminance in `[0.0, 1.0]` for the dark screenshot.
    pub dark_mean_luma: f64,
    /// Luminance standard deviation of the light frame (detects solid dead frames).
    pub light_luma_stddev: f64,
    /// Luminance standard deviation of the dark frame (detects solid dead frames).
    pub dark_luma_stddev: f64,
    /// Mean absolute RGB channel difference in `[0.0, 1.0]` across overlapping pixels.
    pub mean_pixel_diff: f64,
    /// Fraction of pixels whose RGB channels differ meaningfully between light and dark.
    pub changed_pixel_ratio: f64,
    pub light_is_dead_frame: bool,
    pub dark_is_dead_frame: bool,
    pub theme_switch_detected: bool,
    pub findings: Vec<AuditFinding>,
}

/// Outcome of running an L3 offscreen GPUI runtime probe across light & dark runs.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuntimeProbeResult {
    pub light_window_count: usize,
    pub dark_window_count: usize,
    pub inspected_controls: Vec<String>,
    pub verified_interactions: Vec<String>,
    pub theme_contrast: Option<ThemeContrastReport>,
    pub findings: Vec<AuditFinding>,
}

/// Inspect a `BERN_LAYOUT_DUMP` JSON payload for zero-area (`width <= 0 || height <= 0`)
/// or non-finite collapsed controls.
///
/// Accepts:
/// - a top-level JSON array of layout node objects,
/// - an object containing `nodes`, `controls`, `elements`, or `windows` arrays, or
/// - a single root node object with recursive `children`.
pub fn inspect_layout_dump(json: &str) -> Vec<AuditFinding> {
    let mut findings = Vec::new();
    let value: Json = match serde_json::from_str(json) {
        Ok(v) => v,
        Err(err) => {
            findings.push(AuditFinding::new(
                "RT021",
                AuditSeverity::Defect,
                AuditCategory::Runtime,
                "layout_dump",
                format!("failed to parse BERN_LAYOUT_DUMP JSON: {err}"),
            ));
            return findings;
        }
    };

    let mut visited = 0usize;
    walk_layout_json(&value, "root", &mut visited, &mut findings);
    if visited == 0 {
        findings.push(AuditFinding::new(
            "RT022",
            AuditSeverity::Warn,
            AuditCategory::Runtime,
            "layout_dump",
            "BERN_LAYOUT_DUMP contained no nodes with geometry bounds",
        ));
    }
    findings
}

fn walk_layout_json(
    value: &Json,
    fallback_path: &str,
    visited: &mut usize,
    findings: &mut Vec<AuditFinding>,
) {
    match value {
        Json::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                walk_layout_json(item, &format!("{fallback_path}[{idx}]"), visited, findings);
            }
        }
        Json::Object(map) => {
            let id = map
                .get("target")
                .or_else(|| map.get("id"))
                .or_else(|| map.get("name"))
                .or_else(|| map.get("kind"))
                .and_then(Json::as_str)
                .unwrap_or(fallback_path);

            let dims = extract_dimensions(map);
            if let Some((w, h)) = dims {
                *visited += 1;
                let hidden = map
                    .get("visible")
                    .and_then(Json::as_bool)
                    .is_some_and(|v| !v)
                    || map.get("hidden").and_then(Json::as_bool).is_some_and(|v| v);
                if !hidden && (!w.is_finite() || !h.is_finite() || w <= 0.0 || h <= 0.0) {
                    findings.push(
                        AuditFinding::new(
                            "RT020",
                            AuditSeverity::Defect,
                            AuditCategory::Runtime,
                            id.to_string(),
                            format!(
                                "control `{id}` collapsed to degenerate layout bounds ({w}x{h})"
                            ),
                        )
                        .with_remediation(
                            "Ensure the GPUI element sets non-zero intrinsic or flex bounds during layout.",
                        ),
                    );
                }
            }

            for list_key in [
                "children", "nodes", "controls", "elements", "windows", "viewport", "content",
            ] {
                if let Some(sub) = map.get(list_key) {
                    walk_layout_json(sub, &format!("{id}.{list_key}"), visited, findings);
                }
            }
        }
        _ => {}
    }
}

fn extract_dimensions(map: &Map<String, Json>) -> Option<(f64, f64)> {
    if let (Some(w), Some(h)) = (
        map.get("width").and_then(Json::as_f64),
        map.get("height").and_then(Json::as_f64),
    ) {
        return Some((w, h));
    }
    for nested_key in ["frame", "bounds", "rect", "size"] {
        if let Some(Json::Object(nested)) = map.get(nested_key)
            && let (Some(w), Some(h)) = (
                nested.get("width").and_then(Json::as_f64),
                nested.get("height").and_then(Json::as_f64),
            )
        {
            return Some((w, h));
        }
    }
    None
}

/// Decode a Base64-encoded PNG string (optionally prefixed with `data:image/png;base64,`).
pub fn decode_base64_png(encoded: &str) -> Result<Vec<u8>, String> {
    let trimmed = encoded
        .trim()
        .strip_prefix("data:image/png;base64,")
        .unwrap_or(encoded.trim());
    let compact: String = trimmed.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD
        .decode(compact.as_bytes())
        .map_err(|err| format!("invalid base64 PNG data: {err}"))
}

struct DecodedRgba {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

fn decode_png_rgba(png_bytes: &[u8]) -> Result<DecodedRgba, String> {
    // If the PNG carries HDR transfer characteristics (PQ/HLG), decode via `bern-image`
    // and tone-map to SDR RGBA8 so luminance comparison remains accurate.
    if bern_image::kind(png_bytes).is_some()
        && let Ok(Some(hdr)) = bern_image::decode(png_bytes, None, bern_image::Primaries::Bt709)
    {
        return Ok(DecodedRgba {
            width: hdr.width,
            height: hdr.height,
            rgba: hdr.to_sdr(),
        });
    }

    let mut decoder = png::Decoder::new(Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|err| format!("failed to decode PNG header: {err}"))?;
    let mut buf = vec![
        0u8;
        reader
            .output_buffer_size()
            .ok_or_else(|| "PNG image dimensions overflow buffer size".to_string())?
    ];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|err| format!("failed to decode PNG frame: {err}"))?;
    let raw = &buf[..info.buffer_size()];

    let rgba = match info.color_type {
        png::ColorType::Rgba => raw.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for px in raw.as_chunks::<3>().0 {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &g in raw {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for px in raw.as_chunks::<2>().0 {
                out.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
            out
        }
        png::ColorType::Indexed => {
            return Err("unexpected unexpanded indexed PNG".into());
        }
    };

    Ok(DecodedRgba {
        width: info.width,
        height: info.height,
        rgba,
    })
}

fn frame_luma_stats(rgba: &[u8]) -> (f64, f64, bool) {
    let pixel_count = rgba.len() / 4;
    if pixel_count == 0 {
        return (0.0, 0.0, true);
    }
    let mut sum = 0.0f64;
    let mut sum_sq = 0.0f64;
    for px in rgba.as_chunks::<4>().0 {
        let r = px[0] as f64 / 255.0;
        let g = px[1] as f64 / 255.0;
        let b = px[2] as f64 / 255.0;
        let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        sum += luma;
        sum_sq += luma * luma;
    }
    let mean = sum / pixel_count as f64;
    let variance = (sum_sq / pixel_count as f64 - mean * mean).max(0.0);
    let stddev = variance.sqrt();
    // Solid pure black or pure white frames (near-zero variance at extremes) are dead frames.
    let is_dead = (mean < 0.01 || mean > 0.99) && stddev < 0.005;
    (mean, stddev, is_dead)
}

/// Analyze Light-mode and Dark-mode PNG screenshots for dead frames and genuine
/// light/dark theme contrast switching.
///
/// Flags:
/// - `RT030` (`Defect`): solid black or solid white dead frame in either appearance,
/// - `RT031` (`Warn`): dimension mismatch between light and dark captures,
/// - `RT032` (`Defect`): light and dark frames are visually identical or fail to shift
///   brightness across appearances (catches hardcoded hex colors ignoring theme tokens).
pub fn analyze_light_dark_screenshots(
    light_png: &[u8],
    dark_png: &[u8],
) -> Result<ThemeContrastReport, String> {
    let light = decode_png_rgba(light_png)?;
    let dark = decode_png_rgba(dark_png)?;

    let (light_mean_luma, light_luma_stddev, light_is_dead_frame) = frame_luma_stats(&light.rgba);
    let (dark_mean_luma, dark_luma_stddev, dark_is_dead_frame) = frame_luma_stats(&dark.rgba);

    let mut findings = Vec::new();
    if light_is_dead_frame {
        findings.push(AuditFinding::new(
            "RT030",
            AuditSeverity::Defect,
            AuditCategory::Runtime,
            "screenshot:light",
            format!(
                "light-mode screenshot appears to be a solid dead frame (mean_luma={light_mean_luma:.4}, stddev={light_luma_stddev:.4})"
            ),
        ));
    }
    if dark_is_dead_frame {
        findings.push(AuditFinding::new(
            "RT030",
            AuditSeverity::Defect,
            AuditCategory::Runtime,
            "screenshot:dark",
            format!(
                "dark-mode screenshot appears to be a solid dead frame (mean_luma={dark_mean_luma:.4}, stddev={dark_luma_stddev:.4})"
            ),
        ));
    }

    if light.width != dark.width || light.height != dark.height {
        findings.push(AuditFinding::new(
            "RT031",
            AuditSeverity::Warn,
            AuditCategory::Runtime,
            "screenshot:dimensions",
            format!(
                "light ({0}x{1}) and dark ({2}x{3}) screenshots have different dimensions",
                light.width, light.height, dark.width, dark.height
            ),
        ));
    }

    let cmp_w = light.width.min(dark.width) as usize;
    let cmp_h = light.height.min(dark.height) as usize;
    let total_px = cmp_w * cmp_h;
    let mut diff_sum = 0.0f64;
    let mut changed_px = 0usize;

    for y in 0..cmp_h {
        for x in 0..cmp_w {
            let li = (y * light.width as usize + x) * 4;
            let di = (y * dark.width as usize + x) * 4;
            let dr = (light.rgba[li] as f64 - dark.rgba[di] as f64).abs() / 255.0;
            let dg = (light.rgba[li + 1] as f64 - dark.rgba[di + 1] as f64).abs() / 255.0;
            let db = (light.rgba[li + 2] as f64 - dark.rgba[di + 2] as f64).abs() / 255.0;
            let px_diff = (dr + dg + db) / 3.0;
            diff_sum += px_diff;
            if px_diff > 0.04 {
                changed_px += 1;
            }
        }
    }

    let mean_pixel_diff = if total_px == 0 {
        0.0
    } else {
        diff_sum / total_px as f64
    };
    let changed_pixel_ratio = if total_px == 0 {
        0.0
    } else {
        changed_px as f64 / total_px as f64
    };
    let luma_delta = light_mean_luma - dark_mean_luma;

    let theme_switch_detected =
        mean_pixel_diff >= 0.08 && changed_pixel_ratio >= 0.25 && luma_delta >= 0.12;

    if !light_is_dead_frame && !dark_is_dead_frame && !theme_switch_detected {
        findings.push(
            AuditFinding::new(
                "RT032",
                AuditSeverity::Defect,
                AuditCategory::Runtime,
                "screenshot:theme_contrast",
                format!(
                    "light/dark theme switching did not produce sufficient visual contrast (light_luma={light_mean_luma:.3}, dark_luma={dark_mean_luma:.3}, mean_pixel_diff={mean_pixel_diff:.3}, changed_pixels={:.1}%)",
                    changed_pixel_ratio * 100.0
                ),
            )
            .with_remediation(
                "Replace hardcoded hex colors with semantic theme roles so light and dark appearances switch cleanly.",
            ),
        );
    }

    Ok(ThemeContrastReport {
        light_width: light.width,
        light_height: light.height,
        dark_width: dark.width,
        dark_height: dark.height,
        light_mean_luma,
        dark_mean_luma,
        light_luma_stddev,
        dark_luma_stddev,
        mean_pixel_diff,
        changed_pixel_ratio,
        light_is_dead_frame,
        dark_is_dead_frame,
        theme_switch_detected,
        findings,
    })
}

/// Generate a minimal standalone interactive Bern GPUI probe project in `dir`
/// configured to use `kit`, suitable for building and launching offscreen.
pub fn generate_probe_project(
    dir: &Path,
    bern_root: &Path,
    kit: &KitConfig,
) -> std::io::Result<String> {
    let bundle_id = format!("com.bern.audit.probe.{}", kit.cache_slug());
    let crates_dir = bern_root.join("crates");
    let bern_dep = format!(
        "path = \"{}\"",
        crates_dir
            .join("bern")
            .display()
            .to_string()
            .replace('\\', "/")
    );

    let kit_section = if kit.is_builtin_default()
        || kit.is_builtin_md3e()
        || matches!(kit.name.as_str(), "default" | "md3e")
    {
        String::new()
    } else {
        let mut lines = Vec::new();
        lines.push(format!("[kits.{}]", kit.name));
        lines.push(format!("package = \"{}\"", kit.package));
        lines.push(format!("entry = \"{}\"", kit.entry));
        match &kit.source {
            bern_target_api::KitSource::Builtin { id } if id == "md3e" => {
                lines.push(format!(
                    "path = \"{}\"",
                    crates_dir
                        .join("bern-gpui-md3e")
                        .display()
                        .to_string()
                        .replace('\\', "/")
                ));
            }
            bern_target_api::KitSource::Path { path } => {
                lines.push(format!(
                    "path = \"{}\"",
                    path.display().to_string().replace('\\', "/")
                ));
            }
            bern_target_api::KitSource::Registry { version } => {
                lines.push(format!("version = \"{version}\""));
            }
            bern_target_api::KitSource::Git {
                git,
                branch,
                tag,
                rev,
            } => {
                lines.push(format!("git = \"{git}\""));
                if let Some(b) = branch {
                    lines.push(format!("branch = \"{b}\""));
                }
                if let Some(t) = tag {
                    lines.push(format!("tag = \"{t}\""));
                }
                if let Some(r) = rev {
                    lines.push(format!("rev = \"{r}\""));
                }
            }
            bern_target_api::KitSource::Builtin { .. } => {}
        }
        lines.join("\n")
    };

    let kit_target_line = if kit.is_builtin_default() {
        String::new()
    } else {
        format!("kit = \"{}\"\n", kit.name)
    };

    let bern_toml = format!(
        r#"[app]
id = "audit_probe"
name = {{ en = "Audit Probe" }}
bundle_id = "{bundle_id}"
version = "0.1.0"

[languages]
default = "en"
supported = ["en"]

[protocol]
package = "probe-protocol"
source = "probe-protocol/src/lib.rs"

[engine]
package = "probe-core"
type = "probe_core::ProbeEngine"

[ui]
package = "probe-ui"
sources = ["probe-ui/src/lib.rs"]
root = "app"

[targets.desktop]
platform = "{os}"
ui = "gpui"
{kit_target_line}channels = ["ipc"]

{kit_section}
"#,
        os = std::env::consts::OS,
    );

    std::fs::create_dir_all(dir.join("probe-protocol/src"))?;
    std::fs::create_dir_all(dir.join("probe-core/src"))?;
    std::fs::create_dir_all(dir.join("probe-ui/src"))?;

    std::fs::write(dir.join("Bern.toml"), bern_toml)?;
    let toolchain_src = bern_root.join("rust-toolchain.toml");
    if toolchain_src.is_file() {
        let _ = std::fs::copy(&toolchain_src, dir.join("rust-toolchain.toml"));
    }
    std::fs::write(
        dir.join("Cargo.toml"),
        format!(
            r#"[workspace]
resolver = "3"
members = ["probe-protocol", "probe-core", "probe-ui"]

[workspace.dependencies]
bern = {{ {bern_dep} }}
"#
        ),
    )?;

    std::fs::write(
        dir.join("probe-protocol/Cargo.toml"),
        r#"[package]
name = "probe-protocol"
version = "0.1.0"
edition = "2024"

[dependencies]
bern.workspace = true
"#,
    )?;
    std::fs::write(
        dir.join("probe-protocol/src/lib.rs"),
        r#"#[bern::protocol(namespace = "probe", version = 1)]
pub mod probe {
    use bern::prelude::*;

    #[state]
    pub struct State {
        pub clicks: i64,
    }

    #[commands]
    pub trait Commands {
        fn click(&mut self) -> Result<(), CommandError>;
    }
}
"#,
    )?;

    std::fs::write(
        dir.join("probe-core/Cargo.toml"),
        r#"[package]
name = "probe-core"
version = "0.1.0"
edition = "2024"

[dependencies]
bern.workspace = true
probe-protocol = { path = "../probe-protocol" }
"#,
    )?;
    std::fs::write(
        dir.join("probe-core/src/lib.rs"),
        r#"use bern::CommandError;
use probe_protocol::probe::{self, State};

pub struct ProbeEngine {
    state: State,
}

impl Default for ProbeEngine {
    fn default() -> Self {
        Self {
            state: State { clicks: 0 },
        }
    }
}

impl probe::Commands for ProbeEngine {
    fn click(&mut self) -> Result<(), CommandError> {
        self.state.clicks += 1;
        Ok(())
    }
}

impl probe::Engine for ProbeEngine {
    fn state(&self) -> &State {
        &self.state
    }
}
"#,
    )?;

    std::fs::write(
        dir.join("probe-ui/Cargo.toml"),
        r#"[package]
name = "probe-ui"
version = "0.1.0"
edition = "2024"

[dependencies]
bern.workspace = true
probe-protocol = { path = "../probe-protocol" }
"#,
    )?;
    std::fs::write(
        dir.join("probe-ui/src/lib.rs"),
        r#"use bern::prelude::*;
use probe_protocol::probe;

#[bern::value]
pub enum Mode {
    #[label(tr! { "en" => "Standard" })]
    Standard,
    #[label(tr! { "en" => "Compact" })]
    Compact,
}

#[bern::session]
pub struct ProbeDraft {
    pub enabled: bool,
    pub note: String,
    #[initial(50.0)]
    pub level: f64,
    pub mode: Mode,
}

#[component]
pub fn app(app: probe::Client, windows: ProbeWindows, #[session] draft: ProbeDraft) -> impl View {
    ui! {
        WindowSet(handle: ProbeWindows, primary: main) {
            Window(id: main, title: tr! { "en" => "Audit Probe" }, initial: open, width: 800, height: 600) {
                Column(padding: 16, gap: 12) {
                    Text(content: tr! { "en" => "GPUI Kit Runtime Probe" }, style: title)
                    Button(id: probe_button, label: tr! { "en" => "Increment" }, prominence: prominent) => app.click()
                    Switch(id: probe_switch, label: tr! { "en" => "Toggle" }, value: draft.enabled)
                    TextInput(id: probe_input, label: tr! { "en" => "Note" }, value: draft.note)
                    Slider(id: probe_slider, label: tr! { "en" => "Level" }, value: draft.level, min: 0, max: 100)
                    Picker(id: probe_picker, label: tr! { "en" => "Mode" }, value: draft.mode)
                }
            }
        }
    }
}
"#,
    )?;

    Ok(bundle_id)
}

/// Execute the full L3 offscreen GPUI runtime probe across Light and Dark runs.
pub fn run_gpui_runtime_probe(config: &RuntimeProbeConfig) -> RuntimeProbeResult {
    let mut findings = Vec::new();
    let mut cleanup_root: Option<PathBuf> = None;

    let (exe_path, bundle_id) = match &config.source {
        ProbeBinarySource::Executable { path, bundle_id } => (path.clone(), bundle_id.clone()),
        ProbeBinarySource::GenerateAndBuild {
            bern_root,
            kit,
            bern_cli_binary,
            cargo_target_dir,
        } => {
            let stage = if let Some(target_dir) = cargo_target_dir {
                let dir = target_dir.join("bern-audit-probe").join(kit.cache_slug());
                let _ = std::fs::create_dir_all(&dir);
                dir
            } else {
                let dir = make_temp_dir("bern-audit-probe-proj");
                cleanup_root = Some(dir.clone());
                dir
            };
            let bundle_id = match generate_probe_project(&stage, bern_root, kit) {
                Ok(id) => id,
                Err(err) => {
                    findings.push(AuditFinding::new(
                        "RT001",
                        AuditSeverity::Defect,
                        AuditCategory::Runtime,
                        "probe_project",
                        format!("failed to generate GPUI probe project: {err}"),
                    ));
                    if let Some(root) = cleanup_root {
                        let _ = std::fs::remove_dir_all(root);
                    }
                    return RuntimeProbeResult {
                        light_window_count: 0,
                        dark_window_count: 0,
                        inspected_controls: Vec::new(),
                        verified_interactions: Vec::new(),
                        theme_contrast: None,
                        findings,
                    };
                }
            };
            let cli_bin = bern_cli_binary
                .clone()
                .unwrap_or_else(|| PathBuf::from("bern"));
            let mut build = Command::new(&cli_bin);
            build
                .arg("build")
                .arg("--target")
                .arg("desktop")
                .current_dir(&stage);
            if let Some(target_dir) = cargo_target_dir {
                build.env("CARGO_TARGET_DIR", target_dir);
            }
            match build.output() {
                Ok(output) if output.status.success() => {
                    let candidate = find_built_executable(&stage.join("target/bern/desktop"))
                        .or_else(|| {
                            cargo_target_dir
                                .as_deref()
                                .and_then(|td| find_named_executable(&td.join("debug")))
                        })
                        .or_else(|| find_built_executable(&stage.join("target")));
                    match candidate {
                        Some(exe) => (exe, bundle_id),
                        None => {
                            findings.push(AuditFinding::new(
                                "RT002",
                                AuditSeverity::Defect,
                                AuditCategory::Runtime,
                                "probe_build",
                                "probe build succeeded but no executable was found under `target/bern/desktop`",
                            ));
                            if let Some(root) = cleanup_root {
                                let _ = std::fs::remove_dir_all(root);
                            }
                            return RuntimeProbeResult {
                                light_window_count: 0,
                                dark_window_count: 0,
                                inspected_controls: Vec::new(),
                                verified_interactions: Vec::new(),
                                theme_contrast: None,
                                findings,
                            };
                        }
                    }
                }
                Ok(output) => {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    let all_lines: Vec<&str> = stderr.lines().collect();
                    let start = all_lines.len().saturating_sub(30);
                    let snippet = all_lines[start..].join("\n");
                    findings.push(AuditFinding::new(
                        "RT002",
                        AuditSeverity::Defect,
                        AuditCategory::Runtime,
                        "probe_build",
                        format!("failed to build GPUI probe project:\n{snippet}"),
                    ));
                    if let Some(root) = cleanup_root {
                        let _ = std::fs::remove_dir_all(root);
                    }
                    return RuntimeProbeResult {
                        light_window_count: 0,
                        dark_window_count: 0,
                        inspected_controls: Vec::new(),
                        verified_interactions: Vec::new(),
                        theme_contrast: None,
                        findings,
                    };
                }
                Err(err) => {
                    findings.push(AuditFinding::new(
                        "RT002",
                        AuditSeverity::Defect,
                        AuditCategory::Runtime,
                        "probe_build",
                        format!(
                            "failed to invoke `{}` to build probe: {err}",
                            cli_bin.display()
                        ),
                    ));
                    if let Some(root) = cleanup_root {
                        let _ = std::fs::remove_dir_all(root);
                    }
                    return RuntimeProbeResult {
                        light_window_count: 0,
                        dark_window_count: 0,
                        inspected_controls: Vec::new(),
                        verified_interactions: Vec::new(),
                        theme_contrast: None,
                        findings,
                    };
                }
            }
        }
    };

    let light_run = run_single_appearance_probe(&exe_path, &bundle_id, "light", config, true);
    let dark_run = run_single_appearance_probe(&exe_path, &bundle_id, "dark", config, false);

    findings.extend(light_run.findings);
    findings.extend(dark_run.findings);

    let mut theme_contrast = None;
    if let (Some(light_png), Some(dark_png)) = (light_run.screenshot_png, dark_run.screenshot_png) {
        match analyze_light_dark_screenshots(&light_png, &dark_png) {
            Ok(report) => {
                findings.extend(report.findings.clone());
                theme_contrast = Some(report);
            }
            Err(err) => {
                findings.push(AuditFinding::new(
                    "RT033",
                    AuditSeverity::Defect,
                    AuditCategory::Runtime,
                    "screenshot",
                    format!("failed to analyze light/dark screenshots: {err}"),
                ));
            }
        }
    }

    if let Some(root) = cleanup_root {
        let _ = std::fs::remove_dir_all(root);
    }

    RuntimeProbeResult {
        light_window_count: light_run.window_count,
        dark_window_count: dark_run.window_count,
        inspected_controls: light_run.inspected_controls,
        verified_interactions: light_run.verified_interactions,
        theme_contrast,
        findings,
    }
}

struct SingleRunOutcome {
    window_count: usize,
    inspected_controls: Vec<String>,
    verified_interactions: Vec<String>,
    screenshot_png: Option<Vec<u8>>,
    findings: Vec<AuditFinding>,
}

fn run_single_appearance_probe(
    exe_path: &Path,
    bundle_id: &str,
    appearance: &str,
    config: &RuntimeProbeConfig,
    run_interactions: bool,
) -> SingleRunOutcome {
    let mut findings = Vec::new();
    let ipc_dir = make_short_ipc_dir(appearance);
    let dump_path = ipc_dir.join("layout-dump.json");

    let child = match Command::new(exe_path)
        .env("BERN_WINDOW_OFFSCREEN", "1")
        .env("BERN_MOTION", "reduce")
        .env("BERN_APPEARANCE", appearance)
        .env("BERN_IPC_DIR", &ipc_dir)
        .env("BERN_LAYOUT_DUMP", &dump_path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        Ok(child) => child,
        Err(err) => {
            let _ = std::fs::remove_dir_all(&ipc_dir);
            findings.push(AuditFinding::new(
                "RT003",
                AuditSeverity::Defect,
                AuditCategory::Runtime,
                format!("launch:{appearance}"),
                format!(
                    "failed to launch probe binary `{}`: {err}",
                    exe_path.display()
                ),
            ));
            return SingleRunOutcome {
                window_count: 0,
                inspected_controls: Vec::new(),
                verified_interactions: Vec::new(),
                screenshot_png: None,
                findings,
            };
        }
    };

    let mut guard = ChildGuard::new(child, vec![ipc_dir.clone()]);

    let sock_dir = ipc_dir.join(format!(
        "bern-{:016x}",
        bern_protocol::fingerprint_bytes(bundle_id.as_bytes())
    ));
    let mut client = match wait_for_ipc_client(&mut guard, &sock_dir, config.startup_timeout) {
        Ok(c) => c,
        Err(err) => {
            findings.push(AuditFinding::new(
                "RT004",
                AuditSeverity::Defect,
                AuditCategory::Runtime,
                format!("ipc:{appearance}"),
                format!("{} (exe={})", err, exe_path.display()),
            ));
            return SingleRunOutcome {
                window_count: 0,
                inspected_controls: Vec::new(),
                verified_interactions: Vec::new(),
                screenshot_png: None,
                findings,
            };
        }
    };

    thread::sleep(config.settle_delay);

    // 1. Check `window.list`
    let mut window_count = 0usize;
    match send_session_command(&mut client, "window.list", Map::new()) {
        Ok(Json::Array(windows)) => {
            window_count = windows.len();
            if windows.is_empty() {
                findings.push(AuditFinding::new(
                    "RT010",
                    AuditSeverity::Defect,
                    AuditCategory::Runtime,
                    format!("window.list:{appearance}"),
                    "no open windows reported by `window.list`",
                ));
            }
            for win in &windows {
                if let Some(frame) = win.get("frame").and_then(Json::as_object) {
                    let w = frame.get("width").and_then(Json::as_f64).unwrap_or(0.0);
                    let h = frame.get("height").and_then(Json::as_f64).unwrap_or(0.0);
                    if w <= 0.0 || h <= 0.0 {
                        findings.push(AuditFinding::new(
                            "RT011",
                            AuditSeverity::Defect,
                            AuditCategory::Runtime,
                            format!("window.frame:{appearance}"),
                            format!("window reported degenerate frame size ({w}x{h})"),
                        ));
                    }
                }
            }
        }
        Ok(other) => {
            findings.push(AuditFinding::new(
                "RT010",
                AuditSeverity::Defect,
                AuditCategory::Runtime,
                format!("window.list:{appearance}"),
                format!("unexpected `window.list` reply: {other}"),
            ));
        }
        Err(err) => {
            findings.push(AuditFinding::new(
                "RT010",
                AuditSeverity::Defect,
                AuditCategory::Runtime,
                format!("window.list:{appearance}"),
                err,
            ));
        }
    }

    // 2. Check `ui.inspect`
    let mut inspected_controls = Vec::new();
    let mut before_values: std::collections::BTreeMap<String, Option<String>> =
        std::collections::BTreeMap::new();
    match send_session_command(&mut client, "ui.inspect", Map::new()) {
        Ok(Json::Array(controls)) => {
            for ctrl in &controls {
                if let Some(target) = ctrl.get("target").and_then(Json::as_str) {
                    inspected_controls.push(target.to_string());
                    let val = ctrl.get("value").and_then(Json::as_str).map(str::to_string);
                    before_values.insert(target.to_string(), val);
                }
            }
            for expected in &config.expected_controls {
                let matched = inspected_controls
                    .iter()
                    .any(|t| t == expected || t.ends_with(&format!(".{expected}")));
                if !matched {
                    findings.push(AuditFinding::new(
                        "RT012",
                        AuditSeverity::Defect,
                        AuditCategory::Runtime,
                        expected.clone(),
                        format!(
                            "expected interactive control `{expected}` missing from `ui.inspect` ({appearance} run)"
                        ),
                    ));
                }
            }
        }
        Ok(other) => {
            findings.push(AuditFinding::new(
                "RT012",
                AuditSeverity::Defect,
                AuditCategory::Runtime,
                format!("ui.inspect:{appearance}"),
                format!("unexpected `ui.inspect` reply: {other}"),
            ));
        }
        Err(err) => {
            findings.push(AuditFinding::new(
                "RT012",
                AuditSeverity::Defect,
                AuditCategory::Runtime,
                format!("ui.inspect:{appearance}"),
                err,
            ));
        }
    }

    // 3. Execute interactive commands & verify state loop
    let mut verified_interactions = Vec::new();
    if run_interactions {
        for check in &config.interactions {
            let resolved_target = inspected_controls
                .iter()
                .find(|t| *t == &check.target || t.ends_with(&format!(".{}", check.target)))
                .cloned()
                .unwrap_or_else(|| check.target.clone());
            let mut params = check.params.clone();
            params.insert("target".into(), Json::String(resolved_target.clone()));

            match send_session_command(&mut client, &check.command, params) {
                Ok(_) => {
                    if check.expect_value_change {
                        if let Ok(Json::Array(after_controls)) =
                            send_session_command(&mut client, "ui.inspect", Map::new())
                        {
                            let after_val = after_controls.iter().find_map(|c| {
                                (c.get("target").and_then(Json::as_str)
                                    == Some(resolved_target.as_str()))
                                .then(|| c.get("value").and_then(Json::as_str).map(str::to_string))
                            });
                            let before_val = before_values.get(&resolved_target).cloned().flatten();
                            if after_val.flatten() == before_val {
                                findings.push(AuditFinding::new(
                                    "RT015",
                                    AuditSeverity::Defect,
                                    AuditCategory::Runtime,
                                    resolved_target.clone(),
                                    format!(
                                        "command `{}` succeeded on `{}` but `ui.inspect` reported no value change",
                                        check.command, resolved_target
                                    ),
                                ));
                            } else {
                                verified_interactions
                                    .push(format!("{}({})", check.command, resolved_target));
                            }
                        }
                    } else {
                        verified_interactions
                            .push(format!("{}({})", check.command, resolved_target));
                    }
                }
                Err(err) => {
                    findings.push(AuditFinding::new(
                        "RT014",
                        AuditSeverity::Defect,
                        AuditCategory::Runtime,
                        resolved_target,
                        format!("interactive command `{}` failed: {err}", check.command),
                    ));
                }
            }
        }
    }

    // 4. Capture screenshot via `window.screenshot`
    let mut screenshot_png = None;
    match send_session_command(&mut client, "window.screenshot", Map::new()) {
        Ok(Json::Object(obj)) => {
            if let Some(b64) = obj.get("data").and_then(Json::as_str) {
                match decode_base64_png(b64) {
                    Ok(bytes) => screenshot_png = Some(bytes),
                    Err(err) => findings.push(AuditFinding::new(
                        "RT033",
                        AuditSeverity::Defect,
                        AuditCategory::Runtime,
                        format!("screenshot:{appearance}"),
                        err,
                    )),
                }
            } else {
                findings.push(AuditFinding::new(
                    "RT033",
                    AuditSeverity::Defect,
                    AuditCategory::Runtime,
                    format!("screenshot:{appearance}"),
                    "`window.screenshot` returned no `data` field",
                ));
            }
        }
        Ok(other) => {
            findings.push(AuditFinding::new(
                "RT033",
                AuditSeverity::Defect,
                AuditCategory::Runtime,
                format!("screenshot:{appearance}"),
                format!("unexpected `window.screenshot` reply: {other}"),
            ));
        }
        Err(err) => {
            findings.push(AuditFinding::new(
                "RT033",
                AuditSeverity::Defect,
                AuditCategory::Runtime,
                format!("screenshot:{appearance}"),
                err,
            ));
        }
    }

    // 5. Inspect `BERN_LAYOUT_DUMP` if emitted by the runtime
    if dump_path.exists()
        && let Ok(raw_dump) = std::fs::read_to_string(&dump_path)
    {
        findings.extend(inspect_layout_dump(&raw_dump));
    }

    drop(guard);

    SingleRunOutcome {
        window_count,
        inspected_controls,
        verified_interactions,
        screenshot_png,
        findings,
    }
}

fn wait_for_ipc_client(
    guard: &mut ChildGuard,
    sock_dir: &Path,
    timeout: Duration,
) -> Result<Client, String> {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if let Ok(Some(status)) = guard.try_wait() {
            return Err(format!(
                "probe process exited prematurely with status {status} before opening IPC socket"
            ));
        }
        if let Ok(entries) = std::fs::read_dir(sock_dir) {
            for entry in entries.filter_map(Result::ok) {
                let path = entry.path();
                if path.extension().is_some_and(|e| e == "sock")
                    && let Ok(client) = Client::connect_path(&path, "cli", None)
                {
                    return Ok(client);
                }
            }
        }
        thread::sleep(Duration::from_millis(50));
    }
    Err(format!(
        "timed out after {:?} waiting for IPC socket under `{}`",
        timeout,
        sock_dir.display()
    ))
}

fn send_session_command(
    client: &mut Client,
    command: &str,
    params: Map<String, Json>,
) -> Result<Json, String> {
    let reply = client
        .request(|request_id| ClientMessage::SessionCommand {
            request_id,
            session_id: None,
            command: command.to_string(),
            params,
        })
        .map_err(|err| format!("IPC transport error for `{command}`: {err}"))?;

    match reply {
        ServerMessage::Result {
            ok: true, result, ..
        } => Ok(result.unwrap_or(Json::Null)),
        ServerMessage::Result {
            ok: false, error, ..
        } => Err(format!(
            "session command `{command}` returned error: {:?}",
            error
        )),
        ServerMessage::Error { error, .. } => {
            Err(format!("IPC protocol error for `{command}`: {error}"))
        }
        other => Err(format!("unexpected IPC reply for `{command}`: {other:?}")),
    }
}

fn make_short_ipc_dir(tag: &str) -> PathBuf {
    #[cfg(unix)]
    {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQ: AtomicU64 = AtomicU64::new(1);
        let short_tag: String = tag.chars().take(1).collect();
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        // macOS limits Unix domain socket paths (`sun_path`) to 104 bytes; keep
        // the IPC base directory short under `/tmp` rather than long `$TMPDIR`.
        let dir =
            PathBuf::from("/tmp").join(format!("ba-{short_tag}-{}-{seq}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        dir
    }
    #[cfg(not(unix))]
    {
        make_temp_dir(&format!("ba-{tag}"))
    }
}

fn find_named_executable(dir: &Path) -> Option<PathBuf> {
    for name in [
        "audit-probe",
        "audit-probe.exe",
        "audit_probe-ui",
        "audit_probe-ui.exe",
        "audit-probe-ui",
        "audit-probe-ui.exe",
    ] {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn find_built_executable(dir: &Path) -> Option<PathBuf> {
    // Prefer macOS `.app/Contents/MacOS/<bin>` bundles over CLI helpers in `bin/`.
    if let Ok(entries) = std::fs::read_dir(dir) {
        let mut dirs: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        for path in &dirs {
            if path.extension().and_then(|e| e.to_str()) == Some("app") {
                let macos_dir = path.join("Contents/MacOS");
                if let Some(found) = find_named_executable(&macos_dir) {
                    return Some(found);
                }
            }
        }
        if let Some(found) = find_named_executable(dir) {
            return Some(found);
        }
        for path in dirs {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if matches!(
                name,
                "build" | "deps" | "incremental" | ".fingerprint" | "bin" | "Helpers" | "tools"
            ) {
                continue;
            }
            if let Some(found) = find_built_executable(&path) {
                return Some(found);
            }
        }
    } else if let Some(found) = find_named_executable(dir) {
        return Some(found);
    }
    None
}

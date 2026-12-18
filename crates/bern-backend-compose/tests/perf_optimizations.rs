//! Verification tests for Compose sub-4ms responsiveness and low-memory
//! optimizations: Compose compiler stability, deferred animation reads,
//! bounded LRU keep-alive pages with hidden isolation, virtualized list slot
//! reuse + time-slicing + `contentType`, 1x hardware-backed image decoding +
//! `onTrimMemory`, SVG `ImageBitmap` reuse, and focused baseline/startup
//! profiles.

use bern_backend_compose::{ComposeAndroid, ComposeWearos};
use bern_target_api::{BuildContext, Framework, Target, TargetConfig};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn compile(example: &str) -> (bern_compiler::Config, bern_compiler::Compiled) {
    let root = workspace();
    let config =
        bern_compiler::config::load(&root.join("examples").join(example).join("Bern.toml"))
            .unwrap();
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

fn android(config: &bern_compiler::Config) -> TargetConfig {
    config
        .targets
        .iter()
        .find(|target| target.platform == "android")
        .expect("an android target")
        .clone()
}

fn context(config: &bern_compiler::Config, compiled: &bern_compiler::Compiled) -> BuildContext {
    let root = workspace();
    BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/compose-perf"),
        target: android(config),
        protocol_package: config.protocol_package.name.clone(),
        protocol_path: config.protocol_package.dir.clone(),
        protocol_module: compiled.protocol_module.clone(),
        engine_package: config.engine_package.name.clone(),
        engine_path: config.engine_package.dir.clone(),
        engine_type: config.engine_type.clone(),
        modules: Vec::new(),
        framework: Framework::Path(root.join("crates")),
        release: false,
    }
}

fn file<'a>(files: &'a [bern_target_api::GeneratedFile], suffix: &str) -> &'a str {
    let file = files
        .iter()
        .find(|file| file.path.to_string_lossy().ends_with(suffix))
        .unwrap_or_else(|| panic!("no generated `{suffix}`"));
    std::str::from_utf8(&file.contents).unwrap()
}

#[test]
fn compose_stability_annotations_and_compiler_config_are_generated() {
    let (config, compiled) = compile("framework-names");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();

    let gradle = file(&files, "app/build.gradle.kts");
    assert!(
        gradle.contains("composeCompiler {"),
        "missing composeCompiler block:\n{gradle}"
    );
    assert!(
        gradle.contains("stabilityConfigurationFiles.add(layout.projectDirectory.file(\"compose_stability.conf\"))"),
        "missing stabilityConfigurationFiles wiring:\n{gradle}"
    );

    let stability = file(&files, "app/compose_stability.conf");
    for entry in [
        "kotlin.collections.List",
        "kotlin.collections.Set",
        "kotlin.collections.Map",
        "java.util.List",
        "java.util.Set",
        "java.util.Map",
    ] {
        assert!(
            stability.contains(entry),
            "compose_stability.conf missing `{entry}`:\n{stability}"
        );
    }

    let kotlin = file(&files, "dev/bern/names/BernGenerated.kt");
    for expected in [
        "import androidx.compose.runtime.Immutable",
        "import androidx.compose.runtime.Stable",
        "@Immutable\nenum class App_Layout : BernLabeled {",
        "@Immutable\nsealed class App_Content {",
        "@androidx.compose.runtime.Immutable\n    data class Text(val text: App_Text) : App_Content()",
        "@androidx.compose.runtime.Immutable\n    data object Empty : App_Content()",
        "@Immutable\ndata class App_Text(val id: Long, val content: String, val size: Double) {",
        "@Stable\nobject BernEngine {",
        "@Stable\nclass App_Draft : BernSessionState(0) {",
    ] {
        assert!(
            kotlin.contains(expected),
            "BernGenerated.kt missing stability annotation `{expected}`"
        );
    }
}

#[test]
fn deferred_animation_reads_and_lazy_slot_reuse_are_emitted_in_runtime() {
    let (config, compiled) = compile("showcase");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();

    let features = file(&files, "dev/bern/runtime/BernFeatures.kt");
    // 1. Deferred animation reads for shadow, opacity, lengths, scrollRoom, rail.
    for expected in [
        "fun bernLengthState(value: Dp, motion: BernMotion): State<Dp>",
        "fun bernFloatState(value: Float, motion: BernMotion): State<Float>",
        "fun Modifier.bernAnimatedWidth(width: State<Dp>): Modifier",
        "fun Modifier.bernAnimatedHeight(height: State<Dp>): Modifier",
        "fun Modifier.bernAnimatedOffset(x: State<Dp>, y: State<Dp>): Modifier",
        "shadowElevation = elevation * density",
        "val shownState = animateFloatAsState(if (scrolled) 1f else 0f, tween(200), label = \"protection\")",
        "val shown = shownState.value",
        "class BernRailSpot(",
        "private fun bernFractionState(value: Double, motion: BernMotion?): State<Float>",
    ] {
        assert!(
            features.contains(expected),
            "BernFeatures.kt missing deferred animation read `{expected}`"
        );
    }
    assert!(
        !features.contains("return shadow(elevation, shape"),
        "bernShadow should defer elevation reads into graphicsLayer instead of composition-time shadow()"
    );

    // 2. Virtualized list slot reuse policy, tightened prefetch [-0.15, +1.10], and first-frame budget.
    for expected in [
        "internal class BernSlotReusePolicy(",
        "SubcomposeSlotReusePolicy",
        "SubcomposeLayoutState(",
        "val leadingBuffer = 0.15f",
        "val trailingBuffer = 0.10f",
        "val initialBatch = if (constrained) 6 else 8",
        "val initialBatch = if (constrained) 4 else 6",
        "!pageVisible -> 0 to 0",
        "withFrameNanos { }",
    ] {
        assert!(
            features.contains(expected),
            "BernFeatures.kt missing lazy list optimization `{expected}`"
        );
    }

    let scene = file(&files, "dev/bern/runtime/BernScene.kt");
    for expected in [
        "private fun bernBleedSideState(target: Dp, motion: BernMotion?): State<Dp>",
        "val left = leftState.value.coerceAtLeast(0.dp)",
        "val widths = FloatArray(n)",
        "if (!LocalBernPageVisible.current) return",
    ] {
        assert!(
            scene.contains(expected),
            "BernScene.kt missing deferred read or hidden isolation `{expected}`"
        );
    }

    let views = file(&files, "dev/bern/runtime/BernViews.kt");
    for expected in [
        "val widthState = if (reduce)",
        "val w = widthState.value.roundToPx()",
        "fun bernSkeletonAlphaState(baseOpacity: Float, pulse: Boolean): State<Float>",
        ".drawBehind { drawRect(baseColor.copy(alpha = alphaState.value)) }",
        ".drawBehind { drawRect(backingState.value) }",
        "fun <K> BernKeepAlivePages(",
        "rememberSaveableStateHolder()",
        "LocalBernPageVisible provides visible",
        ".focusProperties { canFocus = false }",
    ] {
        assert!(
            views.contains(expected),
            "BernViews.kt missing deferred read or KeepAlive `{expected}`"
        );
    }
}

#[test]
fn image_pipeline_uses_1x_hardware_decode_safe_mean_and_trim_memory() {
    let (config, compiled) = compile("showcase");
    let files = ComposeAndroid
        .generate(&compiled.app, &context(&config, &compiled))
        .unwrap();

    let features = file(&files, "dev/bern/runtime/BernFeatures.kt");
    for expected in [
        "private const val KEPT_DEFAULT_LIMIT = 16 shl 20",
        "private const val RAW_CACHE_LIMIT = 4 shl 20",
        "private const val MAX_DECODE_SIDE = 1920",
        "fun trimMemory(level: Int)",
        "TRIM_MEMORY_UI_HIDDEN",
        "private fun isHardware(bitmap: Bitmap): Boolean =",
        "Bitmap.Config.HARDWARE",
        "ImageDecoder.ALLOCATOR_HARDWARE",
        "allowHardware = false",
        "multiplier: Int = 1",
        "private fun cappedTarget(width: Int, height: Int, target: Pair<Int, Int>?): Pair<Int, Int>?",
        "if (!isHardware(bitmap)) bitmap.prepareToDraw()",
        "if (!pageVisible) {",
    ] {
        assert!(
            features.contains(expected),
            "BernFeatures.kt missing image memory optimization `{expected}`"
        );
    }

    let runtime = file(&files, "dev/bern/runtime/BernRuntime.kt");
    for expected in [
        "val LocalBernPageVisible = compositionLocalOf { true }",
        "registerComponentCallbacks(",
        "fun onTrimMemory(level: Int)",
        "BernPictures.trimMemory(level)",
    ] {
        assert!(
            runtime.contains(expected),
            "BernRuntime.kt missing trim/visibility hook `{expected}`"
        );
    }

    let generated = file(&files, "BernGenerated.kt");
    assert!(
        generated.contains("override fun onTrimMemory(level: Int)"),
        "MainActivity missing onTrimMemory hook"
    );
    assert!(
        generated.contains(
            "BernHost.onTrimMemory(android.content.ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN)"
        ),
        "MainActivity missing onStop UI_HIDDEN trim hook"
    );
}

#[test]
fn keep_alive_pages_and_lazy_column_content_type_are_generated() {
    let (showcase_cfg, showcase) = compile("showcase");
    let showcase_files = ComposeAndroid
        .generate(&showcase.app, &context(&showcase_cfg, &showcase))
        .unwrap();
    let showcase_kt = file(&showcase_files, "BernGenerated.kt");
    assert!(
        showcase_kt.contains("BernKeepAlivePages(activeKey ="),
        "expected BernKeepAlivePages in generated navigation"
    );

    let (gallery_cfg, gallery) = compile("gallery");
    let gallery_files = ComposeAndroid
        .generate(&gallery.app, &context(&gallery_cfg, &gallery))
        .unwrap();
    let gallery_kt = file(&gallery_files, "BernGenerated.kt");
    assert!(
        gallery_kt.contains("contentType = { _ -> \"bern_table_row\" }"),
        "expected LazyColumn contentType in generated Table"
    );

    let media = file(&showcase_files, "dev/bern/runtime/BernMedia.kt");
    assert!(
        media.contains("val pageVisible = LocalBernPageVisible.current"),
        "BernVideo should observe LocalBernPageVisible to detach surfaces when hidden"
    );
    assert!(
        media.contains("if (pageVisible && state != null && window.id.isNotEmpty())"),
        "BernVideoSurface should detach when KeepAlive page is hidden"
    );
}

#[test]
fn heterogeneous_list_content_type_and_transition_branch_opt_out() {
    use bern_ir::{
        Binding, Element, Expr, ExprKind, MatchArm, MatchNode, Node, Prop, SourceLocation, Template,
    };
    use bern_protocol::{EnumDef, FieldDef, RecordDef, Type, Value, VariantDef};

    let (_, mut compiled) = compile("showcase");
    let app = &mut compiled.app;
    app.types.enums.push(EnumDef {
        name: "RowKind".into(),
        variants: vec![
            VariantDef {
                name: "Header".into(),
                fields: vec![],
                label: None,
            },
            VariantDef {
                name: "Item".into(),
                fields: vec![],
                label: None,
            },
        ],
    });
    app.types.records.push(RecordDef {
        name: "FeedRow".into(),
        fields: vec![
            FieldDef {
                name: "id".into(),
                ty: Type::Int,
                doc: String::new(),
                content: false,
            },
            FieldDef {
                name: "kind".into(),
                ty: Type::Enum {
                    name: "RowKind".into(),
                },
                doc: String::new(),
                content: false,
            },
        ],
    });
    let loc = || SourceLocation {
        file: "perf_test.rs".into(),
        line: 1,
        column: 1,
    };
    let rows_list = Node::Element(Element {
        kind: "List".into(),
        id: None,
        path: "perf.list".into(),
        props: std::collections::BTreeMap::from([
            (
                "items".into(),
                Prop::Expr {
                    expr: Expr {
                        ty: Type::List {
                            inner: Box::new(Type::Record {
                                name: "FeedRow".into(),
                            }),
                        },
                        kind: ExprKind::Literal {
                            value: Value::List(vec![]),
                        },
                    },
                },
            ),
            (
                "key".into(),
                Prop::Key {
                    name: "id".into(),
                    field: 0,
                },
            ),
        ]),
        template: Some(Template {
            var: "row".into(),
            ty: Type::Record {
                name: "FeedRow".into(),
            },
        }),
        action: None,
        children: vec![Node::Match(MatchNode {
            value: Expr {
                ty: Type::Enum {
                    name: "RowKind".into(),
                },
                kind: ExprKind::Binding {
                    binding: Binding::Local {
                        name: "row".into(),
                        path: vec![1],
                        root: Type::Record {
                            name: "FeedRow".into(),
                        },
                    },
                },
            },
            enum_name: "RowKind".into(),
            arms: vec![
                MatchArm {
                    variant: Some(0),
                    bindings: vec![],
                    body: vec![],
                },
                MatchArm {
                    variant: Some(1),
                    bindings: vec![],
                    body: vec![],
                },
            ],
        })],
        skeleton: None,
        source: loc(),
    });
    app.windows.windows[0].content = rows_list;
    let generated = bern_backend_compose::Generator::new(app).generate("dev.bern.probe", 0);
    assert!(
        generated.contains("contentType = { row -> (row.kind).bernName }"),
        "expected heterogeneous List contentType from top-level Match:\n{generated}"
    );

    // Verify that adding an explicit `appear` transition to a Tabs branch opts
    // that container out of BernKeepAlivePages to preserve transition semantics.
    let (_, mut with_transition) = compile("showcase");
    fn mark_first_tab_appear(node: &mut Node) -> bool {
        match node {
            Node::Element(el) if el.kind == "Tab" => {
                if let Some(Node::Element(first)) = el.children.first_mut() {
                    first.props.insert(
                        "appear".into(),
                        Prop::Keyword {
                            value: "fade".into(),
                        },
                    );
                    return true;
                }
                false
            }
            Node::Element(el) => el.children.iter_mut().any(mark_first_tab_appear),
            Node::If(branch) => {
                branch
                    .branches
                    .iter_mut()
                    .any(|(_, b)| b.iter_mut().any(mark_first_tab_appear))
                    || branch.otherwise.iter_mut().any(mark_first_tab_appear)
            }
            Node::IfLet(branch) => {
                branch.then.iter_mut().any(mark_first_tab_appear)
                    || branch.otherwise.iter_mut().any(mark_first_tab_appear)
            }
            Node::Match(choice) => choice
                .arms
                .iter_mut()
                .any(|arm| arm.body.iter_mut().any(mark_first_tab_appear)),
            Node::Component(_) => false,
        }
    }
    let marked = with_transition
        .app
        .components
        .iter_mut()
        .any(|c| mark_first_tab_appear(&mut c.body))
        || with_transition
            .app
            .windows
            .windows
            .iter_mut()
            .any(|w| mark_first_tab_appear(&mut w.content));
    assert!(marked, "expected at least one Tab in showcase");
    let before_count = bern_backend_compose::Generator::new(&compile("showcase").1.app)
        .generate("dev.bern.probe", 0)
        .matches("BernKeepAlivePages(")
        .count();
    let after_count = bern_backend_compose::Generator::new(&with_transition.app)
        .generate("dev.bern.probe", 0)
        .matches("BernKeepAlivePages(")
        .count();
    assert!(
        after_count < before_count,
        "Tabs with appear transition must opt out of BernKeepAlivePages (before={before_count}, after={after_count})"
    );
}

#[test]
fn wear_os_runtime_stays_compatible_with_keep_alive_and_stability() {
    let (config, compiled) = compile("hello");
    let mut ctx = context(&config, &compiled);
    ctx.target.platform = "wearos".into();
    let files = ComposeWearos.generate(&compiled.app, &ctx).unwrap();

    let runtime = file(&files, "dev/bern/runtime/BernRuntime.kt");
    assert!(runtime.contains("val LocalBernPageVisible = compositionLocalOf { true }"));
    assert!(runtime.contains("fun onTrimMemory(level: Int)"));

    let views = file(&files, "dev/bern/runtime/BernViews.kt");
    assert!(views.contains("fun <K> BernKeepAlivePages("));
    assert!(!views.contains("androidx.compose.material3"));

    let features = file(&files, "dev/bern/runtime/BernFeatures.kt");
    assert!(features.contains("internal class BernSlotReusePolicy("));
    assert!(!features.contains("androidx.compose.material3"));

    let gradle = file(&files, "app/build.gradle.kts");
    assert!(gradle.contains("compose_stability.conf"));
    let _ = file(&files, "app/compose_stability.conf");
    let _ = file(&files, "app/src/main/startup-prof.txt");
}

#[test]
fn svg_template_reuses_image_bitmap_and_pauses_when_hidden() {
    let svg = include_str!("../templates/BernSvg.kt");
    assert!(svg.contains("var imageBitmap: ImageBitmap? = null"));
    assert!(svg.contains("holder.imageBitmap = bmp.asImageBitmap()"));
    assert!(svg.contains("val pageVisible = LocalBernPageVisible.current"));
    assert!(svg.contains("val img = holder.imageBitmap"));
    assert!(
        !svg.contains("image = bmp.asImageBitmap()"),
        "BernSvg Canvas must not allocate asImageBitmap() per frame"
    );
}

//! Regression and contract tests for Qt 6 backend sub-4ms interaction latency
//! and low-memory optimizations.

use bern_backend_qt::QtLinux;
use bern_target_api::{BuildContext, Framework, Target, TargetConfig};
use std::path::{Path, PathBuf};

fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap()
}

fn generate_showcase() -> Vec<bern_target_api::GeneratedFile> {
    let root = workspace();
    let manifest = root.join("examples/showcase/Bern.toml");
    let config = bern_compiler::config::load(&manifest).unwrap();
    let compiled = bern_compiler::compile(&config).unwrap();
    let target = TargetConfig {
        name: "linux-qt".into(),
        platform: "linux".into(),
        ui: Some("qt".into()),
        channels: vec!["ipc".into()],
        ..TargetConfig::default()
    };
    let context = BuildContext {
        project_dir: config.dir.clone(),
        workspace_dir: root.clone(),
        output_dir: root.join("target/bern-test/qt-perf-showcase"),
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
    QtLinux.generate(&compiled.app, &context).unwrap()
}

fn find_text<'a>(files: &'a [bern_target_api::GeneratedFile], path: &str) -> &'a str {
    let file = files
        .iter()
        .find(|f| f.path == Path::new(path))
        .unwrap_or_else(|| panic!("missing generated file `{path}`"));
    std::str::from_utf8(&file.contents).unwrap()
}

#[test]
fn picture_pipeline_wires_bern_pictures_background_decode_and_cancel() {
    let files = generate_showcase();
    let pictures = find_text(&files, "app/runtime/bern_pictures.h");
    let core = find_text(&files, "app/runtime/bern_qt_core.cpp");
    let controls = find_text(&files, "app/runtime/bern_qt_controls.cpp");
    let windows = find_text(&files, "app/runtime/bern_qt_windows.cpp");

    for expected in [
        "kMaxConcurrentRequests = 4",
        "kMaxMemoryCacheBytes = 512u << 10",
        "kIdleMemoryCacheBytes = 0",
        "kMaxDecodedCacheBytes = 4u << 20",
        "kIdleDecodedCacheBytes = 1u << 20",
        "kMaxDecodeSidePx = 1920",
        "kMaxDiskCacheBytes = 256ull << 20",
        "reader.setScaledSize(",
        "inline void Cancel(",
        "inline void TrimCaches(",
    ] {
        assert!(
            pictures.contains(expected),
            "bern_pictures.h missing `{expected}`"
        );
    }

    for expected in [
        "bern::pictures::FetchAsync(",
        "bern::pictures::DecodeImage(",
        "bern::pictures::DecodedFind(",
        "bern::pictures::DecodedKeep(",
        "bern::pictures::Cancel(m_waiter)",
        "void cancel() override",
        "QThreadPool::globalInstance()->start(",
        "FindThemeIconFileOnDisk(",
    ] {
        assert!(
            core.contains(expected),
            "bern_qt_core.cpp missing `{expected}`"
        );
    }
    assert!(
        !core.contains("m_nam(new QNetworkAccessManager())"),
        "BernImageProvider must not bypass bern_pictures.h with a private QNetworkAccessManager"
    );

    for expected in [
        "weakImg->setProperty(\"sourceSize\", nextSize)",
        "bern::pictures::kMaxDecodeSidePx",
        "imgState->trimTimer->start(180)",
        "weakImg->setProperty(\"source\", QString())",
    ] {
        assert!(
            controls.contains(expected),
            "bern_qt_controls.cpp missing `{expected}`"
        );
    }

    assert!(
        windows.contains("bern::pictures::SetBundleId("),
        "Run() must configure bern::pictures bundle id for disk cache"
    );
}

#[test]
fn lazy_containers_and_table_virtualize_with_deferred_dispose_and_silence() {
    let files = generate_showcase();
    let base_h = find_text(&files, "app/runtime/bern_base.h");
    let base_cpp = find_text(&files, "app/runtime/bern_base.cpp");
    let core = find_text(&files, "app/runtime/bern_qt_core.cpp");
    let layout = find_text(&files, "app/runtime/bern_qt_layout.cpp");
    let controls = find_text(&files, "app/runtime/bern_qt_controls.cpp");

    assert!(base_h.contains("void Silence();"));
    assert!(base_h.contains("bool DisposeSome(size_t batch);"));
    assert!(base_h.contains("void OnImmediateCleanup("));
    assert!(base_cpp.contains("void Scope::Silence()"));
    assert!(base_cpp.contains("bool Scope::DisposeSome(size_t batch)"));

    for expected in [
        "namespace DeferredDispose",
        "front.scope->DisposeSome(",
        "void Enqueue(",
        "void FlushAll()",
        "MemoryTrim::ScheduleIdleTrim(250)",
    ] {
        assert!(
            core.contains(expected),
            "bern_qt_core.cpp missing `{expected}`"
        );
    }

    for expected in [
        "kVirtualBufferBefore = 0.15",
        "kVirtualBufferAfter = 1.10",
        "kMaxFirstFrameVirtualItems = 8",
        "kVirtualFrameBudgetMs = 1.2",
        "WatchScrollViewport(",
        "struct RowVirtState",
        "struct GridVirtState",
        "DeferredDispose::Enqueue(",
    ] {
        assert!(
            layout.contains(expected),
            "bern_qt_layout.cpp missing `{expected}`"
        );
    }

    for expected in [
        "struct RowDelegate",
        "struct TableVirtState",
        "st->freePool",
        "kMaxFreeTableRows = 12",
        "WatchScrollViewport(sc.scroll",
        "DeferredDispose::Enqueue(",
    ] {
        assert!(
            controls.contains(expected),
            "bern_qt_controls.cpp missing `{expected}`"
        );
    }
}

#[test]
fn canvas_svg_video_and_surface_use_scene_graph_update_paint_node() {
    let files = generate_showcase();
    let qt_h = find_text(&files, "app/runtime/bern_qt.h");
    let drawing = find_text(&files, "app/runtime/bern_qt_drawing.cpp");

    for expected in [
        "class BernSurfaceItem : public QQuickItem",
        "class BernCanvasItem : public QQuickItem",
        "class BernSvgItem : public QQuickItem",
        "class BernVideoItem : public QQuickItem",
        "QSGNode* updatePaintNode(QSGNode* oldNode, UpdatePaintNodeData* data) override;",
    ] {
        assert!(qt_h.contains(expected), "bern_qt.h missing `{expected}`");
    }
    assert!(!qt_h.contains("class BernCanvasItem : public QQuickPaintedItem"));
    assert!(!qt_h.contains("class BernSvgItem : public QQuickPaintedItem"));
    assert!(!qt_h.contains("class BernVideoItem : public QQuickPaintedItem"));

    for expected in [
        "QSGSimpleRectNode",
        "QSGGeometryNode",
        "QSGVertexColorMaterial",
        "QSGSimpleTextureNode",
        "QSGClipNode",
        "BernSvgItem::UpdateTimerState()",
        "BernSvgItem::SetPageShown(bool shown)",
        "FastExtractVideoFrame(",
        "kMaxAverageImageColorEntries = 256",
    ] {
        assert!(
            drawing.contains(expected),
            "bern_qt_drawing.cpp missing `{expected}`"
        );
    }
}

#[test]
fn qml_aot_component_pool_bridge_batching_and_fill_cache_are_enabled() {
    let files = generate_showcase();
    let cmake = find_text(&files, "app/CMakeLists.txt");
    let qt_h = find_text(&files, "app/runtime/bern_qt.h");
    let core = find_text(&files, "app/runtime/bern_qt_core.cpp");
    let layout = find_text(&files, "app/runtime/bern_qt_layout.cpp");
    let controls = find_text(&files, "app/runtime/bern_qt_controls.cpp");

    for expected in [
        "find_package(Qt6 QUIET COMPONENTS QuickCompiler)",
        "if(COMMAND qt_add_qml_module)",
        "QT_RESOURCE_ALIAS",
        "URI Bern",
        "RESOURCE_PREFIX \"/\"",
        "BERN_WITH_QML_AOT=1",
        "qml/bern_qml.qrc",
    ] {
        assert!(
            cmake.contains(expected),
            "CMakeLists.txt missing `{expected}`"
        );
    }

    for expected in [
        "GetOrCompileQmlComponent(",
        "GetOrCompileQmlSource(",
        "HashQmlKey(",
        "void QmlNativeBridge::BeginPropsBatch()",
        "void QmlNativeBridge::EndPropsBatch()",
    ] {
        assert!(
            core.contains(expected),
            "bern_qt_core.cpp missing `{expected}`"
        );
    }

    for expected in [
        "void BernBoxItem::InvalidateFillCache()",
        "bool BernBoxItem::CachedFillsWidth() const",
        "bool BernBoxItem::CachedFillsHeight() const",
        "weakBridge->BeginPropsBatch();",
        "weakBridge->EndPropsBatch();",
        "GetOrCompileQmlSource(sharedHost->url)",
        "new BernSurfaceItem(",
    ] {
        assert!(
            layout.contains(expected),
            "bern_qt_layout.cpp missing `{expected}`"
        );
    }

    assert!(controls.contains("auto* rect = new BernSurfaceItem();"));
    assert!(controls.contains("auto* pill = new BernSurfaceItem();"));
    assert!(qt_h.contains("void BeginPropsBatch();"));
    assert!(qt_h.contains("void EndPropsBatch();"));
}

#[test]
fn keep_alive_lru_aux_window_reuse_value_32b_and_idle_memory_trim() {
    let files = generate_showcase();
    let base_h = find_text(&files, "app/runtime/bern_base.h");
    let core = find_text(&files, "app/runtime/bern_qt_core.cpp");
    let layout = find_text(&files, "app/runtime/bern_qt_layout.cpp");
    let windows = find_text(&files, "app/runtime/bern_qt_windows.cpp");

    assert!(
        base_h.contains("static_assert(sizeof(Value) <= 32"),
        "bern_base.h must enforce 32-byte bern::Value layout"
    );

    for expected in [
        "kMaxKeepAliveMatchPages = 2",
        "kMaxKeepAliveTabPages = 3",
        "IsolateSubtreeVisibility(",
    ] {
        assert!(
            layout.contains(expected),
            "bern_qt_layout.cpp missing `{expected}`"
        );
    }

    for expected in [
        "parkedPool",
        "IsReusableAuxiliary(",
        "kAuxSurfaceTrimMs = 300",
        "releaseResources()",
        "DestroyParkedPool()",
        "DeferredDispose::FlushAll()",
        "MemoryTrim::ScheduleIdleTrim(250)",
    ] {
        assert!(
            windows.contains(expected),
            "bern_qt_windows.cpp missing `{expected}`"
        );
    }

    for expected in [
        "trimComponentCache()",
        "QPixmapCache::clear()",
        "bern::pictures::TrimCaches(",
        "TrimAverageImageColorCache(",
        "TrimIconImageCache(",
    ] {
        assert!(
            core.contains(expected),
            "bern_qt_core.cpp missing `{expected}`"
        );
    }
}

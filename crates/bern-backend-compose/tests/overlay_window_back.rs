//! Overlay-hosted Android utility windows must provide a ViewTree back dispatcher
//! owner so Compose `BackHandler` calls inside `BernWindowRoot` and shortcuts work
//! outside a `ComponentActivity`.

const RUNTIME: &str = include_str!("../templates/BernRuntime.kt");

fn overlay_windows_block(source: &str) -> &str {
    let start = source.find("internal object BernOverlayWindows {").unwrap();
    let tail = &source[start..];
    let end = tail.find("// @bern:wear-skip-end").unwrap();
    &tail[..end]
}

#[test]
fn overlay_window_provides_back_dispatcher_owner_and_system_back_bridge() {
    for import_line in [
        "import androidx.activity.OnBackPressedDispatcher",
        "import androidx.activity.OnBackPressedDispatcherOwner",
        "import androidx.activity.setViewTreeOnBackPressedDispatcherOwner",
    ] {
        assert!(
            RUNTIME.contains(import_line),
            "missing import {import_line}"
        );
    }

    let overlay = overlay_windows_block(RUNTIME);
    for expected in [
        "OnBackPressedDispatcherOwner",
        "override val onBackPressedDispatcher: OnBackPressedDispatcher",
        "OnBackPressedDispatcher { BernHost.close(kind.id, key) }",
        "host.setViewTreeLifecycleOwner(entry)",
        "host.setViewTreeViewModelStoreOwner(entry)",
        "host.setViewTreeSavedStateRegistryOwner(entry)",
        "host.setViewTreeOnBackPressedDispatcherOwner(entry)",
        "v.findOnBackInvokedDispatcher()?.let { backDispatcher.setOnBackInvokedDispatcher(it) }",
        "event.keyCode == android.view.KeyEvent.KEYCODE_BACK",
        "backDispatcher.onBackPressed()",
        "BackHandler(enabled = true) { BernHost.close(kind.id, key) }",
    ] {
        assert!(overlay.contains(expected), "missing {expected}");
    }

    assert!(
        overlay.find("open[slot] = entry").unwrap()
            < overlay.find("manager.addView(host, lp)").unwrap(),
        "overlay slot must be registered before addView triggers initial composition"
    );
    assert!(
        RUNTIME
            .contains("val onTop = top == context.slot || BernOverlayWindows.isOpen(context.slot)"),
        "BernWindowRoot must treat open overlay windows as top-level for BackHandler"
    );
}

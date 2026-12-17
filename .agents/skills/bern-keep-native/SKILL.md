---
name: bern-keep-native
description: Native-control and NativeView boundary rules for Bern. Load whenever modifying Bern backends, templates, window chrome, navigation containers, or controls, and whenever considering NativeView while building or fixing an application on Bern.
---

# Bern Native Controls & `NativeView` Boundaries

Bern is a multi-backend native UI framework, not a private wrapper for one application. Every backend must default to platform-native containers and system controls, and `NativeView` must remain a narrow boundary for genuine native surfaces rather than a default escape hatch for missing general UI capabilities.

## Four Hard Rules

1. **Never hardcode single-app assumptions into Bern**
   - Do not bake app-specific dimensions, fixed bar heights, or page-structure assumptions (such as assuming every detail view renders a toolbar) into shared templates or general properties like `chrome: unified`.
   - Bern provides cross-platform primitives and window properties; app-specific layouts belong in application code composed from Bern primitives.

2. **Never replace native system containers or controls with custom-drawn views**
   - Always use platform-native navigation containers, toolbars, and window controls (`SwiftUI.NavigationSplitView`, `NSToolbar`, `.sidebarToggle`, WinUI 3 controls, GTK 4 / libadwaita, Qt 6 Quick / QML & KDE Breeze, Jetpack Compose, GPUI, and native Web primitives).
   - Never strip `window.toolbar`, rebuild `NavigationSplitView` out of `HStack`, custom-draw sidebar toggle buttons, or mutate private system view frames (such as `NSThemeFrame`) to work around styling quirks.

3. **Fix native container issues at the native layer—or discuss trade-offs first**
   - Diagnose transparent title bars, scroll-edge effects, fullscreen safe areas, and overlay visibility inside native window/toolbar lifecycles and modifiers.
   - If a platform container imposes a genuine limitation that cannot be solved cleanly in the native layer, report concrete evidence and discuss trade-offs with the user before shipping any fallback or workaround.

4. **Do not abuse `NativeView` as a shortcut around general UI capabilities**
   - Reserve `NativeView` for features that genuinely require direct application-level control over native handles, rendering/media pipelines, or external platform SDKs (such as a video playback surface, Metal / WGPU / OpenGL / Vulkan canvas, map or WebView, third-party native SDK widget, or platform-unique control with no cross-app abstraction).
   - **Promote reusable UI capabilities into Bern instead**: typography, streaming text transitions, translucent/blur chrome, scroll/focus behaviors, layout modifiers, and standard control options belong in Bern IR and all seven backends (`swiftui`, `winui3`, `gtk`, `qt`, `gpui`, `compose`, `web`).
   - Before writing any `NativeView`, ask: *"Does this genuinely require app-level control over a native surface or SDK, or is it a general UI primitive Bern itself should expose?"* If it is the latter, implement it natively in Bern across all seven backends instead of patching one or two platforms per app and abandoning the rest on `Fallback`. See [`Docs/Topics/Native-Views.md`](../../../Docs/Topics/Native-Views.md#when-to-use-nativeview).

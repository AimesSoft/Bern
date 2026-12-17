**English** · [简体中文](zh-CN/Compare.md)

# Framework Comparison

<p align="center">
<a href="https://github.com/zed-industries/zed/tree/main/crates/gpui"><img alt="GPUI" src="https://img.shields.io/badge/GPUI-084CCF?style=for-the-badge&logo=zedindustries&logoColor=white"></a>
<a href="https://dioxuslabs.com"><img alt="Dioxus" src="https://img.shields.io/badge/Dioxus-4A5568?style=for-the-badge"></a>
<a href="https://flutter.dev"><img alt="Flutter" src="https://img.shields.io/badge/Flutter-02569B?style=for-the-badge&logo=flutter&logoColor=white"></a>
<a href="https://reactnative.dev"><img alt="React Native" src="https://img.shields.io/badge/React%20Native-20232A?style=for-the-badge&logo=react&logoColor=61DAFB"></a>
<a href="https://uniapp.dcloud.net.cn"><img alt="uni-app" src="https://img.shields.io/badge/uni--app-4A5568?style=for-the-badge"></a>
<br>
<a href="https://nsh.dev"><img alt="NSH" src="https://img.shields.io/badge/NSH-0D9488?style=for-the-badge"></a>
<a href="https://exact.expo.dev"><img alt="Exact" src="https://img.shields.io/badge/Exact-4630EB?style=for-the-badge"></a>
<a href="https://www.electronjs.org"><img alt="Electron" src="https://img.shields.io/badge/Electron-47848F?style=for-the-badge&logo=electron&logoColor=white"></a>
<a href="https://tauri.app"><img alt="Tauri" src="https://img.shields.io/badge/Tauri-24C8D8?style=for-the-badge&logo=tauri&logoColor=white"></a>
<a href="https://avaloniaui.net"><img alt="Avalonia" src="https://img.shields.io/badge/Avalonia-8B44AC?style=for-the-badge&logo=avaloniaui&logoColor=white"></a>
<a href="https://www.qt.io"><img alt="Qt" src="https://img.shields.io/badge/Qt-41CD52?style=for-the-badge&logo=qt&logoColor=white"></a>
</p>

Every cross-platform UI framework answers the same question: how does one codebase become the interface on each platform? The answers differ, and so do the trade-offs. What follows is based on each project's official documentation and focuses on architectural structure; Bern's own showcase measurements are in the [README](../README.md#measured), and its internal compiler design is covered in [Architecture overview](Architecture.md).

## What "true native" means: OS controls vs. self-drawn renderers

The word "native" is frequently overloaded in cross-platform UI discussions. Compiling Rust, C++, or Dart to a native machine-code binary does **not** make the user interface native if the framework opens a blank GPU, Skia, or Canvas window and paints its own buttons, text inputs, scrollbars, and menus.

| Dimension | True OS-native UI (Bern default) | Self-drawn GPU / Skia / Canvas | WebView / embedded browser |
| --- | --- | --- | --- |
| **Where widgets come from** | Generated first-party OS toolkit code (SwiftUI, WinUI 3 / system XAML, GTK 4, Qt 6 Quick, Jetpack Compose) | Framework draws every pixel itself on a GPU / Skia / Canvas surface | HTML / CSS / JS rendered inside a browser engine |
| **Text, CJK IME & accessibility** | Handled natively by the OS (VoiceOver, Narrator, TalkBack, Orca, system spell-check and IME composition) | Re-implemented per platform by the framework; edge cases lag behind the OS | Provided by the browser engine, following web rather than OS widget conventions |
| **OS redesigns & system materials** | Automatic when the OS updates (Liquid Glass, Mica / Acrylic, libadwaita, Material You, Dynamic Type) | Requires the framework or app author to manually re-theme and imitate each OS update | Requires custom CSS themes trying to mimic each OS |
| **Verifiable zero lock-in** | `bern eject` exports standard `.xcodeproj`, Visual Studio `.sln`, Gradle, and Qt 6 CMake projects you can maintain without Bern's CLI, compiler, or any custom UI renderer | Locked into the framework's custom renderer and widget tree | Tied to the embedded WebView bridge and web frontend stack |
| **Unified GPU rendering option** | Explicit opt-in (`ui = "gpui"`, `ui = "gpui-md3e"`, or custom GPUI UI kits) — never disguised as OS-native | Always self-drawn; cannot switch to real OS toolkits | Web rendering only |

## Four technical routes

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Assets/compare/routes-en-dark.svg">
<img alt="Four routes: native UI code generated at build time (Bern), native views driven at runtime (React Native, uni-app x, NSH, Exact), an own rendering engine (Flutter, GPUI, Avalonia, Qt), web technology (Electron, Tauri, Dioxus, uni-app)" src="Assets/compare/routes-en-light.svg" width="100%">
</picture>

The first two routes give you **real system controls**: look, accessibility, CJK input methods, text rendering, scrolling physics and dark mode come directly from the operating system, at the cost of controls that follow each platform's own conventions. The other two paint their own interface everywhere (even when compiled to a native binary, a GPU/Skia/Canvas widget renderer is still self-drawn UI) or ship a browser—at the cost of re-implementing and chasing each platform's design and behavior yourself.

## UI source and shipped runtime

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Assets/compare/landscape-en-dark.svg">
<img alt="Where the UI comes from and how much runtime ships with the app: Bern sits in the corner of system controls and the least runtime" src="Assets/compare/landscape-en-light.svg" width="100%">
</picture>

The chart is a sketch by architecture, not a ranking: the horizontal axis is whether UI elements are the system's controls or drawn by the framework or a web page; the vertical axis is how much runtime the app carries (a browser engine, a JS engine, a rendering engine, a language runtime).

## Compile-time native generation vs. runtime layout and Plan VMs

Frameworks that combine a Rust core with native platform views still diverge sharply in what runs at build time versus runtime:

- **Bern (compile-time native code generation)**: lowers `ui!` declarations into an IR at build time and emits each platform's native UI source (SwiftUI, WinUI 3 / system XAML, GTK 4 + libadwaita, Qt 6 Quick, Jetpack Compose, plus optional GPUI `ui = "gpui"` / Material 3 Expressive `ui = "gpui-md3e"` and Web DOM/WASM). On system targets, layout, theming, accessibility and standard controls belong directly to the platform toolkit, with no bundled layout engine or JS runtime by default—and `bern eject` can export standalone native IDE projects at any time.
- **NSH (runtime Taffy layout + hybrid native/self-drawn views)**: keeps a Rust engine with Taffy layout across targets, mounting native view containers and a few platform controls (text input, scroll, WebView, mobile tab bars) on macOS, iOS, Android and Linux while leaving common controls in unstyled `nsh/base` for application/Tailwind styling and drawing Windows directly with Win32 + Direct2D/DirectWrite. Default TSX mode embeds QuickJS-NG on native targets (pure Rust and Web modes omit QuickJS), which also enables sandboxed `.nshpkg` dynamic plugins.
- **Exact (Contract DSL → static Plan bytecode + Rust VM)**: compiles `.contract` declarations into static Plan bytecode executed at runtime by a Rust `runner` VM and a patched Taffy layout engine (with lazy-loaded Hermes when TypeScript logic is used, or zero JS for pure Rust / declarative HTTP sources, and about 20 KB of DOM runtime on the web). Apple targets (AppKit/UIKit rather than SwiftUI) and Web map to native controls, Android renders most Material 3 surfaces on HWUI Canvas with native inputs/dialogs, and Linux (Wayland/DRM-KMS + Vello/tiny-skia) and Windows (early DX11/CPU) are fully self-drawn.

## Technology

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Assets/tables/technology-en-dark.svg">
<img alt="How twelve frameworks work: the languages for UI and logic, how the UI is drawn, what ships with the app, and the license" src="Assets/tables/technology-en-light.svg" width="100%">
</picture>

## Platforms and capabilities

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Assets/tables/capabilities-en-dark.svg">
<img alt="Platforms and capabilities: support for macOS, Windows, Linux, mobile and the web, plus native look, Skills + CLI and compile-time checks; Bern supports every platform column and has all three capabilities" src="Assets/tables/capabilities-en-light.svg" width="100%">
</picture>

- **Mobile**: iOS / iPadOS and Android (plus watchOS, Wear OS, tvOS and Android TV). React Native's desktop versions are maintained by Microsoft; uni-app also covers mini programs and HarmonyOS; Bern has been tested on real hardware across all of its desktop, mobile, tablet, watch and TV targets and packages `.ipa` and `.apk` bundles.
- **Native look**: the controls are the platform's own, with look, accessibility and input methods from the system. Qt Widgets, uni-app x, NSH (unstyled `nsh/base` controls and Direct2D-drawn Windows) and Exact (native on Apple and Web, mostly HWUI-drawn on Android and fully drawn on Linux and Windows) count as partly.
- **Skills + CLI**: Bern generates a domain command CLI and its `SKILL.md` from one command catalog so people and agents use the same commands. Exact includes a built-in deterministic UI-driver API (`tree`, `tap`, `screenshot`, `clock`) for AI agents, counted as partly. Other frameworks can be automated from outside through accessibility APIs or test tools such as Playwright and Flutter Driver.
- **Compile-time checks**: a missing translation, a feature without an entry in some layout, or an entry not registered to a feature is a compiler error (see [Built for AI](../README.md#built-for-ai)). Other frameworks mostly find these with linters, translation tools or tests.
- **Maturity**: Electron and Qt are very mature; Flutter, React Native, uni-app, Tauri and Avalonia are mature; Dioxus is developing quickly; GPUI powers the Zed editor while its general-purpose components are early; NSH ships active public releases while still evolving; Exact is pre-1.0 experimental and changes daily; Bern is an early preview.

## Performance and footprint

The languages of the UI and logic layers, and how they run, set the ceiling of runtime overhead: natively compiled languages without garbage collection cost the least; JIT-run and interpreted languages ship an engine and use more memory.

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Assets/compare/languages-en-dark.svg">
<img alt="Languages and execution: Bern's UI layer is each platform's native UI code (Swift, C++, Rust) and its logic layer is Rust, called in process through a C ABI, with no garbage collection" src="Assets/compare/languages-en-light.svg" width="100%">
</picture>

For the same window showing one line of text, package size, launch time and memory differ widely. The chart is measured on one CI virtual machine (a GitHub-hosted Apple M1): each framework's own tools build a release package, and the apps take turns starting, ten times each, median shown. The scripts are in [benchmarks/](../benchmarks/); the Benchmarks workflow reruns them from the Actions tab.

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Assets/compare/resources-en-dark.svg">
<img alt="Hello World footprint, measured across 11 frameworks: Bern 6.1 MB, 0.46 s, 19 MB; Exact 16 MB, 0.58 s, 19 MB; NSH 21 MB, 0.45 s, 19 MB; GPUI 4.3 MB, 0.36 s, 27 MB; Electron 301 MB, 1.22 s, 78 MB" src="Assets/compare/resources-en-light.svg" width="100%">
</picture>

## Which one to choose

<picture>
<source media="(prefers-color-scheme: dark)" srcset="Assets/tables/choose-en-dark.svg">
<img alt="Which one to choose: what Electron, Tauri, Flutter, React Native, Avalonia, Qt, GPUI, Dioxus, uni-app, NSH, Exact and Bern are best for, and what each costs" src="Assets/tables/choose-en-light.svg" width="100%">
</picture>

# Bern GPUI patches

Vendored crates: `gpui-pre`, `gpui-pre-apple`, `gpui-pre-linux`, `gpui-pre-wgpu`,
and `gpui-pre-windows`, version **0.3.16**, from their published crates.io source
archives. Their package metadata identifies the upstream snapshot as Zed
`344bcda`. Original authorship and `LICENSE-APACHE` files remain in each crate.
Upstream: https://github.com/zed-industries/zed (`crates/gpui`,
`crates/gpui_apple`, `crates/gpui_linux`, `crates/gpui_wgpu`,
`crates/gpui_windows`).

Changes are deliberately scoped to input delivery, real-time backdrop blur, and Wayland frame pacing:

- Core (`gpui-pre`): dispatch raw `TouchEvent` to capture listeners before
  recognition; a listener may claim after movement exceeds its threshold.
  Claiming cancels the prior native recognizer, without manufacturing a tap or
  fling.
- Core (`gpui-pre`): add `PlatformInput::Stylus` with `StylusEvent`,
  `StylusPhase`, and `StylusDevice`. Stylus input is converted to the regular
  mouse events (tip and tool buttons, click counts) for hit testing, capture,
  and drags, while `Window::stylus_sample` exposes pressure, tilt, rotation, and
  hover distance until the next non-stylus pointer input.
- Core (`gpui-pre`): ignore auto-repeat `KeyDown { is_held: true }` events when
  updating `InputModality`, so holding a key during mouse or stylus interaction
  does not repeatedly toggle modality and trigger unnecessary full-window
  refreshes.
- Core (`gpui-pre`): expose `PlatformWindow::presented_fps` /
  `Window::presented_fps` (populated on Linux Wayland via `wp_presentation`,
  `None` elsewhere) and opt-in periodic draw/input/present stage profiling
  (`BERN_GPUI_PROFILE`).
- Linux/Wayland (`gpui-pre-linux`): bind `wl_touch`, retain each contact's
  originating surface, dispatch exact logical coordinates, and cancel on
  seat/device loss.
- Linux/Wayland (`gpui-pre-linux`): bind tablet-v2 and dispatch tool frames as
  stylus events: barrel buttons act as right/middle click, presses record
  popup-grab serials, tools get cursor-shape cursors, a proximity loss releases
  held buttons, and pads with their groups, rings, strips, and dials are
  tracked and destroyed on removal.
- Linux/Wayland (`gpui-pre-linux`): add opt-in/niri-detected uncapped frame
  pacing (`BERN_GPUI_UNCAPPED`) for active, visible, non-resizing windows while
  preserving `FramePacer` timer backoff, `wl_surface::frame` fallback on hidden,
  inactive, resizing, or failing surfaces, and transparent surfaces/opaque
  regions for CSD shadows and rounded corners; bind `wp_presentation` for
  hardware-timestamped `presented_fps()` reporting and opt-in refresh-interval
  `calloop` timer pacing (`BERN_GPUI_FRAME_PACING` / kit default).
- Linux/X11 (`gpui-pre-linux`): select XI 2.2 touch events for direct-touch
  devices, track contacts, and suppress their emulated pointer duplicates (not
  touchpads).
- Linux/X11 (`gpui-pre-linux`): map enabled XInput2 tablet slave pointers to
  `PlatformInput::Stylus` events with pressure, distance, tilt, rotation, barrel
  buttons, unmapped wheel pass-through, and proximity/grab/removal release.
- Windows (`gpui-pre-windows`): dispatch `WM_POINTER` touch contacts, preserve
  per-contact IDs, cancel on capture/window loss, and suppress promoted touch
  mouse messages.
- Apple Metal renderer (`gpui-pre-apple`): vendored for the element-level
  real-time `BackdropBlur` rendering pipeline on macOS.
- wgpu renderer (`gpui-pre-wgpu`): vendored for the element-level real-time
  `BackdropBlur` rendering pipeline on Linux and Windows, plus opt-in backend
  selection (`BERN_WGPU_BACKEND`, including `vulkan-first` with hardware GPUs
  ranked above software renderers), present-mode/latency/timing diagnostics
  (`BERN_WGPU_PRESENT_MODE`, `BERN_WGPU_FRAME_LATENCY`, `BERN_WGPU_INFO`,
  `BERN_WGPU_TIMING`), and opt-in asynchronous offscreen presentation
  (`BERN_WGPU_ASYNC_PRESENT`) for non-GL backends with synchronous shutdown and
  swapchain-reconfigure recovery.

The Bern runtime manifest and generated application root manifests both patch
these crates: Cargo does not apply a dependency's own `[patch.crates-io]` table.
No registry cache files are edited. Do not copy build outputs, Cargo lockfiles,
Cargo registry metadata, or Git metadata into this directory.

// Modified for gpui-pre (snapshot of zed@344bcda): adapt device queues and sRGB detection to wgpu 30.0.1.
use crate::{CompositorGpuHint, DeviceErrorState, WgpuAtlas, WgpuContext};
use anyhow::{Context as _, Result};
use bytemuck::{Pod, Zeroable};
use gpui::{
    AtlasTextureId, BackdropBlur, Bounds, DevicePixels, GpuSpecs, PaintedPath, Point,
    PrimitiveBatch, ScaledPixels, Scene, Size, get_gamma_correction_ratios, quad_depth,
    quad_depth_scale,
};
use gpui_util::collections::FxHashMap;
use log::warn;
#[cfg(not(target_family = "wasm"))]
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use smallvec::SmallVec;
use std::cell::RefCell;
use std::num::NonZeroU64;
use std::ops::Range;
use std::rc::Rc;
#[cfg(not(target_family = "wasm"))]
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(not(target_family = "wasm"))]
use std::sync::{Condvar, Mutex, OnceLock};

const MAX_INSTANCE_BUFFER_SIZE: u64 = 256 * 1024 * 1024;

const INSTANCE_TEXTURE_TEXEL_SIZE: u64 = 16;

/// Shader variant for backends with storage buffer support.
const STORAGE_BUFFER_SHADERS: &str = concat!(
    include_str!("shaders.wgsl"),
    include_str!("shaders_storage.wgsl"),
);

/// Shader variant for adapters without storage buffers (WebGL2 and some OpenGL ES drivers).
const WEBGL_SHADERS: &str = concat!(
    include_str!("shaders.wgsl"),
    include_str!("shaders_webgl.wgsl"),
);

/// Subpixel text rendering requires dual-source blending, so it gets its own variants.
const SUBPIXEL_STORAGE_BUFFER_SHADERS: &str = concat!(
    "enable dual_source_blending;\n",
    include_str!("shaders.wgsl"),
    include_str!("shaders_storage.wgsl"),
    include_str!("shaders_subpixel.wgsl"),
);

const SUBPIXEL_WEBGL_SHADERS: &str = concat!(
    "enable dual_source_blending;\n",
    include_str!("shaders.wgsl"),
    include_str!("shaders_webgl.wgsl"),
    include_str!("shaders_subpixel.wgsl"),
);

/// Standalone shader module for real-time element-level BackdropBlur.
const BACKDROP_BLUR_SHADERS: &str = include_str!("backdrop_blur.wgsl");

fn least_common_multiple(left: u64, right: u64) -> u64 {
    let mut first = left;
    let mut second = right;
    while second != 0 {
        let remainder = first % second;
        first = second;
        second = remainder;
    }
    left / first * right
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GlobalParams {
    viewport_size: [f32; 2],
    path_paint_base: u32,
    path_curve_base: u32,
    depth_scale: f32,
    quad_count: u32,
    premultiplied_alpha: u32,
    pad: u32,
}

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

struct DepthTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PodBounds {
    origin: [f32; 2],
    size: [f32; 2],
}

impl From<Bounds<ScaledPixels>> for PodBounds {
    fn from(bounds: Bounds<ScaledPixels>) -> Self {
        Self {
            origin: [bounds.origin.x.0, bounds.origin.y.0],
            size: [bounds.size.width.0, bounds.size.height.0],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SurfaceParams {
    bounds: PodBounds,
    content_mask: PodBounds,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct GammaParams {
    gamma_ratios: [f32; 4],
    grayscale_enhanced_contrast: f32,
    subpixel_enhanced_contrast: f32,
    is_bgr: u32,
    _pad: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BackdropBlurPassParams {
    /// Destination rect in normalized [0, 1] UV space: [x0, y0, x1, y1].
    dst_uv_rect: [f32; 4],
    /// Valid source texture UV clamp bounds: [min_u, min_v, max_u, max_v].
    src_uv_bounds: [f32; 4],
    /// [half_pixel.x, half_pixel.y, offset, 0.0].
    texel_offset: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct BackdropBlurCompositeParams {
    /// Clipped quad rect in physical pixels: [x, y, width, height].
    clipped_bounds: [f32; 4],
    /// Original element bounds in physical pixels: [x, y, width, height].
    element_bounds: [f32; 4],
    /// Content mask bounds in physical pixels: [x, y, width, height].
    content_mask: [f32; 4],
    /// Corner radii in physical pixels: [top_left, top_right, bottom_right, bottom_left].
    corner_radii: [f32; 4],
    /// Valid pyramid[0] texture UV clamp bounds: [min_u, min_v, max_u, max_v].
    src_uv_bounds: [f32; 4],
    /// [viewport_width, viewport_height, saturation, 0.0].
    viewport_and_saturation: [f32; 4],
}

struct BlurTexture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    width: u32,
    height: u32,
}

struct PreparedBackdropBlur {
    src_origin: wgpu::Origin3d,
    src_size: wgpu::Extent3d,
    levels: usize,
    downsample_offsets: [u32; 3],
    upsample_offsets: [u32; 2],
    composite_offset: u32,
}
pub struct WgpuSurfaceConfig {
    pub size: Size<DevicePixels>,
    pub transparent: bool,
    /// Preferred presentation mode. When `Some`, the renderer will use this
    /// mode if supported by the surface, falling back to `Fifo`.
    /// When `None`, defaults to `Fifo` (VSync).
    ///
    /// Mobile platforms may prefer `Mailbox` (triple-buffering) to avoid
    /// blocking in `get_current_texture()` during lifecycle transitions.
    pub preferred_present_mode: Option<wgpu::PresentMode>,
}

struct WgpuPipelines {
    quads: wgpu::RenderPipeline,
    opaque_quads: wgpu::RenderPipeline,
    shadows: wgpu::RenderPipeline,
    path_tiles: wgpu::RenderPipeline,
    underlines: wgpu::RenderPipeline,
    mono_sprites: wgpu::RenderPipeline,
    subpixel_sprites: Option<wgpu::RenderPipeline>,
    poly_sprites: wgpu::RenderPipeline,
    #[allow(dead_code)]
    surfaces: wgpu::RenderPipeline,
    premultiplied_alpha: bool,
    backdrop_blur_downsample: wgpu::RenderPipeline,
    backdrop_blur_upsample: wgpu::RenderPipeline,
    backdrop_blur_composite: wgpu::RenderPipeline,
    backdrop_blur_blit: wgpu::RenderPipeline,
}

/// One frame allocation of instance data, ready to bind.
struct InstanceBinding {
    bind_group: wgpu::BindGroup,
    /// Index of the allocation's first instance within the bound data. Always
    /// zero on the storage-buffer path, where the binding offset already
    /// positions the array; on the texture path the shader indexes the
    /// shared instance texture absolutely, so draws must offset their
    /// instance (or vertex) ranges by this value.
    first_instance: u32,
}

struct PathTileBinding {
    tiles: InstanceBinding,
    paint_base: u32,
    curve_base: u32,
}

/// Where one array of instance data was written this frame.
struct InstanceAllocation {
    offset: u64,
    size: u64,
    first_instance: u32,
}

struct InstanceBindings {
    quads: InstanceBinding,
    shadows: InstanceBinding,
    path_tiles: PathTileBinding,
    underlines: InstanceBinding,
    monochrome_sprites: InstanceBinding,
    subpixel_sprites: InstanceBinding,
    polychrome_sprites: InstanceBinding,
}

struct WgpuBindGroupLayouts {
    globals: wgpu::BindGroupLayout,
    instances: wgpu::BindGroupLayout,
    path_tiles: wgpu::BindGroupLayout,
    texture: wgpu::BindGroupLayout,
    surfaces: wgpu::BindGroupLayout,
    backdrop_blur_pass: wgpu::BindGroupLayout,
    backdrop_blur_composite: wgpu::BindGroupLayout,
}

/// Shared GPU context reference, used to coordinate device recovery across multiple windows.
pub type GpuContext = Rc<RefCell<Option<WgpuContext>>>;

enum InstanceData {
    Storage(wgpu::Buffer),
    // Used when storage buffers are unavailable. A uint texture keeps the records available to
    // both shader stages while preserving integer and floating-point bit patterns exactly.
    Texture {
        texture: wgpu::Texture,
        view: wgpu::TextureView,
        width: u32,
        height: u32,
    },
}

/// GPU resources that must be dropped together during device recovery.
struct WgpuResources {
    device: Arc<wgpu::Device>,
    queue: Arc<wgpu::Queue>,
    pipelines: WgpuPipelines,
    bind_group_layouts: WgpuBindGroupLayouts,
    atlas_sampler: wgpu::Sampler,
    atlas_texture_bind_groups: FxHashMap<AtlasTextureId, CachedTextureBindGroup>,
    globals_buffer: wgpu::Buffer,
    globals_bind_group: wgpu::BindGroup,
    instance_data: InstanceData,
    blur_src_texture: Option<BlurTexture>,
    blur_pyramid: [Option<BlurTexture>; 3],
    blur_scene_intermediate: Option<BlurTexture>,
    blur_uniform_buffer: Option<wgpu::Buffer>,
    blur_pass_uniform_bind_group: Option<wgpu::BindGroup>,
    blur_composite_uniform_bind_group: Option<wgpu::BindGroup>,
    blur_uniform_capacity: u64,
}

struct CachedTextureBindGroup {
    texture_generation: u64,
    bind_group: wgpu::BindGroup,
}

impl WgpuResources {
    fn invalidate_blur_textures(&mut self) {
        if let Some(blur_src) = self.blur_src_texture.take() {
            blur_src.texture.destroy();
        }
        for level in &mut self.blur_pyramid {
            if let Some(blur_level) = level.take() {
                blur_level.texture.destroy();
            }
        }
        if let Some(scene_intermediate) = self.blur_scene_intermediate.take() {
            scene_intermediate.texture.destroy();
        }
    }
}
struct WgpuRendererCore {
    resources: WgpuResources,
    atlas: Arc<WgpuAtlas>,
    gamma_offset: u64,
    blur_uniform_stride: u64,
    instance_data_capacity: u64,
    max_instance_data_size: u64,
    instance_data_alignment: u64,
    uses_texture_instance_data: bool,
    rendering_params: RenderingParameters,
    is_bgr: bool,
    dual_source_blending: bool,
    transient_attachments: bool,
    adapter_info: wgpu::AdapterInfo,
    depth_texture: Option<DepthTexture>,
    /// Read by backdrop blur texture allocation and the headless renderer.
    target_format: wgpu::TextureFormat,
    max_texture_size: u32,
}

/// GPU resources of a windowed renderer. A surface is only ever configured against the
/// device that owns `core`, so it cannot outlive it: there is no surface-only state.
enum RendererState {
    /// Frames can be drawn.
    Ready {
        surface: Arc<wgpu::Surface<'static>>,
        core: WgpuRendererCore,
    },
    /// The native surface is gone (Android `TerminateWindow`, browser context loss) but
    /// the device, pipelines, and atlas remain so `replace_surface` can resume without
    /// re-uploading cached textures.
    Unconfigured { core: WgpuRendererCore },
    /// Released by `destroy`, or dropped for a device recovery that has not succeeded yet.
    Released,
}

#[cfg(not(target_family = "wasm"))]
struct AsyncPresentSlot {
    texture: Arc<wgpu::Texture>,
    view: wgpu::TextureView,
    size: Size<DevicePixels>,
}

#[cfg(not(target_family = "wasm"))]
struct PresentJob {
    slot: usize,
    texture: Arc<wgpu::Texture>,
}

#[cfg(not(target_family = "wasm"))]
#[derive(Clone, Debug, PartialEq, Eq)]
enum AsyncPresentStatus {
    /// Recoverable swapchain transition (`Suboptimal`, `Outdated`, `Lost`, or
    /// size mismatch): the UI thread must shut down the presenter, reconfigure
    /// the surface, and may restart async presentation once synchronous draw
    /// succeeds.
    NeedsReconfigure(String),
    /// Non-recoverable presenter/validation error: permanently disable async
    /// presentation for this renderer instance.
    Fatal(String),
}

#[cfg(not(target_family = "wasm"))]
enum SlotWaitResult {
    Slot(usize),
    Status(AsyncPresentStatus),
    Exited,
    TimedOut,
}

#[cfg(not(target_family = "wasm"))]
enum AsyncDrawOutcome {
    Presented,
    FallbackSync,
}

#[cfg(not(target_family = "wasm"))]
struct AsyncPresenterQueueState {
    free_slots: Vec<usize>,
    pending_jobs: VecDeque<PresentJob>,
    status: Option<AsyncPresentStatus>,
    exited: bool,
}

#[cfg(not(target_family = "wasm"))]
struct AsyncPresenterShared {
    cancelled: AtomicBool,
    state: Mutex<AsyncPresenterQueueState>,
    cv: Condvar,
}

#[cfg(not(target_family = "wasm"))]
impl AsyncPresenterShared {
    fn new(slot_count: usize) -> Self {
        Self {
            cancelled: AtomicBool::new(false),
            state: Mutex::new(AsyncPresenterQueueState {
                free_slots: (0..slot_count).rev().collect(),
                pending_jobs: VecDeque::with_capacity(slot_count),
                status: None,
                exited: false,
            }),
            cv: Condvar::new(),
        }
    }

    fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    fn set_status(&self, status: AsyncPresentStatus) {
        if let Ok(mut state) = self.state.lock() {
            if state.status.is_none() {
                state.status = Some(status);
            }
            self.cv.notify_all();
        }
    }

    fn return_slot(&self, slot: usize) {
        if let Ok(mut state) = self.state.lock() {
            if !state.free_slots.contains(&slot) {
                state.free_slots.push(slot);
            }
            self.cv.notify_all();
        }
    }

    fn mark_exited(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.exited = true;
            state.pending_jobs.clear();
            self.cv.notify_all();
        }
    }

    fn take_status(&self) -> (Option<AsyncPresentStatus>, bool) {
        match self.state.lock() {
            Ok(mut state) => (state.status.take(), state.exited),
            Err(_) => (
                Some(AsyncPresentStatus::Fatal(
                    "async presenter state lock poisoned".to_string(),
                )),
                true,
            ),
        }
    }

    fn wait_for_free_slot(&self, timeout: std::time::Duration) -> SlotWaitResult {
        let deadline = std::time::Instant::now() + timeout;
        let Ok(mut state) = self.state.lock() else {
            return SlotWaitResult::Status(AsyncPresentStatus::Fatal(
                "async presenter state lock poisoned".to_string(),
            ));
        };
        loop {
            if let Some(status) = state.status.take() {
                return SlotWaitResult::Status(status);
            }
            if state.exited || self.is_cancelled() {
                return SlotWaitResult::Exited;
            }
            if let Some(slot) = state.free_slots.pop() {
                return SlotWaitResult::Slot(slot);
            }
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                return SlotWaitResult::TimedOut;
            }
            match self.cv.wait_timeout(state, remaining) {
                Ok((guard, _)) => state = guard,
                Err(_) => {
                    return SlotWaitResult::Status(AsyncPresentStatus::Fatal(
                        "async presenter condvar poisoned".to_string(),
                    ));
                }
            }
        }
    }

    fn push_job(&self, job: PresentJob) -> Result<(), Option<AsyncPresentStatus>> {
        let Ok(mut state) = self.state.lock() else {
            return Err(Some(AsyncPresentStatus::Fatal(
                "async presenter state lock poisoned".to_string(),
            )));
        };
        if let Some(status) = state.status.take() {
            return Err(Some(status));
        }
        if state.exited || self.is_cancelled() {
            return Err(None);
        }
        state.pending_jobs.push_back(job);
        self.cv.notify_all();
        Ok(())
    }

    fn pop_next_job(&self) -> Option<PresentJob> {
        let Ok(mut state) = self.state.lock() else {
            return None;
        };
        loop {
            if self.is_cancelled() {
                return None;
            }
            if let Some(job) = state.pending_jobs.pop_front() {
                return Some(job);
            }
            match self.cv.wait(state) {
                Ok(guard) => state = guard,
                Err(_) => return None,
            }
        }
    }
}

#[cfg(not(target_family = "wasm"))]
struct AsyncPresenter {
    shared: Arc<AsyncPresenterShared>,
    join: Option<std::thread::JoinHandle<()>>,
    slots: Vec<AsyncPresentSlot>,
}

#[cfg(not(target_family = "wasm"))]
impl AsyncPresenter {
    fn shutdown(&mut self) {
        self.shared.cancelled.store(true, Ordering::Release);
        if let Ok(mut state) = self.shared.state.lock() {
            state.pending_jobs.clear();
        }
        self.shared.cv.notify_all();
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

#[cfg(not(target_family = "wasm"))]
impl Drop for AsyncPresenter {
    fn drop(&mut self) {
        self.shutdown();
    }
}

static DEFAULT_ASYNC_PRESENT: AtomicBool = AtomicBool::new(false);

/// Set the process-wide default for asynchronous offscreen wgpu presentation
/// when `BERN_WGPU_ASYNC_PRESENT` is not explicitly set in the environment.
pub fn set_default_async_present(enabled: bool) {
    DEFAULT_ASYNC_PRESENT.store(enabled, Ordering::Release);
}

/// Return the currently configured process-wide default for asynchronous
/// offscreen wgpu presentation.
pub fn default_async_present() -> bool {
    DEFAULT_ASYNC_PRESENT.load(Ordering::Acquire)
}

#[cfg(not(target_family = "wasm"))]
static ASYNC_PRESENTER_THREAD_INIT: OnceLock<fn()> = OnceLock::new();

/// Register a one-time initializer run at the start of every spawned
/// `bern-wgpu-present` thread (for example, to restore the process's original
/// CPU affinity mask when the UI main thread is pinned to performance cores).
#[allow(unused_variables)]
pub fn set_async_presenter_thread_init(init: fn()) {
    #[cfg(not(target_family = "wasm"))]
    {
        let _ = ASYNC_PRESENTER_THREAD_INIT.set(init);
    }
}

#[cfg(not(target_family = "wasm"))]
fn run_async_presenter_thread_init() {
    if let Some(init) = ASYNC_PRESENTER_THREAD_INIT.get() {
        init();
    }
}

#[cfg(any(not(target_family = "wasm"), test))]
fn parse_env_bool(value: &str) -> bool {
    !matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "" | "0" | "false" | "off" | "no"
    )
}

#[cfg(any(not(target_family = "wasm"), test))]
fn resolve_async_present_enabled(env_override: Option<&str>, kit_default: bool) -> bool {
    match env_override {
        Some(value) => parse_env_bool(value),
        None => kit_default,
    }
}

fn async_present_enabled() -> bool {
    #[cfg(target_family = "wasm")]
    {
        false
    }
    #[cfg(not(target_family = "wasm"))]
    {
        resolve_async_present_enabled(
            std::env::var("BERN_WGPU_ASYNC_PRESENT").ok().as_deref(),
            default_async_present(),
        )
    }
}

fn parse_frame_latency(raw: Option<&str>) -> u32 {
    raw.and_then(|value| value.trim().parse::<u32>().ok())
        .map_or(2, |value| value.max(1))
}

#[cfg(not(target_family = "wasm"))]
fn wgpu_timing_enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var("BERN_WGPU_TIMING")
            .ok()
            .is_some_and(|value| parse_env_bool(&value))
    })
}

#[cfg(not(target_family = "wasm"))]
fn wgpu_info_enabled() -> bool {
    std::env::var("BERN_WGPU_INFO")
        .ok()
        .is_some_and(|value| parse_env_bool(&value))
}

#[cfg(not(target_family = "wasm"))]
fn record_wgpu_timing(
    acquire: std::time::Duration,
    render: std::time::Duration,
    present: std::time::Duration,
    total: std::time::Duration,
) {
    use std::sync::atomic::AtomicU64;
    static COUNT: AtomicU64 = AtomicU64::new(0);
    static ACQUIRE_NS: AtomicU64 = AtomicU64::new(0);
    static RENDER_NS: AtomicU64 = AtomicU64::new(0);
    static PRESENT_NS: AtomicU64 = AtomicU64::new(0);
    static TOTAL_NS: AtomicU64 = AtomicU64::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    let acquire_ns = ACQUIRE_NS.fetch_add(acquire.as_nanos() as u64, Ordering::Relaxed)
        + acquire.as_nanos() as u64;
    let render_ns =
        RENDER_NS.fetch_add(render.as_nanos() as u64, Ordering::Relaxed) + render.as_nanos() as u64;
    let present_ns = PRESENT_NS.fetch_add(present.as_nanos() as u64, Ordering::Relaxed)
        + present.as_nanos() as u64;
    let total_ns =
        TOTAL_NS.fetch_add(total.as_nanos() as u64, Ordering::Relaxed) + total.as_nanos() as u64;
    if n >= 120 {
        eprintln!(
            "[BERN_WGPU_TIMING] frames={} acquire_us={:.2} render_us={:.2} present_us={:.2} total_us={:.2}",
            n,
            acquire_ns as f64 / n as f64 / 1000.0,
            render_ns as f64 / n as f64 / 1000.0,
            present_ns as f64 / n as f64 / 1000.0,
            total_ns as f64 / n as f64 / 1000.0,
        );
        COUNT.store(0, Ordering::Relaxed);
        ACQUIRE_NS.store(0, Ordering::Relaxed);
        RENDER_NS.store(0, Ordering::Relaxed);
        PRESENT_NS.store(0, Ordering::Relaxed);
        TOTAL_NS.store(0, Ordering::Relaxed);
    }
}

pub struct WgpuRenderer {
    /// Shared GPU context for device recovery coordination (unused on WASM).
    #[allow(dead_code)]
    context: Option<GpuContext>,
    /// Compositor GPU hint for adapter selection (unused on WASM).
    #[allow(dead_code)]
    compositor_gpu: Option<CompositorGpuHint>,
    state: RendererState,
    surface_config: wgpu::SurfaceConfiguration,
    surface_supports_copy_src: bool,
    atlas: Arc<WgpuAtlas>,
    transparent_alpha_mode: wgpu::CompositeAlphaMode,
    opaque_alpha_mode: wgpu::CompositeAlphaMode,
    max_texture_size: u32,
    is_bgr: bool,
    failed_frame_count: u32,
    device_errors: Arc<DeviceErrorState>,
    observed_error_generation: u64,
    last_surface_error: Option<String>,
    needs_redraw: bool,
    #[cfg(not(target_family = "wasm"))]
    backend: wgpu::Backend,
    #[cfg(not(target_family = "wasm"))]
    async_presenter: Option<AsyncPresenter>,
    #[cfg(not(target_family = "wasm"))]
    async_presenter_failed: bool,
}

impl WgpuRenderer {
    fn core(&self) -> Option<&WgpuRendererCore> {
        match &self.state {
            RendererState::Ready { core, .. } | RendererState::Unconfigured { core } => Some(core),
            RendererState::Released => None,
        }
    }

    fn core_mut(&mut self) -> Option<&mut WgpuRendererCore> {
        match &mut self.state {
            RendererState::Ready { core, .. } | RendererState::Unconfigured { core } => Some(core),
            RendererState::Released => None,
        }
    }

    /// Creates a new WgpuRenderer from raw window handles.
    ///
    /// The `gpu_context` is a shared reference that coordinates GPU context across
    /// multiple windows. The first window to create a renderer will initialize the
    /// context; subsequent windows will share it.
    ///
    /// # Safety
    /// The caller must ensure that the window handle remains valid for the lifetime
    /// of the returned renderer.
    #[cfg(not(target_family = "wasm"))]
    pub fn new<W>(
        gpu_context: GpuContext,
        window: &W,
        config: WgpuSurfaceConfig,
        compositor_gpu: Option<CompositorGpuHint>,
    ) -> anyhow::Result<Self>
    where
        W: HasWindowHandle + HasDisplayHandle + std::fmt::Debug + Send + Sync + Clone + 'static,
    {
        let window_handle = window
            .window_handle()
            .map_err(|e| anyhow::anyhow!("Failed to get window handle: {e}"))?;

        let target = wgpu::SurfaceTargetUnsafe::RawHandle {
            // Fall back to the display handle already provided via InstanceDescriptor::display.
            raw_display_handle: None,
            raw_window_handle: window_handle.as_raw(),
        };

        // Use the existing context's instance if available, otherwise create a new one.
        // The surface must be created with the same instance that will be used for
        // adapter selection, otherwise wgpu will panic.
        let instance = gpu_context
            .borrow()
            .as_ref()
            .map(|ctx| ctx.instance.clone())
            .unwrap_or_else(|| WgpuContext::instance(Some(Box::new(window.clone()))));

        // Safety: The caller guarantees that the window handle is valid for the
        // lifetime of this renderer. In practice, the RawWindow struct is created
        // from the native window handles and the surface is dropped before the window.
        let surface = unsafe {
            instance
                .create_surface_unsafe(target)
                .map_err(|e| anyhow::anyhow!("Failed to create surface: {e}"))?
        };

        let mut ctx_ref = gpu_context.borrow_mut();
        let surface_configured = ctx_ref.is_none();
        let context = match ctx_ref.as_mut() {
            Some(context) => {
                context.check_compatible_with_surface(&surface)?;
                context
            }
            None => ctx_ref.insert(WgpuContext::new(
                instance,
                &surface,
                &config,
                compositor_gpu,
            )?),
        };

        let atlas = Arc::new(WgpuAtlas::from_context(context));

        Self::new_internal(
            Some(Rc::clone(&gpu_context)),
            context,
            surface,
            config,
            surface_configured,
            compositor_gpu,
            atlas,
        )
    }

    #[cfg(target_family = "wasm")]
    pub fn new_from_canvas(
        context: &WgpuContext,
        canvas: &web_sys::HtmlCanvasElement,
        config: WgpuSurfaceConfig,
    ) -> anyhow::Result<Self> {
        let surface = context
            .instance
            .create_surface(wgpu::SurfaceTarget::Canvas(canvas.clone()))
            .map_err(|e| anyhow::anyhow!("Failed to create surface: {e}"))?;
        Self::new_from_surface(context, surface, config)
    }

    #[cfg(target_family = "wasm")]
    #[allow(clippy::arc_with_non_send_sync)]
    pub fn new_from_surface(
        context: &WgpuContext,
        surface: wgpu::Surface<'static>,
        config: WgpuSurfaceConfig,
    ) -> anyhow::Result<Self> {
        let atlas = Arc::new(WgpuAtlas::from_context(context));
        Self::new_internal(None, context, surface, config, false, None, atlas)
    }

    /// Returns the surface configuration for `config`, along with the transparent and
    /// opaque alpha modes that the surface supports.
    pub(crate) fn surface_configuration(
        surface: &wgpu::Surface<'_>,
        adapter: &wgpu::Adapter,
        device: &wgpu::Device,
        config: &WgpuSurfaceConfig,
    ) -> anyhow::Result<(
        wgpu::SurfaceConfiguration,
        wgpu::CompositeAlphaMode,
        wgpu::CompositeAlphaMode,
    )> {
        let surface_caps = surface.get_capabilities(adapter);
        let preferred_formats = [
            wgpu::TextureFormat::Bgra8Unorm,
            wgpu::TextureFormat::Rgba8Unorm,
        ];
        let surface_format = preferred_formats
            .iter()
            .find(|f| surface_caps.formats.contains(f))
            .copied()
            .or_else(|| {
                surface_caps
                    .formats
                    .iter()
                    .find(|format| !format.is_srgb())
                    .copied()
            })
            .or_else(|| surface_caps.formats.first().copied())
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Surface reports no supported texture formats for adapter {:?}",
                    adapter.get_info().name
                )
            })?;

        let pick_alpha_mode =
            |preferences: &[wgpu::CompositeAlphaMode]| -> anyhow::Result<wgpu::CompositeAlphaMode> {
                preferences
                    .iter()
                    .find(|p| surface_caps.alpha_modes.contains(p))
                    .copied()
                    .or_else(|| surface_caps.alpha_modes.first().copied())
                    .ok_or_else(|| {
                        anyhow::anyhow!(
                            "Surface reports no supported alpha modes for adapter {:?}",
                            adapter.get_info().name
                        )
                    })
            };

        let transparent_alpha_mode = pick_alpha_mode(&[
            wgpu::CompositeAlphaMode::PreMultiplied,
            wgpu::CompositeAlphaMode::Inherit,
        ])?;

        let opaque_alpha_mode = pick_alpha_mode(&[
            wgpu::CompositeAlphaMode::Opaque,
            wgpu::CompositeAlphaMode::Inherit,
        ])?;

        let alpha_mode = if config.transparent {
            transparent_alpha_mode
        } else {
            opaque_alpha_mode
        };

        let max_texture_size = device.limits().max_texture_dimension_2d;

        let requested_width = config.size.width.0 as u32;
        let requested_height = config.size.height.0 as u32;
        let clamped_width = requested_width.min(max_texture_size);
        let clamped_height = requested_height.min(max_texture_size);

        if clamped_width != requested_width || clamped_height != requested_height {
            warn!(
                "Requested surface size ({}, {}) exceeds maximum texture dimension {}. \
                 Clamping to ({}, {}). Window content may not fill the entire window.",
                requested_width, requested_height, max_texture_size, clamped_width, clamped_height
            );
        }

        let surface_supports_copy_src = surface_caps
            .usages
            .contains(wgpu::TextureUsages::COPY_SRC);
        let mut surface_usage = if surface_supports_copy_src {
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC
        } else {
            wgpu::TextureUsages::RENDER_ATTACHMENT
        };
        if async_present_enabled()
            && adapter.get_info().backend != wgpu::Backend::Gl
            && surface_caps.usages.contains(wgpu::TextureUsages::COPY_DST)
        {
            surface_usage |= wgpu::TextureUsages::COPY_DST;
        }

        let requested_present_modes = std::env::var("BERN_WGPU_PRESENT_MODE")
            .ok()
            .map(|raw| {
                raw.split(',')
                    .filter_map(|name| match name.trim().to_ascii_lowercase().as_str() {
                        "immediate" => Some(wgpu::PresentMode::Immediate),
                        "mailbox" => Some(wgpu::PresentMode::Mailbox),
                        "fifo_relaxed" | "fifo-relaxed" | "fiforelaxed" => {
                            Some(wgpu::PresentMode::FifoRelaxed)
                        }
                        "fifo" => Some(wgpu::PresentMode::Fifo),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
            })
            .filter(|modes| !modes.is_empty());
        let present_mode = requested_present_modes
            .as_deref()
            .and_then(|modes| {
                modes
                    .iter()
                    .copied()
                    .find(|mode| surface_caps.present_modes.contains(mode))
            })
            .or_else(|| {
                config
                    .preferred_present_mode
                    .filter(|mode| surface_caps.present_modes.contains(mode))
            })
            .unwrap_or(wgpu::PresentMode::Fifo);
        let desired_maximum_frame_latency =
            parse_frame_latency(std::env::var("BERN_WGPU_FRAME_LATENCY").ok().as_deref());
        #[cfg(not(target_family = "wasm"))]
        if wgpu_info_enabled() {
            eprintln!(
                "[BERN_WGPU_INFO] caps={:?} requested={:?} chosen={:?} frame_latency={}",
                surface_caps.present_modes,
                requested_present_modes,
                present_mode,
                desired_maximum_frame_latency
            );
        }
        let surface_config = wgpu::SurfaceConfiguration {
            usage: surface_usage,
            format: surface_format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: clamped_width.max(1),
            height: clamped_height.max(1),
            present_mode,
            desired_maximum_frame_latency,
            alpha_mode,
            view_formats: vec![],
        };

        Ok((surface_config, transparent_alpha_mode, opaque_alpha_mode))
    }

    #[cfg_attr(target_family = "wasm", allow(clippy::arc_with_non_send_sync))]
    fn new_internal(
        gpu_context: Option<GpuContext>,
        context: &WgpuContext,
        surface: wgpu::Surface<'static>,
        config: WgpuSurfaceConfig,
        surface_configured: bool,
        compositor_gpu: Option<CompositorGpuHint>,
        atlas: Arc<WgpuAtlas>,
    ) -> anyhow::Result<Self> {
        let (surface_config, transparent_alpha_mode, opaque_alpha_mode) =
            Self::surface_configuration(&surface, &context.adapter, &context.device, &config)?;
        // Adapter selection configures the surface with this same configuration when it
        // creates the context, so only configure it here when that did not happen.
        if !surface_configured {
            surface.configure(&context.device, &surface_config);
        }

        let surface_format = surface_config.format;
        let alpha_mode = surface_config.alpha_mode;
        let surface_supports_copy_src = surface_config
            .usage
            .contains(wgpu::TextureUsages::COPY_SRC);
        let max_texture_size = context.device.limits().max_texture_dimension_2d;
        #[cfg(not(target_family = "wasm"))]
        let backend = context.adapter.get_info().backend;
        let core = WgpuRendererCore::new(context, atlas.clone(), surface_format, alpha_mode);

        #[cfg_attr(target_family = "wasm", allow(unused_mut))]
        let mut renderer = Self {
            context: gpu_context,
            compositor_gpu,
            state: RendererState::Ready {
                surface: Arc::new(surface),
                core,
            },
            surface_config,
            surface_supports_copy_src,
            atlas,
            transparent_alpha_mode,
            opaque_alpha_mode,
            max_texture_size,
            is_bgr: false,
            failed_frame_count: 0,
            device_errors: Arc::clone(context.errors()),
            observed_error_generation: 0,
            last_surface_error: None,
            needs_redraw: false,
            #[cfg(not(target_family = "wasm"))]
            backend,
            #[cfg(not(target_family = "wasm"))]
            async_presenter: None,
            #[cfg(not(target_family = "wasm"))]
            async_presenter_failed: false,
        };
        #[cfg(not(target_family = "wasm"))]
        renderer.maybe_start_async_presenter();
        Ok(renderer)
    }
}

impl WgpuRendererCore {
    fn create_bind_group_layouts(
        device: &wgpu::Device,
        uses_texture_instance_data: bool,
    ) -> WgpuBindGroupLayouts {
        let globals =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("globals_layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: NonZeroU64::new(
                                std::mem::size_of::<GlobalParams>() as u64
                            ),
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: NonZeroU64::new(
                                std::mem::size_of::<GammaParams>() as u64
                            ),
                        },
                        count: None,
                    },
                ],
            });

        let instance_data_entry = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: if uses_texture_instance_data {
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                }
            } else {
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                }
            },
            count: None,
        };

        let instances = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("instances_layout"),
            entries: &[instance_data_entry],
        });

        // Path tiles read their curves and paints too. The texture transport
        // reads all three from the one instance texture.
        let path_tiles = if uses_texture_instance_data {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("path_tiles_layout"),
                entries: &[instance_data_entry],
            })
        } else {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("path_tiles_layout"),
                entries: &[
                    instance_data_entry,
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        ..instance_data_entry
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 2,
                        ..instance_data_entry
                    },
                ],
            })
        };

        let texture = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let surfaces = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("surfaces_layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(
                            std::mem::size_of::<SurfaceParams>() as u64
                        ),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let backdrop_blur_pass =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("backdrop_blur_pass_layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(
                            std::mem::size_of::<BackdropBlurPassParams>() as u64,
                        ),
                    },
                    count: None,
                }],
            });

        let backdrop_blur_composite =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("backdrop_blur_composite_layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(
                            std::mem::size_of::<BackdropBlurCompositeParams>() as u64,
                        ),
                    },
                    count: None,
                }],
            });

        WgpuBindGroupLayouts {
            globals,
            instances,
            path_tiles,
            texture,
            surfaces,
            backdrop_blur_pass,
            backdrop_blur_composite,
        }
    }

    fn create_instance_texture(
        device: &wgpu::Device,
        requested_capacity: u64,
        max_texture_dimension: u32,
    ) -> (InstanceData, u64) {
        let texel_count = requested_capacity.div_ceil(INSTANCE_TEXTURE_TEXEL_SIZE);
        let width = texel_count.min(u64::from(max_texture_dimension)).max(1) as u32;
        let height = texel_count
            .div_ceil(u64::from(width))
            .min(u64::from(max_texture_dimension))
            .max(1) as u32;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("instance_texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let capacity = u64::from(width) * u64::from(height) * INSTANCE_TEXTURE_TEXEL_SIZE;
        (
            InstanceData::Texture {
                texture,
                view,
                width,
                height,
            },
            capacity,
        )
    }

    fn create_pipelines(
        device: &wgpu::Device,
        layouts: &WgpuBindGroupLayouts,
        surface_format: wgpu::TextureFormat,
        alpha_mode: wgpu::CompositeAlphaMode,
        dual_source_blending: bool,
        uses_texture_instance_data: bool,
    ) -> WgpuPipelines {
        // Diagnostic guard: verify the device actually has
        // DUAL_SOURCE_BLENDING. We have a crash report (ZED-5G1) where a
        // feature mismatch caused a wgpu-hal abort, but we haven't
        // identified the code path that produces the mismatch. This
        // guard prevents the crash and logs more evidence.
        // Remove this check once:
        // a) We find and fix the root cause, or
        // b) There are no reports of this warning appearing for some time.
        let device_has_feature = device
            .features()
            .contains(wgpu::Features::DUAL_SOURCE_BLENDING);
        if dual_source_blending && !device_has_feature {
            log::error!(
                "BUG: dual_source_blending flag is true but device does not \
                 have DUAL_SOURCE_BLENDING enabled (device features: {:?}). \
                 Falling back to mono text rendering. Please report this at \
                 https://github.com/zed-industries/zed/issues",
                device.features(),
            );
        }
        let dual_source_blending = dual_source_blending && device_has_feature;

        let (shader_source, subpixel_shader_source) = if uses_texture_instance_data {
            (WEBGL_SHADERS, SUBPIXEL_WEBGL_SHADERS)
        } else {
            (STORAGE_BUFFER_SHADERS, SUBPIXEL_STORAGE_BUFFER_SHADERS)
        };
        let shader_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gpui_shaders"),
            source: wgpu::ShaderSource::Wgsl(shader_source.into()),
        });

        let subpixel_shader_module = if dual_source_blending {
            Some(device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("gpui_subpixel_shaders"),
                source: wgpu::ShaderSource::Wgsl(subpixel_shader_source.into()),
            }))
        } else {
            None
        };

        let premultiplied_alpha = alpha_mode == wgpu::CompositeAlphaMode::PreMultiplied;
        let blend_mode = if premultiplied_alpha {
            wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING
        } else {
            wgpu::BlendState::ALPHA_BLENDING
        };

        let color_target = wgpu::ColorTargetState {
            format: surface_format,
            blend: Some(blend_mode),
            write_mask: wgpu::ColorWrites::ALL,
        };

        let create_pipeline = |name: &str,
                               vs_entry: &str,
                               fs_entry: &str,
                               globals_layout: &wgpu::BindGroupLayout,
                               data_layout: &wgpu::BindGroupLayout,
                               texture_layout: Option<&wgpu::BindGroupLayout>,
                               topology: wgpu::PrimitiveTopology,
                               color_targets: &[Option<wgpu::ColorTargetState>],
                               depth_write_enabled: bool,
                               module: &wgpu::ShaderModule| {
            let mut bind_group_layouts = vec![Some(globals_layout), Some(data_layout)];
            bind_group_layouts.extend(texture_layout.map(Some));
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(&format!("{name}_layout")),
                bind_group_layouts: &bind_group_layouts,
                immediate_size: 0,
            });

            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module,
                    entry_point: Some(vs_entry),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module,
                    entry_point: Some(fs_entry),
                    targets: color_targets,
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_write_enabled),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };

        let quads = create_pipeline(
            "quads",
            "vs_quad",
            "fs_quad",
            &layouts.globals,
            &layouts.instances,
            None,
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            false,
            &shader_module,
        );

        let opaque_quads = create_pipeline(
            "opaque_quads",
            "vs_opaque_quad",
            "fs_opaque_quad",
            &layouts.globals,
            &layouts.instances,
            None,
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(wgpu::ColorTargetState {
                format: surface_format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
            true,
            &shader_module,
        );

        let shadows = create_pipeline(
            "shadows",
            "vs_shadow",
            "fs_shadow",
            &layouts.globals,
            &layouts.instances,
            None,
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            false,
            &shader_module,
        );

        let path_tiles = create_pipeline(
            "path_tiles",
            "vs_path_tile",
            "fs_path_tile",
            &layouts.globals,
            &layouts.path_tiles,
            None,
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            false,
            &shader_module,
        );

        let underlines = create_pipeline(
            "underlines",
            "vs_underline",
            "fs_underline",
            &layouts.globals,
            &layouts.instances,
            None,
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            false,
            &shader_module,
        );

        let mono_sprites = create_pipeline(
            "mono_sprites",
            "vs_mono_sprite",
            "fs_mono_sprite",
            &layouts.globals,
            &layouts.instances,
            Some(&layouts.texture),
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            false,
            &shader_module,
        );

        let subpixel_sprites = if let Some(subpixel_module) = &subpixel_shader_module {
            let subpixel_blend = wgpu::BlendState {
                color: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::Src1,
                    dst_factor: wgpu::BlendFactor::OneMinusSrc1,
                    operation: wgpu::BlendOperation::Add,
                },
                alpha: wgpu::BlendComponent {
                    src_factor: wgpu::BlendFactor::One,
                    dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                    operation: wgpu::BlendOperation::Add,
                },
            };

            Some(create_pipeline(
                "subpixel_sprites",
                "vs_mono_sprite",
                "fs_subpixel_sprite",
                &layouts.globals,
                &layouts.instances,
                Some(&layouts.texture),
                wgpu::PrimitiveTopology::TriangleStrip,
                &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(subpixel_blend),
                    write_mask: wgpu::ColorWrites::COLOR,
                })],
                false,
                subpixel_module,
            ))
        } else {
            None
        };

        let poly_sprites = create_pipeline(
            "poly_sprites",
            "vs_poly_sprite",
            "fs_poly_sprite",
            &layouts.globals,
            &layouts.instances,
            Some(&layouts.texture),
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target.clone())],
            false,
            &shader_module,
        );

        let surfaces = create_pipeline(
            "surfaces",
            "vs_surface",
            "fs_surface",
            &layouts.globals,
            &layouts.surfaces,
            None,
            wgpu::PrimitiveTopology::TriangleStrip,
            &[Some(color_target)],
            false,
            &shader_module,
        );

        let backdrop_blur_module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("gpui_backdrop_blur_shaders"),
            source: wgpu::ShaderSource::Wgsl(BACKDROP_BLUR_SHADERS.into()),
        });

        let create_backdrop_blur_pipeline =
            |name: &str,
             vs_entry: &str,
             fs_entry: &str,
             bind_group_layouts: &[Option<&wgpu::BindGroupLayout>],
             blend: Option<wgpu::BlendState>,
             depth_stencil: Option<wgpu::DepthStencilState>| {
                let pipeline_layout =
                    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(&format!("{name}_layout")),
                        bind_group_layouts,
                        immediate_size: 0,
                    });

                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(name),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &backdrop_blur_module,
                        entry_point: Some(vs_entry),
                        buffers: &[],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &backdrop_blur_module,
                        entry_point: Some(fs_entry),
                        targets: &[Some(wgpu::ColorTargetState {
                            format: surface_format,
                            blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                        compilation_options: wgpu::PipelineCompilationOptions::default(),
                    }),
                    primitive: wgpu::PrimitiveState {
                        topology: wgpu::PrimitiveTopology::TriangleList,
                        strip_index_format: None,
                        front_face: wgpu::FrontFace::Ccw,
                        cull_mode: None,
                        polygon_mode: wgpu::PolygonMode::Fill,
                        unclipped_depth: false,
                        conservative: false,
                    },
                    depth_stencil,
                    multisample: wgpu::MultisampleState {
                        count: 1,
                        mask: !0,
                        alpha_to_coverage_enabled: false,
                    },
                    multiview_mask: None,
                    cache: None,
                })
            };

        let backdrop_blur_downsample = create_backdrop_blur_pipeline(
            "backdrop_blur_downsample",
            "vs_backdrop_blur_pass",
            "fs_backdrop_blur_downsample",
            &[Some(&layouts.texture), Some(&layouts.backdrop_blur_pass)],
            None,
            None,
        );

        let backdrop_blur_upsample = create_backdrop_blur_pipeline(
            "backdrop_blur_upsample",
            "vs_backdrop_blur_pass",
            "fs_backdrop_blur_upsample",
            &[Some(&layouts.texture), Some(&layouts.backdrop_blur_pass)],
            None,
            None,
        );

        let backdrop_blur_composite = create_backdrop_blur_pipeline(
            "backdrop_blur_composite",
            "vs_backdrop_blur_composite",
            "fs_backdrop_blur_composite",
            &[
                Some(&layouts.texture),
                Some(&layouts.backdrop_blur_composite),
            ],
            Some(wgpu::BlendState::ALPHA_BLENDING),
            Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
        );

        let backdrop_blur_blit = create_backdrop_blur_pipeline(
            "backdrop_blur_blit",
            "vs_backdrop_blur_blit",
            "fs_backdrop_blur_blit",
            &[Some(&layouts.texture)],
            None,
            None,
        );

        WgpuPipelines {
            quads,
            opaque_quads,
            shadows,
            path_tiles,
            underlines,
            mono_sprites,
            subpixel_sprites,
            poly_sprites,
            surfaces,
            premultiplied_alpha,
            backdrop_blur_downsample,
            backdrop_blur_upsample,
            backdrop_blur_composite,
            backdrop_blur_blit,
        }
    }
}

impl WgpuRenderer {
    /// Records the new drawable size and reconfigures the surface when one is present.
    /// The size is kept even without GPU resources so that recovery restores it.
    pub fn update_drawable_size(&mut self, size: Size<DevicePixels>) {
        let width = size.width.0 as u32;
        let height = size.height.0 as u32;

        if width == self.surface_config.width && height == self.surface_config.height {
            return;
        }

        #[cfg(not(target_family = "wasm"))]
        self.shutdown_async_presenter();

        let clamped_width = width.min(self.max_texture_size);
        let clamped_height = height.min(self.max_texture_size);
        if clamped_width != width || clamped_height != height {
            warn!(
                "Requested surface size ({}, {}) exceeds maximum texture dimension {}. \
                 Clamping to ({}, {}). Window content may not fill the entire window.",
                width, height, self.max_texture_size, clamped_width, clamped_height
            );
        }
        self.surface_config.width = clamped_width.max(1);
        self.surface_config.height = clamped_height.max(1);

        if let RendererState::Ready { surface, core } = &mut self.state {
            core.resources.invalidate_blur_textures();
            surface.configure(&core.resources.device, &self.surface_config);
        }
        #[cfg(not(target_family = "wasm"))]
        self.maybe_start_async_presenter();
    }

    pub fn set_subpixel_layout(&mut self, is_bgr: bool) {
        self.is_bgr = is_bgr;
        if let Some(core) = self.core_mut() {
            core.is_bgr = is_bgr;
        }
    }

    pub fn update_transparency(&mut self, transparent: bool) {
        let new_alpha_mode = if transparent {
            self.transparent_alpha_mode
        } else {
            self.opaque_alpha_mode
        };
        if new_alpha_mode == self.surface_config.alpha_mode {
            return;
        }
        self.surface_config.alpha_mode = new_alpha_mode;
        let format = self.surface_config.format;

        #[cfg(not(target_family = "wasm"))]
        self.shutdown_async_presenter();

        let Some(core) = self.core_mut() else {
            return;
        };
        core.rebuild_pipelines(format, new_alpha_mode);

        if let RendererState::Ready { surface, core } = &mut self.state {
            core.resources.invalidate_blur_textures();
            surface.configure(&core.resources.device, &self.surface_config);
        }
        #[cfg(not(target_family = "wasm"))]
        self.maybe_start_async_presenter();
    }

    #[allow(dead_code)]
    pub fn viewport_size(&self) -> Size<DevicePixels> {
        Size {
            width: DevicePixels(self.surface_config.width as i32),
            height: DevicePixels(self.surface_config.height as i32),
        }
    }

    pub fn sprite_atlas(&self) -> &Arc<WgpuAtlas> {
        &self.atlas
    }

    pub fn supports_dual_source_blending(&self) -> bool {
        self.core().is_some_and(|core| core.dual_source_blending)
    }

    /// Returns `None` once GPU resources have been released by `destroy` or a pending
    /// device recovery.
    pub fn gpu_specs(&self) -> Option<GpuSpecs> {
        let adapter_info = &self.core()?.adapter_info;
        Some(GpuSpecs {
            is_software_emulated: adapter_info.device_type == wgpu::DeviceType::Cpu,
            device_name: adapter_info.name.clone(),
            driver_name: adapter_info.driver.clone(),
            driver_info: adapter_info.driver_info.clone(),
        })
    }

    pub fn max_texture_size(&self) -> u32 {
        self.max_texture_size
    }

    #[cfg(not(target_family = "wasm"))]
    fn shutdown_async_presenter(&mut self) {
        if let Some(mut presenter) = self.async_presenter.take() {
            presenter.shutdown();
        }
    }

    #[cfg(not(target_family = "wasm"))]
    fn handle_async_present_status(&mut self, status: AsyncPresentStatus) {
        match status {
            AsyncPresentStatus::NeedsReconfigure(reason) => {
                log::warn!(
                    "Async GPU present requested surface reconfigure ({reason}); \
                     reconfiguring and falling back synchronously for this frame"
                );
                self.shutdown_async_presenter();
                if let RendererState::Ready { surface, core } = &self.state {
                    surface.configure(&core.resources.device, &self.surface_config);
                }
            }
            AsyncPresentStatus::Fatal(reason) => {
                log::error!(
                    "Async GPU present failed ({reason}); falling back to synchronous presentation"
                );
                self.async_presenter_failed = true;
                self.shutdown_async_presenter();
                if let RendererState::Ready { surface, core } = &self.state {
                    surface.configure(&core.resources.device, &self.surface_config);
                }
            }
        }
    }

    #[cfg(not(target_family = "wasm"))]
    fn maybe_start_async_presenter(&mut self) {
        // OpenGL/EGL contexts are thread-affine and cannot safely present from a
        // separate thread.
        if self.async_presenter_failed
            || self.async_presenter.is_some()
            || !async_present_enabled()
            || self.backend == wgpu::Backend::Gl
        {
            return;
        }
        if !self
            .surface_config
            .usage
            .contains(wgpu::TextureUsages::COPY_DST)
        {
            return;
        }
        let RendererState::Ready { surface, core } = &self.state else {
            return;
        };
        let width = self.surface_config.width.max(1);
        let height = self.surface_config.height.max(1);
        let format = self.surface_config.format;
        let slot_count = 2usize;
        let mut slots = Vec::with_capacity(slot_count);
        for _ in 0..slot_count {
            let texture = core
                .resources
                .device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some("bern_async_present_slot"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            slots.push(AsyncPresentSlot {
                texture: Arc::new(texture),
                view,
                size: Size {
                    width: DevicePixels(width as i32),
                    height: DevicePixels(height as i32),
                },
            });
        }

        let shared = Arc::new(AsyncPresenterShared::new(slot_count));
        let shared_thread = Arc::clone(&shared);
        let surface_thread = Arc::clone(surface);
        let device = Arc::clone(&core.resources.device);
        let queue = Arc::clone(&core.resources.queue);
        let join = std::thread::Builder::new()
            .name("bern-wgpu-present".to_string())
            .spawn(move || {
                run_async_presenter_thread_init();
                while let Some(job) = shared_thread.pop_next_job() {
                    if shared_thread.is_cancelled() {
                        shared_thread.return_slot(job.slot);
                        break;
                    }
                    let frame = match surface_thread.get_current_texture() {
                        wgpu::CurrentSurfaceTexture::Success(frame) => frame,
                        wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                            drop(frame);
                            shared_thread.set_status(AsyncPresentStatus::NeedsReconfigure(
                                "surface suboptimal".to_string(),
                            ));
                            shared_thread.return_slot(job.slot);
                            break;
                        }
                        wgpu::CurrentSurfaceTexture::Lost => {
                            shared_thread.set_status(AsyncPresentStatus::NeedsReconfigure(
                                "surface lost".to_string(),
                            ));
                            shared_thread.return_slot(job.slot);
                            break;
                        }
                        wgpu::CurrentSurfaceTexture::Outdated => {
                            shared_thread.set_status(AsyncPresentStatus::NeedsReconfigure(
                                "surface outdated".to_string(),
                            ));
                            shared_thread.return_slot(job.slot);
                            break;
                        }
                        wgpu::CurrentSurfaceTexture::Timeout
                        | wgpu::CurrentSurfaceTexture::Occluded => {
                            shared_thread.return_slot(job.slot);
                            continue;
                        }
                        wgpu::CurrentSurfaceTexture::Validation => {
                            shared_thread.set_status(AsyncPresentStatus::Fatal(
                                "surface texture validation error".to_string(),
                            ));
                            shared_thread.return_slot(job.slot);
                            break;
                        }
                    };
                    if shared_thread.is_cancelled() {
                        drop(frame);
                        shared_thread.return_slot(job.slot);
                        break;
                    }
                    if frame.texture.width() != job.texture.width()
                        || frame.texture.height() != job.texture.height()
                    {
                        let message = format!(
                            "surface size mismatch: frame {}x{} != offscreen {}x{}",
                            frame.texture.width(),
                            frame.texture.height(),
                            job.texture.width(),
                            job.texture.height()
                        );
                        drop(frame);
                        shared_thread.set_status(AsyncPresentStatus::NeedsReconfigure(message));
                        shared_thread.return_slot(job.slot);
                        break;
                    }
                    let mut encoder =
                        device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                            label: Some("bern_async_present_copy"),
                        });
                    encoder.copy_texture_to_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: &job.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::TexelCopyTextureInfo {
                            texture: &frame.texture,
                            mip_level: 0,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::Extent3d {
                            width: frame.texture.width(),
                            height: frame.texture.height(),
                            depth_or_array_layers: 1,
                        },
                    );
                    queue.submit(std::iter::once(encoder.finish()));
                    // The offscreen slot can be reused as soon as the ordered copy
                    // submission has been queued; `present` below may block for
                    // the compositor without stalling the render thread.
                    shared_thread.return_slot(job.slot);
                    queue.present(frame);
                }
                shared_thread.mark_exited();
            });
        match join {
            Ok(join) => {
                self.async_presenter = Some(AsyncPresenter {
                    shared,
                    join: Some(join),
                    slots,
                });
            }
            Err(error) => {
                log::warn!("Failed to start async GPU presenter: {error}");
            }
        }
    }

    #[cfg(not(target_family = "wasm"))]
    fn draw_async(&mut self, scene: &Scene) -> AsyncDrawOutcome {
        let Some(presenter) = self.async_presenter.as_ref() else {
            return AsyncDrawOutcome::FallbackSync;
        };
        let (status, exited) = presenter.shared.take_status();
        if let Some(status) = status {
            self.handle_async_present_status(status);
            return AsyncDrawOutcome::FallbackSync;
        }
        if exited {
            self.shutdown_async_presenter();
            return AsyncDrawOutcome::FallbackSync;
        }

        let wait_result = presenter
            .shared
            .wait_for_free_slot(std::time::Duration::from_millis(100));
        let slot_index = match wait_result {
            SlotWaitResult::Slot(slot_index) => slot_index,
            SlotWaitResult::Status(status) => {
                self.handle_async_present_status(status);
                return AsyncDrawOutcome::FallbackSync;
            }
            SlotWaitResult::Exited => {
                self.shutdown_async_presenter();
                return AsyncDrawOutcome::FallbackSync;
            }
            SlotWaitResult::TimedOut => {
                // Transient backpressure (for example while minimized or occluded):
                // shut down cleanly and render this frame synchronously without
                // permanently disabling async presentation.
                log::debug!(
                    "Async GPU present slot wait timed out; falling back synchronously for this frame"
                );
                self.shutdown_async_presenter();
                return AsyncDrawOutcome::FallbackSync;
            }
        };

        let (texture, render_result) = {
            let Self {
                state,
                async_presenter,
                ..
            } = self;
            let RendererState::Ready { core, .. } = state else {
                if let Some(presenter) = async_presenter.as_ref() {
                    presenter.shared.return_slot(slot_index);
                }
                return AsyncDrawOutcome::FallbackSync;
            };
            let Some(presenter) = async_presenter.as_ref() else {
                return AsyncDrawOutcome::FallbackSync;
            };
            let Some(slot) = presenter.slots.get(slot_index) else {
                presenter.shared.return_slot(slot_index);
                self.handle_async_present_status(AsyncPresentStatus::Fatal(format!(
                    "async presenter returned invalid slot {slot_index}"
                )));
                return AsyncDrawOutcome::FallbackSync;
            };
            let result = core.render_frame(
                scene,
                Some(&slot.texture),
                &slot.view,
                slot.size,
                wgpu::Color::TRANSPARENT,
                None,
            );
            (Arc::clone(&slot.texture), result)
        };

        if let Err(error) = render_result {
            if let Some(presenter) = self.async_presenter.as_ref() {
                presenter.shared.return_slot(slot_index);
            }
            self.handle_async_present_status(AsyncPresentStatus::Fatal(format!(
                "async render failed: {error:#}"
            )));
            return AsyncDrawOutcome::FallbackSync;
        }

        let push_result = self.async_presenter.as_ref().map(|presenter| {
            presenter.shared.push_job(PresentJob {
                slot: slot_index,
                texture,
            })
        });
        match push_result {
            Some(Ok(())) => {
                if let RendererState::Ready { core, .. } = &mut self.state
                    && core.atlas.take_dropped_textures()
                {
                    core.atlas.schedule_reclaim_poll();
                }
                AsyncDrawOutcome::Presented
            }
            Some(Err(Some(status))) => {
                if let Some(presenter) = self.async_presenter.as_ref() {
                    presenter.shared.return_slot(slot_index);
                }
                self.handle_async_present_status(status);
                AsyncDrawOutcome::FallbackSync
            }
            Some(Err(None)) | None => {
                if let Some(presenter) = self.async_presenter.as_ref() {
                    presenter.shared.return_slot(slot_index);
                }
                self.shutdown_async_presenter();
                AsyncDrawOutcome::FallbackSync
            }
        }
    }

    pub fn draw(&mut self, scene: &Scene) -> bool {
        #[cfg(target_family = "wasm")]
        if self.device_lost() {
            if matches!(self.state, RendererState::Ready { .. }) {
                log::error!(
                    "Browser graphics context was lost; rendering has stopped. Reload the page to recover."
                );
                self.unconfigure_surface();
            }
            return false;
        }

        // Bail out early if the surface has been unconfigured or released (e.g.
        // during Android background/rotation transitions) before mutating error
        // counters or invoking async presentation.
        if !matches!(self.state, RendererState::Ready { .. }) {
            return false;
        }

        if let Some(error) = self.last_surface_error.take().or_else(|| {
            self.device_errors
                .observe_error(&mut self.observed_error_generation)
        }) {
            self.failed_frame_count += 1;
            log::error!(
                "GPU error during frame (failure {} of 10): {error}",
                self.failed_frame_count
            );

            // TBD. Does retrying more actually help?
            if self.failed_frame_count > 10 {
                panic!("Too many consecutive GPU errors. Last error: {error}");
            } else if self.failed_frame_count > 5 {
                self.atlas.clear();
                self.needs_redraw = true;
                self.failed_frame_count = 0;
                return false;
            }
        } else {
            self.failed_frame_count = 0;
        }

        #[cfg(not(target_family = "wasm"))]
        if self.async_presenter.is_some() {
            match self.draw_async(scene) {
                AsyncDrawOutcome::Presented => return true,
                AsyncDrawOutcome::FallbackSync => {}
            }
        }

        // Bail out early if the surface has been unconfigured (e.g. during
        // Android background/rotation transitions).  Attempting to acquire
        // a texture from an unconfigured surface can block indefinitely on
        // some drivers (Adreno).
        let RendererState::Ready { surface, core } = &mut self.state else {
            return false;
        };

        #[cfg(not(target_family = "wasm"))]
        let timing = wgpu_timing_enabled();
        #[cfg(not(target_family = "wasm"))]
        let timing_start = timing.then(std::time::Instant::now);
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) => frame,
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => {
                // Textures must be destroyed before the surface can be reconfigured.
                drop(frame);
                surface.configure(&core.resources.device, &self.surface_config);
                return false;
            }
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                surface.configure(&core.resources.device, &self.surface_config);
                return false;
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return false;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                self.last_surface_error = Some("Surface texture validation error".to_string());
                return false;
            }
        };

        // The acquired texture is the authority on frame dimensions; the surface
        // configuration is only a request.
        let size = Size {
            width: DevicePixels(frame.texture.width() as i32),
            height: DevicePixels(frame.texture.height() as i32),
        };
        let frame_view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        #[cfg(not(target_family = "wasm"))]
        let timing_acquired = timing.then(std::time::Instant::now);
        let copy_src_texture = self.surface_supports_copy_src.then_some(&frame.texture);
        if let Err(error) = core.render_frame(
            scene,
            copy_src_texture,
            &frame_view,
            size,
            wgpu::Color::TRANSPARENT,
            None,
        ) {
            log::error!("{error:#}");
            return false;
        }
        #[cfg(not(target_family = "wasm"))]
        let timing_rendered = timing.then(std::time::Instant::now);

        core.resources.queue.present(frame);
        #[cfg(not(target_family = "wasm"))]
        {
            let timing_presented = timing.then(std::time::Instant::now);
            if let (Some(start), Some(acquired), Some(rendered), Some(presented)) = (
                timing_start,
                timing_acquired,
                timing_rendered,
                timing_presented,
            ) {
                record_wgpu_timing(
                    acquired - start,
                    rendered - acquired,
                    presented - rendered,
                    presented - start,
                );
            }
        }
        #[cfg(not(target_family = "wasm"))]
        if core.atlas.take_dropped_textures() {
            core.atlas.schedule_reclaim_poll();
        }
        #[cfg(not(target_family = "wasm"))]
        if !self.async_presenter_failed && self.async_presenter.is_none() && async_present_enabled()
        {
            self.maybe_start_async_presenter();
        }
        true
    }
}

impl WgpuRendererCore {
    fn new(
        context: &WgpuContext,
        atlas: Arc<WgpuAtlas>,
        target_format: wgpu::TextureFormat,
        alpha_mode: wgpu::CompositeAlphaMode,
    ) -> Self {
        let device = Arc::clone(&context.device);
        let queue = Arc::clone(&context.queue);
        let rendering_params = RenderingParameters::new();
        let uses_texture_instance_data = context.uses_texture_instance_data();
        let dual_source_blending = context.supports_dual_source_blending();
        let bind_group_layouts =
            Self::create_bind_group_layouts(&device, uses_texture_instance_data);
        let pipelines = Self::create_pipelines(
            &device,
            &bind_group_layouts,
            target_format,
            alpha_mode,
            dual_source_blending,
            uses_texture_instance_data,
        );
        let atlas_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("atlas_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let uniform_alignment = device.limits().min_uniform_buffer_offset_alignment as u64;
        let globals_size = std::mem::size_of::<GlobalParams>() as u64;
        let gamma_size = std::mem::size_of::<GammaParams>() as u64;
        let gamma_offset = globals_size.next_multiple_of(uniform_alignment);
        let blur_uniform_stride = (std::mem::size_of::<BackdropBlurCompositeParams>() as u64)
            .max(std::mem::size_of::<BackdropBlurPassParams>() as u64)
            .next_multiple_of(uniform_alignment);
        let globals_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals_buffer"),
            size: gamma_offset + gamma_size,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let (
            instance_data,
            instance_data_capacity,
            max_instance_data_size,
            instance_data_alignment,
        ) = if uses_texture_instance_data {
            let max_texture_dimension = device.limits().max_texture_dimension_2d;
            let max_instance_data_size = (u64::from(max_texture_dimension).pow(2)
                * INSTANCE_TEXTURE_TEXEL_SIZE)
                .min(MAX_INSTANCE_BUFFER_SIZE);
            let initial_capacity = (256 * 1024).min(max_instance_data_size);
            let (instance_data, capacity) =
                Self::create_instance_texture(&device, initial_capacity, max_texture_dimension);
            (
                instance_data,
                capacity,
                max_instance_data_size,
                INSTANCE_TEXTURE_TEXEL_SIZE,
            )
        } else {
            let max_buffer_size = device
                .limits()
                .max_buffer_size
                .min(device.limits().max_storage_buffer_binding_size)
                .min(MAX_INSTANCE_BUFFER_SIZE);
            let initial_capacity = (256 * 1024).min(max_buffer_size);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("instance_buffer"),
                size: initial_capacity,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            (
                InstanceData::Storage(buffer),
                initial_capacity,
                max_buffer_size,
                device.limits().min_storage_buffer_offset_alignment as u64,
            )
        };
        let globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals_bind_group"),
            layout: &bind_group_layouts.globals,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &globals_buffer,
                        offset: 0,
                        size: NonZeroU64::new(globals_size),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &globals_buffer,
                        offset: gamma_offset,
                        size: NonZeroU64::new(gamma_size),
                    }),
                },
            ],
        });
        let max_texture_size = device.limits().max_texture_dimension_2d;

        Self {
            resources: WgpuResources {
                device,
                queue,
                pipelines,
                bind_group_layouts,
                atlas_sampler,
                atlas_texture_bind_groups: FxHashMap::default(),
                globals_buffer,
                globals_bind_group,
                instance_data,
                blur_src_texture: None,
                blur_pyramid: [None, None, None],
                blur_scene_intermediate: None,
                blur_uniform_buffer: None,
                blur_pass_uniform_bind_group: None,
                blur_composite_uniform_bind_group: None,
                blur_uniform_capacity: 0,
            },
            atlas,
            gamma_offset,
            blur_uniform_stride,
            instance_data_capacity,
            max_instance_data_size,
            instance_data_alignment,
            uses_texture_instance_data,
            rendering_params,
            is_bgr: false,
            dual_source_blending,
            transient_attachments: context.supports_transient_attachments(),
            adapter_info: context.adapter.get_info(),
            depth_texture: None,
            target_format,
            max_texture_size,
        }
    }

    fn resources(&self) -> &WgpuResources {
        &self.resources
    }

    fn rebuild_pipelines(
        &mut self,
        surface_format: wgpu::TextureFormat,
        alpha_mode: wgpu::CompositeAlphaMode,
    ) {
        if self.target_format != surface_format {
            self.target_format = surface_format;
            self.resources.invalidate_blur_textures();
        }
        self.resources.pipelines = Self::create_pipelines(
            &self.resources.device,
            &self.resources.bind_group_layouts,
            surface_format,
            alpha_mode,
            self.dual_source_blending,
            self.uses_texture_instance_data,
        );
    }

    fn resources_mut(&mut self) -> &mut WgpuResources {
        &mut self.resources
    }

    fn create_blur_texture(
        device: &wgpu::Device,
        texture_layout: &wgpu::BindGroupLayout,
        sampler: &wgpu::Sampler,
        label: &str,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
        usage: wgpu::TextureUsages,
    ) -> BlurTexture {
        let width = width.max(1);
        let height = height.max(1);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(&format!("{label}_bind_group")),
            layout: texture_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
            ],
        });
        BlurTexture {
            texture,
            view,
            bind_group,
            width,
            height,
        }
    }

    fn ensure_blur_textures(
        &mut self,
        size: Size<DevicePixels>,
        max_levels: usize,
        need_scene_intermediate: bool,
    ) {
        let width = size.width.0 as u32;
        let height = size.height.0 as u32;
        let format = self.target_format;
        let resources = &mut self.resources;

        let needs_src = resources
            .blur_src_texture
            .as_ref()
            .is_none_or(|tex| tex.width != width || tex.height != height);
        if needs_src {
            resources.blur_src_texture = Some(Self::create_blur_texture(
                &resources.device,
                &resources.bind_group_layouts.texture,
                &resources.atlas_sampler,
                "backdrop_blur_src",
                format,
                width,
                height,
                wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            ));
        }

        const LEVEL_LABELS: [&str; 3] = [
            "backdrop_blur_pyramid_0",
            "backdrop_blur_pyramid_1",
            "backdrop_blur_pyramid_2",
        ];
        for level in 0..max_levels.min(3) {
            let level_width = (width >> (level + 1)).max(1);
            let level_height = (height >> (level + 1)).max(1);
            let needs_level = resources.blur_pyramid[level]
                .as_ref()
                .is_none_or(|tex| tex.width != level_width || tex.height != level_height);
            if needs_level {
                resources.blur_pyramid[level] = Some(Self::create_blur_texture(
                    &resources.device,
                    &resources.bind_group_layouts.texture,
                    &resources.atlas_sampler,
                    LEVEL_LABELS[level],
                    format,
                    level_width,
                    level_height,
                    wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                ));
            }
        }

        if need_scene_intermediate {
            let needs_intermediate = resources
                .blur_scene_intermediate
                .as_ref()
                .is_none_or(|tex| tex.width != width || tex.height != height);
            if needs_intermediate {
                resources.blur_scene_intermediate = Some(Self::create_blur_texture(
                    &resources.device,
                    &resources.bind_group_layouts.texture,
                    &resources.atlas_sampler,
                    "backdrop_blur_scene_intermediate",
                    format,
                    width,
                    height,
                    wgpu::TextureUsages::RENDER_ATTACHMENT
                        | wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC,
                ));
            }
        }
    }

    fn ensure_blur_uniform_buffer(&mut self, required_bytes: u64) -> Result<()> {
        if self.resources.blur_uniform_buffer.is_some()
            && required_bytes <= self.resources.blur_uniform_capacity
        {
            return Ok(());
        }

        let max_buffer_size = self.resources.device.limits().max_buffer_size;
        let min_capacity = self.blur_uniform_stride.saturating_mul(16);
        let capacity = required_bytes
            .max(min_capacity)
            .next_power_of_two()
            .min(max_buffer_size);
        anyhow::ensure!(
            capacity >= required_bytes,
            "backdrop blur uniform buffer needs {required_bytes} bytes, above maximum {max_buffer_size}"
        );

        let resources = &mut self.resources;
        let buffer = resources.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("backdrop_blur_uniform_buffer"),
            size: capacity,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pass_bind_group = resources
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("backdrop_blur_pass_uniform_bind_group"),
                layout: &resources.bind_group_layouts.backdrop_blur_pass,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &buffer,
                        offset: 0,
                        size: NonZeroU64::new(
                            std::mem::size_of::<BackdropBlurPassParams>() as u64,
                        ),
                    }),
                }],
            });
        let composite_bind_group =
            resources
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("backdrop_blur_composite_uniform_bind_group"),
                    layout: &resources.bind_group_layouts.backdrop_blur_composite,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &buffer,
                            offset: 0,
                            size: NonZeroU64::new(
                                std::mem::size_of::<BackdropBlurCompositeParams>() as u64,
                            ),
                        }),
                    }],
                });
        resources.blur_uniform_buffer = Some(buffer);
        resources.blur_pass_uniform_bind_group = Some(pass_bind_group);
        resources.blur_composite_uniform_bind_group = Some(composite_bind_group);
        resources.blur_uniform_capacity = capacity;
        Ok(())
    }

    fn push_blur_uniform<T: Pod>(
        uniform_bytes: &mut Vec<u8>,
        stride: u64,
        value: &T,
    ) -> Result<u32> {
        let offset = uniform_bytes.len() as u64;
        let dynamic_offset = u32::try_from(offset)
            .context("backdrop blur uniform buffer offset exceeds u32 range")?;
        let bytes = bytemuck::bytes_of(value);
        uniform_bytes.extend_from_slice(bytes);
        let pad_len = (stride as usize).saturating_sub(bytes.len());
        uniform_bytes.resize(uniform_bytes.len() + pad_len, 0);
        Ok(dynamic_offset)
    }

    fn plan_backdrop_blur(
        blur: &BackdropBlur,
        vp_w: u32,
        vp_h: u32,
        stride: u64,
        uniform_bytes: &mut Vec<u8>,
    ) -> Result<Option<PreparedBackdropBlur>> {
        if vp_w == 0 || vp_h == 0 {
            return Ok(None);
        }

        let viewport_bounds = Bounds {
            origin: Point {
                x: ScaledPixels(0.0),
                y: ScaledPixels(0.0),
            },
            size: Size {
                width: ScaledPixels(vp_w as f32),
                height: ScaledPixels(vp_h as f32),
            },
        };
        let clipped = blur
            .bounds
            .intersect(&blur.content_mask.bounds)
            .intersect(&viewport_bounds);
        if clipped.size.width.0 <= 0.0 || clipped.size.height.0 <= 0.0 {
            return Ok(None);
        }

        let blur_radius = if blur.blur_radius.0.is_finite() {
            blur.blur_radius.0.max(0.0)
        } else {
            0.0
        };
        let levels: usize = if blur_radius <= 12.0 {
            1
        } else if blur_radius <= 32.0 {
            2
        } else {
            3
        };
        let scale = (1u32 << levels) as f32;
        let offset = (blur_radius / (scale * 2.2)).clamp(0.5, 2.25);
        let pad = (blur_radius * 2.0).ceil().clamp(4.0, 128.0);

        let src_x0 =
            ((clipped.origin.x.0 - pad).floor().max(0.0) as u32).min(vp_w.saturating_sub(1));
        let src_y0 =
            ((clipped.origin.y.0 - pad).floor().max(0.0) as u32).min(vp_h.saturating_sub(1));
        let src_x1 = (((clipped.origin.x.0 + clipped.size.width.0 + pad)
            .ceil()
            .max(0.0) as u32)
            .max(src_x0 + 1))
        .min(vp_w);
        let src_y1 = (((clipped.origin.y.0 + clipped.size.height.0 + pad)
            .ceil()
            .max(0.0) as u32)
            .max(src_y0 + 1))
        .min(vp_h);
        let src_w = src_x1.saturating_sub(src_x0);
        let src_h = src_y1.saturating_sub(src_y0);
        if src_w == 0 || src_h == 0 {
            return Ok(None);
        }

        let vp_wf = vp_w as f32;
        let vp_hf = vp_h as f32;
        let region_u0 = src_x0 as f32 / vp_wf;
        let region_v0 = src_y0 as f32 / vp_hf;
        let region_u1 = src_x1 as f32 / vp_wf;
        let region_v1 = src_y1 as f32 / vp_hf;

        let src_uv_bounds = [
            (src_x0 as f32 + 0.5) / vp_wf,
            (src_y0 as f32 + 0.5) / vp_hf,
            (src_x1 as f32 - 0.5) / vp_wf,
            (src_y1 as f32 - 0.5) / vp_hf,
        ];

        let mut dst_uv_rects = [[0.0f32; 4]; 3];
        let mut valid_uv_bounds = [[0.0f32; 4]; 3];
        let mut level_dims = [(1u32, 1u32); 3];
        let mut downsample_offsets = [0u32; 3];
        let mut upsample_offsets = [0u32; 2];

        for level in 0..levels {
            let lw = (vp_w >> (level + 1)).max(1);
            let lh = (vp_h >> (level + 1)).max(1);
            level_dims[level] = (lw, lh);
            let lwf = lw as f32;
            let lhf = lh as f32;

            let dx0 = ((region_u0 * lwf).floor().max(0.0) as u32).min(lw - 1);
            let dy0 = ((region_v0 * lhf).floor().max(0.0) as u32).min(lh - 1);
            let dx1 = ((region_u1 * lwf).ceil().max(0.0) as u32)
                .max(dx0 + 1)
                .min(lw);
            let dy1 = ((region_v1 * lhf).ceil().max(0.0) as u32)
                .max(dy0 + 1)
                .min(lh);

            dst_uv_rects[level] = [
                dx0 as f32 / lwf,
                dy0 as f32 / lhf,
                dx1 as f32 / lwf,
                dy1 as f32 / lhf,
            ];
            valid_uv_bounds[level] = [
                (dx0 as f32 + 0.5) / lwf,
                (dy0 as f32 + 0.5) / lhf,
                (dx1 as f32 - 0.5) / lwf,
                (dy1 as f32 - 0.5) / lhf,
            ];

            let prev_uv_bounds = if level == 0 {
                src_uv_bounds
            } else {
                valid_uv_bounds[level - 1]
            };
            let pass_params = BackdropBlurPassParams {
                dst_uv_rect: dst_uv_rects[level],
                src_uv_bounds: prev_uv_bounds,
                texel_offset: [0.5 / lwf, 0.5 / lhf, offset, 0.0],
            };
            downsample_offsets[level] =
                Self::push_blur_uniform(uniform_bytes, stride, &pass_params)?;
        }

        for level in (0..levels - 1).rev() {
            let src_level = level + 1;
            let (src_lw, src_lh) = level_dims[src_level];
            let pass_params = BackdropBlurPassParams {
                dst_uv_rect: dst_uv_rects[level],
                src_uv_bounds: valid_uv_bounds[src_level],
                texel_offset: [0.5 / src_lw as f32, 0.5 / src_lh as f32, offset, 0.0],
            };
            upsample_offsets[level] =
                Self::push_blur_uniform(uniform_bytes, stride, &pass_params)?;
        }

        let saturation = if blur.saturation.is_finite() {
            blur.saturation.max(0.0)
        } else {
            1.0
        };
        let composite_params = BackdropBlurCompositeParams {
            clipped_bounds: [
                clipped.origin.x.0,
                clipped.origin.y.0,
                clipped.size.width.0,
                clipped.size.height.0,
            ],
            element_bounds: [
                blur.bounds.origin.x.0,
                blur.bounds.origin.y.0,
                blur.bounds.size.width.0,
                blur.bounds.size.height.0,
            ],
            content_mask: [
                blur.content_mask.bounds.origin.x.0,
                blur.content_mask.bounds.origin.y.0,
                blur.content_mask.bounds.size.width.0,
                blur.content_mask.bounds.size.height.0,
            ],
            corner_radii: [
                blur.corner_radii.top_left.0,
                blur.corner_radii.top_right.0,
                blur.corner_radii.bottom_right.0,
                blur.corner_radii.bottom_left.0,
            ],
            src_uv_bounds: valid_uv_bounds[0],
            viewport_and_saturation: [vp_wf, vp_hf, saturation, 0.0],
        };
        let composite_offset =
            Self::push_blur_uniform(uniform_bytes, stride, &composite_params)?;

        Ok(Some(PreparedBackdropBlur {
            src_origin: wgpu::Origin3d {
                x: src_x0,
                y: src_y0,
                z: 0,
            },
            src_size: wgpu::Extent3d {
                width: src_w,
                height: src_h,
                depth_or_array_layers: 1,
            },
            levels,
            downsample_offsets,
            upsample_offsets,
            composite_offset,
        }))
    }

    fn encode_backdrop_blur_passes(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        source_texture: &wgpu::Texture,
        prepared: &PreparedBackdropBlur,
    ) -> Result<()> {
        let resources = self.resources();
        let blur_src = resources
            .blur_src_texture
            .as_ref()
            .context("backdrop blur source texture was not initialized")?;
        let pass_uniform_bg = resources
            .blur_pass_uniform_bind_group
            .as_ref()
            .context("backdrop blur pass uniform bind group was not initialized")?;

        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: source_texture,
                mip_level: 0,
                origin: prepared.src_origin,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &blur_src.texture,
                mip_level: 0,
                origin: prepared.src_origin,
                aspect: wgpu::TextureAspect::All,
            },
            prepared.src_size,
        );

        for level in 0..prepared.levels {
            let dst = resources.blur_pyramid[level]
                .as_ref()
                .context("backdrop blur pyramid texture was not initialized")?;
            let src_bg = if level == 0 {
                &blur_src.bind_group
            } else {
                &resources.blur_pyramid[level - 1]
                    .as_ref()
                    .context("backdrop blur source pyramid texture was not initialized")?
                    .bind_group
            };

            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("backdrop_blur_downsample_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &dst.view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            pass.set_pipeline(&resources.pipelines.backdrop_blur_downsample);
            pass.set_bind_group(0, src_bg, &[]);
            pass.set_bind_group(1, pass_uniform_bg, &[prepared.downsample_offsets[level]]);
            pass.draw(0..6, 0..1);
        }

        for level in (0..prepared.levels - 1).rev() {
            let src = resources.blur_pyramid[level + 1]
                .as_ref()
                .context("backdrop blur upsample source texture was not initialized")?;
            let dst = resources.blur_pyramid[level]
                .as_ref()
                .context("backdrop blur upsample target texture was not initialized")?;

            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("backdrop_blur_upsample_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &dst.view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                ..Default::default()
            });
            pass.set_pipeline(&resources.pipelines.backdrop_blur_upsample);
            pass.set_bind_group(0, &src.bind_group, &[]);
            pass.set_bind_group(1, pass_uniform_bg, &[prepared.upsample_offsets[level]]);
            pass.draw(0..6, 0..1);
        }

        Ok(())
    }

    fn draw_backdrop_blur_composite(
        &self,
        prepared: &PreparedBackdropBlur,
        pass: &mut wgpu::RenderPass<'_>,
    ) -> Result<()> {
        let resources = self.resources();
        let pyramid0 = resources.blur_pyramid[0]
            .as_ref()
            .context("backdrop blur pyramid[0] texture was not initialized")?;
        let composite_uniform_bg = resources
            .blur_composite_uniform_bind_group
            .as_ref()
            .context("backdrop blur composite uniform bind group was not initialized")?;

        pass.set_pipeline(&resources.pipelines.backdrop_blur_composite);
        pass.set_bind_group(0, &pyramid0.bind_group, &[]);
        pass.set_bind_group(1, composite_uniform_bg, &[prepared.composite_offset]);
        pass.draw(0..6, 0..1);
        Ok(())
    }

    fn encode_backdrop_blur_blit(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        frame_view: &wgpu::TextureView,
    ) -> Result<()> {
        let resources = self.resources();
        let scene_intermediate = resources
            .blur_scene_intermediate
            .as_ref()
            .context("backdrop blur scene intermediate texture was not initialized")?;

        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("backdrop_blur_blit_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: frame_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            ..Default::default()
        });
        pass.set_pipeline(&resources.pipelines.backdrop_blur_blit);
        pass.set_bind_group(0, &scene_intermediate.bind_group, &[]);
        pass.draw(0..6, 0..1);
        Ok(())
    }

    fn render_frame(
        &mut self,
        scene: &Scene,
        target_texture: Option<&wgpu::Texture>,
        target_view: &wgpu::TextureView,
        size: Size<DevicePixels>,
        clear_color: wgpu::Color,
        queries: Option<&mut (dyn FrameQueries + 'static)>,
    ) -> Result<wgpu::SubmissionIndex> {
        anyhow::ensure!(
            size.width.0 > 0 && size.height.0 > 0,
            "invalid render target size: {size:?}"
        );
        anyhow::ensure!(
            size.width.0 as u32 <= self.max_texture_size
                && size.height.0 as u32 <= self.max_texture_size,
            "render target size {size:?} exceeds maximum texture dimension {}",
            self.max_texture_size
        );

        self.atlas.before_frame();

        let mut prepared_blurs: Vec<Option<PreparedBackdropBlur>> = Vec::new();
        let mut max_blur_levels = 0usize;
        if !scene.backdrop_blurs.is_empty() {
            let vp_w = size.width.0 as u32;
            let vp_h = size.height.0 as u32;
            let stride = self.blur_uniform_stride;
            let mut blur_uniform_bytes =
                Vec::with_capacity(scene.backdrop_blurs.len() * (stride as usize) * 6);
            prepared_blurs.reserve(scene.backdrop_blurs.len());

            for blur in &scene.backdrop_blurs {
                let prepared =
                    Self::plan_backdrop_blur(blur, vp_w, vp_h, stride, &mut blur_uniform_bytes)?;
                if let Some(ref item) = prepared {
                    max_blur_levels = max_blur_levels.max(item.levels);
                }
                prepared_blurs.push(prepared);
            }

            if max_blur_levels > 0 && !blur_uniform_bytes.is_empty() {
                let use_scene_intermediate = target_texture.is_none();
                self.ensure_blur_textures(size, max_blur_levels, use_scene_intermediate);
                self.ensure_blur_uniform_buffer(blur_uniform_bytes.len() as u64)?;
                if let Some(ref buffer) = self.resources.blur_uniform_buffer {
                    self.resources
                        .queue
                        .write_buffer(buffer, 0, &blur_uniform_bytes);
                }
            }
        }

        let gamma_params = GammaParams {
            gamma_ratios: self.rendering_params.gamma_ratios,
            grayscale_enhanced_contrast: self.rendering_params.grayscale_enhanced_contrast,
            subpixel_enhanced_contrast: self.rendering_params.subpixel_enhanced_contrast,
            is_bgr: self.is_bgr as u32,
            _pad: 0,
        };
        self.resources.queue.write_buffer(
            &self.resources.globals_buffer,
            self.gamma_offset,
            bytemuck::bytes_of(&gamma_params),
        );

        let use_scene_intermediate = max_blur_levels > 0 && target_texture.is_none();
        self.record_frame(
            scene,
            target_texture,
            target_view,
            size,
            clear_color,
            queries,
            &prepared_blurs,
            use_scene_intermediate,
        )
        .inspect_err(|_| {
            // Queue writes are staged before encoding; flush them even if the frame fails.
            self.resources.queue.submit(std::iter::empty());
        })
    }

    fn record_frame(
        &mut self,
        scene: &Scene,
        target_texture: Option<&wgpu::Texture>,
        frame_view: &wgpu::TextureView,
        size: Size<DevicePixels>,
        clear_color: wgpu::Color,
        mut queries: Option<&mut (dyn FrameQueries + 'static)>,
        prepared_blurs: &[Option<PreparedBackdropBlur>],
        use_scene_intermediate: bool,
    ) -> Result<wgpu::SubmissionIndex> {
        let mut instance_offset = 0;
        let instance_bindings = self
            .write_instances(scene, &mut instance_offset)
            .with_context(|| {
                format!(
                    "scene too large: {} paths, {} shadows, {} quads, {} underlines, {} monochrome sprites, {} subpixel sprites, {} polychrome sprites",
                    scene.paths.len(),
                    scene.shadows.len(),
                    scene.quads.len(),
                    scene.underlines.len(),
                    scene.monochrome_sprites.len(),
                    scene.subpixel_sprites.len(),
                    scene.polychrome_sprites.len(),
                )
            })?;
        let depth_scale = quad_depth_scale(scene.quads.len());
        let globals = GlobalParams {
            viewport_size: [size.width.0 as f32, size.height.0 as f32],
            path_paint_base: instance_bindings.path_tiles.paint_base,
            path_curve_base: instance_bindings.path_tiles.curve_base,
            depth_scale,
            quad_count: scene.quads.len() as u32,
            premultiplied_alpha: self.resources().pipelines.premultiplied_alpha as u32,
            pad: 0,
        };
        self.resources().queue.write_buffer(
            &self.resources().globals_buffer,
            0,
            bytemuck::bytes_of(&globals),
        );
        self.prepare_texture_bind_groups(scene);
        self.ensure_depth_texture(size);
        let depth_view = &self
            .depth_texture
            .as_ref()
            .context("depth texture missing")?
            .view;
        // Quads are written first, so their instance indices are their
        // indices in `scene.quads` on both transports, which the quad depths
        // rely on.
        debug_assert_eq!(instance_bindings.quads.first_instance, 0);

        let active_target_view = if use_scene_intermediate {
            self.resources()
                .blur_scene_intermediate
                .as_ref()
                .context("backdrop blur scene intermediate texture was not initialized")?
                .view
                .clone()
        } else {
            frame_view.clone()
        };
        let active_target_texture: Option<wgpu::Texture> = if use_scene_intermediate {
            self.resources()
                .blur_scene_intermediate
                .as_ref()
                .map(|tex| tex.texture.clone())
        } else {
            target_texture.cloned()
        };

        let mut segment_quad_ends = Vec::new();
        if scene.backdrop_blurs.is_empty() {
            segment_quad_ends.push(scene.quads.len());
        } else {
            let mut quad_end = 0usize;
            for batch in scene.batches() {
                match batch {
                    PrimitiveBatch::Quads(range) => quad_end += range.len(),
                    PrimitiveBatch::BackdropBlurs(_) => segment_quad_ends.push(quad_end),
                    _ => {}
                }
            }
            segment_quad_ends.push(quad_end);
        }
        let mut segment_index = 0usize;
        let total_quads = scene.quads.len();

        let mut encoder =
            self.resources()
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("main_encoder"),
                });

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main_pass"),
                timestamp_writes: queries
                    .as_deref_mut()
                    .and_then(|queries| queries.timestamp_writes()),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &active_target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear_color),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(0.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            if let Some(queries) = queries.as_deref_mut() {
                queries.pass_began(&mut pass);
            }
            pass.set_bind_group(0, &self.resources().globals_bind_group, &[]);

            let seg0_end = segment_quad_ends[0];
            self.draw_instances(
                &instance_bindings.quads,
                &self.resources().pipelines.opaque_quads,
                instance_range((total_quads - seg0_end)..total_quads),
                &mut pass,
            );

            let viewport_width = size.width.0 as f32;
            let viewport_height = size.height.0 as f32;
            let mut quad_cursor: u32 = 0;
            let mut path_tile_cursor = 0;
            for batch in scene.batches() {
                // Quad shaders assign each quad its own depth.
                // In every other batch type, the depth is fixed to the position of the quad cursor.
                let (minimum_depth, maximum_depth) = if matches!(&batch, PrimitiveBatch::Quads(_)) {
                    (0.0, 1.0)
                } else {
                    let depth = quad_depth(quad_cursor, depth_scale);
                    (depth, depth)
                };
                pass.set_viewport(
                    0.0,
                    0.0,
                    viewport_width,
                    viewport_height,
                    minimum_depth,
                    maximum_depth,
                );

                match batch {
                    PrimitiveBatch::Quads(range) => {
                        quad_cursor += range.len() as u32;
                        self.draw_instances(
                            &instance_bindings.quads,
                            &self.resources().pipelines.quads,
                            instance_range(range),
                            &mut pass,
                        )
                    }
                    PrimitiveBatch::Shadows(range) => self.draw_instances(
                        &instance_bindings.shadows,
                        &self.resources().pipelines.shadows,
                        instance_range(range),
                        &mut pass,
                    ),
                    PrimitiveBatch::Paths(range) => {
                        let tiles_start = path_tile_cursor;
                        path_tile_cursor += scene.paths[range]
                            .iter()
                            .map(PaintedPath::tile_count)
                            .sum::<usize>();
                        self.draw_instances(
                            &instance_bindings.path_tiles.tiles,
                            &self.resources().pipelines.path_tiles,
                            instance_range(tiles_start..path_tile_cursor),
                            &mut pass,
                        )
                    }
                    PrimitiveBatch::Underlines(range) => self.draw_instances(
                        &instance_bindings.underlines,
                        &self.resources().pipelines.underlines,
                        instance_range(range),
                        &mut pass,
                    ),
                    PrimitiveBatch::MonochromeSprites { texture_id, range } => {
                        self.draw_sprites(
                            &instance_bindings.monochrome_sprites,
                            texture_id,
                            &self.resources().pipelines.mono_sprites,
                            instance_range(range),
                            &mut pass,
                        )?;
                    }
                    PrimitiveBatch::SubpixelSprites { texture_id, range } => {
                        let resources = self.resources();
                        self.draw_sprites(
                            &instance_bindings.subpixel_sprites,
                            texture_id,
                            resources
                                .pipelines
                                .subpixel_sprites
                                .as_ref()
                                .unwrap_or(&resources.pipelines.mono_sprites),
                            instance_range(range),
                            &mut pass,
                        )?;
                    }
                    PrimitiveBatch::PolychromeSprites { texture_id, range } => {
                        self.draw_sprites(
                            &instance_bindings.polychrome_sprites,
                            texture_id,
                            &self.resources().pipelines.poly_sprites,
                            instance_range(range),
                            &mut pass,
                        )?;
                    }
                    // Surfaces are macOS-only for video playback and are not
                    // implemented by the WGPU renderer.
                    PrimitiveBatch::Surfaces(_surfaces) => {}
                    // Native views are only composited by the Metal renderer.
                    PrimitiveBatch::NativeViews(_) => {}
                    PrimitiveBatch::BackdropBlurs(range) => {
                        let mut reopened = false;
                        if let Some(ref source_texture) = active_target_texture {
                            for idx in range {
                                let Some(prepared) =
                                    prepared_blurs.get(idx).and_then(|item| item.as_ref())
                                else {
                                    continue;
                                };

                                if let Some(queries) = queries.as_deref_mut() {
                                    queries.pass_ending(&mut pass);
                                }
                                drop(pass);
                                self.encode_backdrop_blur_passes(
                                    &mut encoder,
                                    source_texture,
                                    prepared,
                                )?;

                                pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                                    label: Some("main_pass_backdrop_blur_composite"),
                                    timestamp_writes: queries
                                        .as_deref_mut()
                                        .and_then(|queries| queries.timestamp_writes()),
                                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                                        view: &active_target_view,
                                        resolve_target: None,
                                        ops: wgpu::Operations {
                                            load: wgpu::LoadOp::Load,
                                            store: wgpu::StoreOp::Store,
                                        },
                                        depth_slice: None,
                                    })],
                                    depth_stencil_attachment: Some(
                                        wgpu::RenderPassDepthStencilAttachment {
                                            view: depth_view,
                                            depth_ops: Some(wgpu::Operations {
                                                load: wgpu::LoadOp::Clear(0.0),
                                                store: wgpu::StoreOp::Discard,
                                            }),
                                            stencil_ops: None,
                                        },
                                    ),
                                    ..Default::default()
                                });
                                if let Some(queries) = queries.as_deref_mut() {
                                    queries.pass_began(&mut pass);
                                }
                                self.draw_backdrop_blur_composite(prepared, &mut pass)?;
                                reopened = true;
                            }
                        }
                        segment_index += 1;
                        let next_quad_end = segment_quad_ends[segment_index];
                        if reopened {
                            pass.set_bind_group(0, &self.resources().globals_bind_group, &[]);
                        }
                        pass.set_viewport(0.0, 0.0, viewport_width, viewport_height, 0.0, 1.0);
                        let seg_start = quad_cursor as usize;
                        self.draw_instances(
                            &instance_bindings.quads,
                            &self.resources().pipelines.opaque_quads,
                            instance_range((total_quads - next_quad_end)..(total_quads - seg_start)),
                            &mut pass,
                        );
                    }
                }
            }
            if let Some(queries) = queries {
                queries.pass_ending(&mut pass);
            }
        }

        if use_scene_intermediate {
            self.encode_backdrop_blur_blit(&mut encoder, frame_view)?;
        }

        let submission = self
            .resources()
            .queue
            .submit(std::iter::once(encoder.finish()));
        Ok(submission)
    }

    fn ensure_depth_texture(&mut self, size: Size<DevicePixels>) {
        let width = size.width.0 as u32;
        let height = size.height.0 as u32;
        if let Some(depth_texture) = &self.depth_texture
            && depth_texture.texture.width() == width
            && depth_texture.texture.height() == height
        {
            return;
        }
        let usage = if self.transient_attachments {
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TRANSIENT_ATTACHMENT
        } else {
            wgpu::TextureUsages::RENDER_ATTACHMENT
        };
        let texture = self
            .resources()
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("depth_texture"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage,
                view_formats: &[],
            });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.depth_texture = Some(DepthTexture { texture, view });
    }

    fn write_instances(
        &mut self,
        scene: &Scene,
        instance_offset: &mut u64,
    ) -> Result<InstanceBindings> {
        Ok(InstanceBindings {
            quads: self.write_instance_binding(
                "quads_bind_group",
                instance_offset,
                &scene.quads,
            )?,
            shadows: self.write_instance_binding(
                "shadows_bind_group",
                instance_offset,
                &scene.shadows,
            )?,
            path_tiles: self.write_path_tiles(scene, instance_offset)?,
            underlines: self.write_instance_binding(
                "underlines_bind_group",
                instance_offset,
                &scene.underlines,
            )?,
            monochrome_sprites: self.write_instance_binding(
                "monochrome_sprites_bind_group",
                instance_offset,
                &scene.monochrome_sprites,
            )?,
            subpixel_sprites: self.write_instance_binding(
                "subpixel_sprites_bind_group",
                instance_offset,
                &scene.subpixel_sprites,
            )?,
            polychrome_sprites: self.write_instance_binding(
                "polychrome_sprites_bind_group",
                instance_offset,
                &scene.polychrome_sprites,
            )?,
        })
    }

    fn create_texture_bind_group(
        &self,
        label: &str,
        texture_view: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let resources = self.resources();
        resources
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &resources.bind_group_layouts.texture,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(texture_view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&resources.atlas_sampler),
                    },
                ],
            })
    }

    fn prepare_texture_bind_groups(&mut self, scene: &Scene) {
        let mut texture_ids = SmallVec::<[AtlasTextureId; 8]>::new();
        for batch in scene.batches() {
            let texture_id = match batch {
                PrimitiveBatch::MonochromeSprites { texture_id, .. }
                | PrimitiveBatch::SubpixelSprites { texture_id, .. }
                | PrimitiveBatch::PolychromeSprites { texture_id, .. } => texture_id,
                _ => continue,
            };
            if !texture_ids.contains(&texture_id) {
                texture_ids.push(texture_id);
            }
        }

        self.resources_mut()
            .atlas_texture_bind_groups
            .retain(|texture_id, _| texture_ids.contains(texture_id));

        for texture_id in texture_ids {
            let Some(texture_info) = self.atlas.get_texture_info(texture_id) else {
                self.resources_mut()
                    .atlas_texture_bind_groups
                    .remove(&texture_id);
                continue;
            };
            let is_current = self
                .resources()
                .atlas_texture_bind_groups
                .get(&texture_id)
                .is_some_and(|cached| cached.texture_generation == texture_info.generation);
            if is_current {
                continue;
            }

            let bind_group =
                self.create_texture_bind_group("atlas_texture_bind_group", &texture_info.view);
            self.resources_mut().atlas_texture_bind_groups.insert(
                texture_id,
                CachedTextureBindGroup {
                    texture_generation: texture_info.generation,
                    bind_group,
                },
            );
        }
    }

    fn draw_instances(
        &self,
        instances: &InstanceBinding,
        pipeline: &wgpu::RenderPipeline,
        range: Range<u32>,
        pass: &mut wgpu::RenderPass<'_>,
    ) {
        if range.is_empty() {
            return;
        }
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &instances.bind_group, &[]);
        pass.draw(
            0..4,
            instances.first_instance + range.start..instances.first_instance + range.end,
        );
    }

    fn draw_sprites(
        &self,
        sprite_instances: &InstanceBinding,
        texture_id: AtlasTextureId,
        pipeline: &wgpu::RenderPipeline,
        range: Range<u32>,
        pass: &mut wgpu::RenderPass<'_>,
    ) -> Result<()> {
        if range.is_empty() {
            return Ok(());
        }
        let resources = self.resources();
        // The atlas has released this texture; the batch belongs to a stale
        // paint that will be replaced once its view re-renders.
        let Some(texture) = resources.atlas_texture_bind_groups.get(&texture_id) else {
            return Ok(());
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, &sprite_instances.bind_group, &[]);
        pass.set_bind_group(2, &texture.bind_group, &[]);
        pass.draw(
            0..4,
            sprite_instances.first_instance + range.start
                ..sprite_instances.first_instance + range.end,
        );
        Ok(())
    }

    unsafe fn instance_bytes<T>(instances: &[T]) -> &[u8] {
        unsafe {
            std::slice::from_raw_parts(
                instances.as_ptr() as *const u8,
                std::mem::size_of_val(instances),
            )
        }
    }

    /// The alignment of an allocation of `byte_len` bytes of `stride`-sized
    /// records, and the bytes it takes up from that aligned offset.
    fn instance_allocation_layout(&self, stride: u64, byte_len: u64) -> (u64, u64) {
        // wgpu rejects zero-sized bindings, so empty primitive arrays still
        // reserve the 16-byte minimum.
        let size = byte_len.max(16);
        if self.uses_texture_instance_data {
            // The texture transport has no binding offset: the shader indexes
            // the instance texture absolutely, so each allocation must start on
            // a whole instance (a stride multiple) and a whole texel, and must
            // end on a texel boundary so the zero padding of its final partial
            // texel cannot overlap the next allocation.
            (
                least_common_multiple(self.instance_data_alignment, stride),
                size.next_multiple_of(INSTANCE_TEXTURE_TEXEL_SIZE),
            )
        } else {
            (self.instance_data_alignment.max(1), size)
        }
    }

    /// The most space `instances` can take up, including alignment padding.
    fn instance_allocation_bound<T>(&self, instances: &[T]) -> u64 {
        let stride = (std::mem::size_of::<T>() as u64).max(1);
        let (alignment, allocation_size) =
            self.instance_allocation_layout(stride, std::mem::size_of_val(instances) as u64);
        alignment + allocation_size
    }

    /// Grows the instance data up front if `size` more bytes won't fit, so the
    /// allocations that follow land in the same buffer or texture.
    fn reserve_instance_data(&mut self, instance_offset: &mut u64, size: u64) -> Result<()> {
        if *instance_offset + size > self.instance_data_capacity {
            self.grow_instance_data(size)?;
            *instance_offset = 0;
        }
        Ok(())
    }

    fn write_instance_data<T>(
        &mut self,
        instance_offset: &mut u64,
        instances: &[T],
    ) -> Result<InstanceAllocation> {
        let data = unsafe { Self::instance_bytes(instances) };
        let stride = (std::mem::size_of::<T>() as u64).max(1);
        let (alignment, allocation_size) =
            self.instance_allocation_layout(stride, data.len() as u64);
        let mut offset = (*instance_offset).next_multiple_of(alignment);
        if offset + allocation_size > self.instance_data_capacity {
            self.grow_instance_data(allocation_size)?;
            offset = 0;
        }
        *instance_offset = offset + allocation_size;

        let first_instance = if self.uses_texture_instance_data {
            u32::try_from(offset / stride).context("instance index exceeds u32 range")?
        } else {
            0
        };

        let resources = self.resources();
        if !data.is_empty() {
            match &resources.instance_data {
                InstanceData::Storage(buffer) => resources.queue.write_buffer(buffer, offset, data),
                InstanceData::Texture { .. } => {
                    Self::write_instance_texture(resources, offset, data)
                }
            }
        }
        Ok(InstanceAllocation {
            offset,
            size: (data.len() as u64).max(16),
            first_instance,
        })
    }

    fn instance_binding_resource(
        &self,
        allocation: &InstanceAllocation,
    ) -> wgpu::BindingResource<'_> {
        match &self.resources().instance_data {
            InstanceData::Storage(buffer) => wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer,
                offset: allocation.offset,
                size: NonZeroU64::new(allocation.size),
            }),
            InstanceData::Texture { view, .. } => wgpu::BindingResource::TextureView(view),
        }
    }

    fn write_instance_binding<T>(
        &mut self,
        label: &str,
        instance_offset: &mut u64,
        instances: &[T],
    ) -> Result<InstanceBinding> {
        let allocation = self.write_instance_data(instance_offset, instances)?;
        let resources = self.resources();
        let bind_group = resources
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout: &resources.bind_group_layouts.instances,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.instance_binding_resource(&allocation),
                }],
            });
        Ok(InstanceBinding {
            bind_group,
            first_instance: allocation.first_instance,
        })
    }

    fn write_path_tiles(
        &mut self,
        scene: &Scene,
        instance_offset: &mut u64,
    ) -> Result<PathTileBinding> {
        let mut paint_data = Vec::with_capacity(scene.paths.len());
        let mut curve_data = Vec::new();
        let mut tile_data = Vec::new();
        for path in &scene.paths {
            path.append_to(&mut paint_data, &mut curve_data, &mut tile_data);
        }

        // All three arrays are bound together, so they must not be split by a
        // grow partway through.
        let reserved = self.instance_allocation_bound(&paint_data)
            + self.instance_allocation_bound(&curve_data)
            + self.instance_allocation_bound(&tile_data);
        self.reserve_instance_data(instance_offset, reserved)?;

        let paints = self.write_instance_data(instance_offset, &paint_data)?;
        let curves = self.write_instance_data(instance_offset, &curve_data)?;
        let tiles = self.write_instance_data(instance_offset, &tile_data)?;

        let resources = self.resources();
        let bind_group = if self.uses_texture_instance_data {
            resources
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("path_tiles_bind_group"),
                    layout: &resources.bind_group_layouts.path_tiles,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.instance_binding_resource(&tiles),
                    }],
                })
        } else {
            resources
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("path_tiles_bind_group"),
                    layout: &resources.bind_group_layouts.path_tiles,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: self.instance_binding_resource(&tiles),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: self.instance_binding_resource(&curves),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: self.instance_binding_resource(&paints),
                        },
                    ],
                })
        };
        Ok(PathTileBinding {
            tiles: InstanceBinding {
                bind_group,
                first_instance: tiles.first_instance,
            },
            paint_base: paints.first_instance,
            curve_base: curves.first_instance,
        })
    }

    fn write_instance_texture(resources: &WgpuResources, offset: u64, data: &[u8]) {
        let InstanceData::Texture {
            texture,
            width,
            height,
            ..
        } = &resources.instance_data
        else {
            return;
        };
        let mut byte_offset = 0usize;
        let mut texel_offset = offset / INSTANCE_TEXTURE_TEXEL_SIZE;
        while byte_offset < data.len() {
            let x = (texel_offset % u64::from(*width)) as u32;
            let y = (texel_offset / u64::from(*width)) as u32;
            if y >= *height {
                // The capacity check in write_instance_binding should make this
                // unreachable. Truncating silently would leave stale bytes in the
                // texture and draw garbage for the remaining instances.
                debug_assert!(
                    false,
                    "instance texture write out of bounds: row {y} >= height {}",
                    *height
                );
                log::error!(
                    "instance texture write out of bounds; dropping {} bytes of instance data",
                    data.len() - byte_offset
                );
                return;
            }
            let available_texels = u64::from(*width - x);
            let remaining_bytes = data.len() - byte_offset;
            let complete_texels = remaining_bytes as u64 / INSTANCE_TEXTURE_TEXEL_SIZE;
            let texels = complete_texels.min(available_texels);
            if texels > 0 {
                let byte_count = (texels * INSTANCE_TEXTURE_TEXEL_SIZE) as usize;
                resources.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture,
                        mip_level: 0,
                        origin: wgpu::Origin3d { x, y, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &data[byte_offset..byte_offset + byte_count],
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(byte_count as u32),
                        rows_per_image: None,
                    },
                    wgpu::Extent3d {
                        width: texels as u32,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                );
                byte_offset += byte_count;
                texel_offset += texels;
                continue;
            }

            let mut final_texel = [0; INSTANCE_TEXTURE_TEXEL_SIZE as usize];
            final_texel[..remaining_bytes].copy_from_slice(&data[byte_offset..]);
            resources.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x, y, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &final_texel,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(INSTANCE_TEXTURE_TEXEL_SIZE as u32),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
            );
            break;
        }
    }

    fn grow_instance_data(&mut self, required: u64) -> Result<()> {
        let capacity = (self.instance_data_capacity * 2)
            .max(required.next_power_of_two())
            .min(self.max_instance_data_size);
        anyhow::ensure!(
            capacity >= required,
            "instance data needs {required} bytes, above the maximum of {}",
            self.max_instance_data_size
        );
        anyhow::ensure!(
            capacity > self.instance_data_capacity,
            "frame instance data exceeds the {}-byte maximum",
            self.max_instance_data_size
        );
        log::debug!(
            "instance data grown from {} to {capacity}",
            self.instance_data_capacity
        );
        // Bind groups created earlier in the frame keep the previous buffer or
        // texture alive, so allocations written before the grow remain valid;
        // only subsequent writes land in the new allocation.
        let uses_texture_instance_data = self.uses_texture_instance_data;
        let resources = self.resources_mut();
        if uses_texture_instance_data {
            let max_texture_dimension = resources.device.limits().max_texture_dimension_2d;
            let (instance_data, actual_capacity) =
                Self::create_instance_texture(&resources.device, capacity, max_texture_dimension);
            resources.instance_data = instance_data;
            self.instance_data_capacity = actual_capacity;
        } else {
            resources.instance_data =
                InstanceData::Storage(resources.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("instance_buffer"),
                    size: capacity,
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }));
            self.instance_data_capacity = capacity;
        }
        Ok(())
    }
}

impl WgpuRenderer {
    /// Mark the surface as unconfigured so rendering is skipped until a new
    /// surface is provided via [`replace_surface`](Self::replace_surface).
    ///
    /// This does **not** drop the renderer — the device, queue, atlas, and
    /// pipelines stay alive.  Use this when the native window is destroyed
    /// (e.g. Android `TerminateWindow`) but you intend to re-create the
    /// surface later without losing cached atlas textures.
    pub fn unconfigure_surface(&mut self) {
        #[cfg(not(target_family = "wasm"))]
        self.shutdown_async_presenter();
        self.state = match std::mem::replace(&mut self.state, RendererState::Released) {
            RendererState::Ready { core, surface } => {
                drop(surface);
                RendererState::Unconfigured { core }
            }
            state @ (RendererState::Unconfigured { .. } | RendererState::Released) => state,
        };
    }

    /// Replace the wgpu surface with a new one (e.g. after Android destroys
    /// and recreates the native window).  Keeps the device, queue, atlas, and
    /// all pipelines intact so cached `AtlasTextureId`s remain valid.
    ///
    /// The `instance` **must** be the same [`wgpu::Instance`] that was used to
    /// create the adapter and device (i.e. from the [`WgpuContext`]).  Using a
    /// different instance will cause a "Device does not exist" panic because
    /// the wgpu device is bound to its originating instance.
    #[cfg(not(target_family = "wasm"))]
    pub fn replace_surface<W: HasWindowHandle>(
        &mut self,
        window: &W,
        config: WgpuSurfaceConfig,
        instance: &wgpu::Instance,
    ) -> anyhow::Result<()> {
        #[cfg(not(target_family = "wasm"))]
        self.shutdown_async_presenter();
        let window_handle = window
            .window_handle()
            .map_err(|e| anyhow::anyhow!("Failed to get window handle: {e}"))?;

        let surface = create_surface(instance, window_handle.as_raw())?;

        let width = (config.size.width.0 as u32).max(1);
        let height = (config.size.height.0 as u32).max(1);

        let alpha_mode = if config.transparent {
            self.transparent_alpha_mode
        } else {
            self.opaque_alpha_mode
        };
        let alpha_mode_changed = alpha_mode != self.surface_config.alpha_mode;

        self.surface_config.width = width;
        self.surface_config.height = height;
        self.surface_config.alpha_mode = alpha_mode;
        if let Some(mode) = config.preferred_present_mode {
            self.surface_config.present_mode = mode;
        }

        let mut core = match std::mem::replace(&mut self.state, RendererState::Released) {
            RendererState::Ready {
                core,
                surface: old_surface,
            } => {
                drop(old_surface);
                core
            }
            RendererState::Unconfigured { core } => core,
            RendererState::Released => {
                anyhow::bail!("Cannot replace the surface: GPU resources have been released")
            }
        };
        if alpha_mode_changed {
            core.rebuild_pipelines(self.surface_config.format, alpha_mode);
        }
        surface.configure(&core.resources.device, &self.surface_config);
        #[cfg_attr(target_family = "wasm", allow(clippy::arc_with_non_send_sync))]
        let surface = Arc::new(surface);
        self.state = RendererState::Ready { surface, core };
        #[cfg(not(target_family = "wasm"))]
        self.maybe_start_async_presenter();

        Ok(())
    }

    pub fn destroy(&mut self) {
        #[cfg(not(target_family = "wasm"))]
        self.shutdown_async_presenter();
        // Release surface-bound GPU resources eagerly so the underlying native
        // window can be destroyed before the renderer itself is dropped.
        self.state = RendererState::Released;
    }

    /// Returns true if the GPU device was lost and recovery is needed.
    pub fn device_lost(&self) -> bool {
        self.device_errors.device_lost()
    }

    /// Returns true if a redraw is needed because GPU state was cleared.
    /// Calling this method clears the flag.
    pub fn needs_redraw(&mut self) -> bool {
        std::mem::take(&mut self.needs_redraw)
    }

    /// Whether the non-blocking offscreen presenter is currently active.
    pub fn has_async_presenter(&self) -> bool {
        #[cfg(not(target_family = "wasm"))]
        {
            self.async_presenter.is_some()
        }
        #[cfg(target_family = "wasm")]
        {
            false
        }
    }

    /// Recovers from a lost GPU device by recreating the renderer with a new context.
    ///
    /// Call this after detecting `device_lost()` returns true.
    ///
    /// This method coordinates recovery across multiple windows:
    /// - The first window to call this will recreate the shared context
    /// - Subsequent windows will adopt the already-recovered context
    #[cfg(not(target_family = "wasm"))]
    pub fn recover<W>(&mut self, window: &W) -> anyhow::Result<()>
    where
        W: HasWindowHandle + HasDisplayHandle + std::fmt::Debug + Send + Sync + Clone + 'static,
    {
        #[cfg(not(target_family = "wasm"))]
        self.shutdown_async_presenter();
        let gpu_context = self.context.as_ref().expect("recover requires gpu_context");

        // Check if another window already recovered the context
        let needs_new_context = gpu_context
            .borrow()
            .as_ref()
            .is_none_or(|ctx| ctx.device_lost());

        let window_handle = window
            .window_handle()
            .map_err(|e| anyhow::anyhow!("Failed to get window handle: {e}"))?;

        let config = WgpuSurfaceConfig {
            size: gpui::Size {
                width: gpui::DevicePixels(self.surface_config.width as i32),
                height: gpui::DevicePixels(self.surface_config.height as i32),
            },
            transparent: self.surface_config.alpha_mode != wgpu::CompositeAlphaMode::Opaque,
            preferred_present_mode: Some(self.surface_config.present_mode),
        };

        let surface = if needs_new_context {
            log::warn!("GPU device lost, recreating context...");

            // Drop old resources to release Arc<Device>/Arc<Queue> and GPU resources
            self.state = RendererState::Released;
            *gpu_context.borrow_mut() = None;

            // Wait briefly for the GPU driver to stabilize, then try to
            // recreate the context without software renderers. If this fails
            // the caller should request another frame and retry — the real GPU
            // may need more time to come back (e.g. after suspend/resume).
            std::thread::sleep(std::time::Duration::from_millis(350));

            let instance = WgpuContext::instance(Some(Box::new(window.clone())));
            let surface = create_surface(&instance, window_handle.as_raw())?;
            let new_context = WgpuContext::new_rejecting_software(
                instance,
                &surface,
                &config,
                self.compositor_gpu,
            )?;
            *gpu_context.borrow_mut() = Some(new_context);
            surface
        } else {
            let ctx_ref = gpu_context.borrow();
            let instance = &ctx_ref.as_ref().unwrap().instance;
            create_surface(instance, window_handle.as_raw())?
        };

        let gpu_context = Rc::clone(gpu_context);
        let ctx_ref = gpu_context.borrow();
        let context = ctx_ref.as_ref().expect("context should exist");

        self.state = RendererState::Released;
        self.atlas.handle_device_lost(context);

        let is_bgr = self.is_bgr;
        *self = Self::new_internal(
            Some(gpu_context.clone()),
            context,
            surface,
            config,
            needs_new_context,
            self.compositor_gpu,
            self.atlas.clone(),
        )?;
        self.set_subpixel_layout(is_bgr);

        log::info!("GPU recovery complete");
        Ok(())
    }
}

#[cfg(not(target_family = "wasm"))]
impl Drop for WgpuRenderer {
    fn drop(&mut self) {
        self.shutdown_async_presenter();
    }
}

#[cfg(all(
    not(target_family = "wasm"),
    any(test, feature = "bench-support", feature = "test-support")
))]
struct HeadlessRenderTarget {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

#[cfg(all(
    not(target_family = "wasm"),
    any(test, feature = "bench-support", feature = "test-support")
))]
impl HeadlessRenderTarget {
    fn size(&self) -> Size<DevicePixels> {
        Size {
            width: DevicePixels(self.texture.width() as i32),
            height: DevicePixels(self.texture.height() as i32),
        }
    }
}

#[cfg(all(
    not(target_family = "wasm"),
    any(test, feature = "bench-support", feature = "test-support")
))]
pub struct WgpuHeadlessRenderer {
    context: WgpuContext,
    core: WgpuRendererCore,
    render_target: Option<HeadlessRenderTarget>,
    observed_error_generation: u64,
    /// `None` when the device supports neither timestamp nor pipeline statistics queries.
    #[cfg(feature = "bench-support")]
    gpu_frame_profiler: Option<GpuFrameProfiler>,
}

/// Measures frames submitted by `render_scene` with GPU queries: a start and end
/// timestamp and the vertex and fragment shader invocations of each render pass,
/// summed per frame.
///
/// Query sets are added as frames are submitted, so rendering never waits on the
/// GPU; all pending queries are resolved and read back when stats are taken.
#[cfg(all(not(target_family = "wasm"), feature = "bench-support"))]
struct GpuFrameProfiler {
    device: wgpu::Device,
    nanoseconds_per_tick: f64,
    /// `None` when the device doesn't support timestamp queries.
    timestamps: Option<QueryPool>,
    /// `None` when the device doesn't support pipeline statistics queries.
    pass_statistics: Option<QueryPool>,
    /// How many render passes each pending frame recorded.
    passes_per_frame: Vec<u32>,
}

#[cfg(all(not(target_family = "wasm"), feature = "bench-support"))]
impl GpuFrameProfiler {
    /// Results are written in flag declaration order: vertex, then fragment.
    const PASS_STATISTICS: wgpu::PipelineStatisticsTypes =
        wgpu::PipelineStatisticsTypes::VERTEX_SHADER_INVOCATIONS
            .union(wgpu::PipelineStatisticsTypes::FRAGMENT_SHADER_INVOCATIONS);

    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        let features = device.features();
        let nanoseconds_per_tick = f64::from(queue.get_timestamp_period());
        let timestamps = (features.contains(wgpu::Features::TIMESTAMP_QUERY)
            && nanoseconds_per_tick > 0.0
            && nanoseconds_per_tick.is_finite())
        .then(|| QueryPool::new(wgpu::QueryType::Timestamp));
        let pass_statistics = features
            .contains(wgpu::Features::PIPELINE_STATISTICS_QUERY)
            .then(|| QueryPool::new(wgpu::QueryType::PipelineStatistics(Self::PASS_STATISTICS)));
        if timestamps.is_none() && pass_statistics.is_none() {
            return None;
        }
        Some(Self {
            device: device.clone(),
            nanoseconds_per_tick,
            timestamps,
            pass_statistics,
            passes_per_frame: Vec::new(),
        })
    }

    fn take_stats(&mut self, queue: &wgpu::Queue) -> anyhow::Result<gpui::GpuStats> {
        let mut stats = gpui::GpuStats::default();
        let passes_per_frame = std::mem::take(&mut self.passes_per_frame);
        if let Some(timestamps) = &mut self.timestamps {
            let values = timestamps.read(&self.device, queue)?;
            let mut passes = values.chunks_exact(2);
            for pass_count in &passes_per_frame {
                let ticks: u64 = passes
                    .by_ref()
                    .take(*pass_count as usize)
                    .map(|pass| pass[1].saturating_sub(pass[0]))
                    .sum();
                stats.frame_times.push(std::time::Duration::from_nanos(
                    (ticks as f64 * self.nanoseconds_per_tick) as u64,
                ));
            }
        }
        if let Some(pass_statistics) = &mut self.pass_statistics {
            let values = pass_statistics.read(&self.device, queue)?;
            let mut passes = values.chunks_exact(2);
            for pass_count in &passes_per_frame {
                let (vertex, fragment) = passes
                    .by_ref()
                    .take(*pass_count as usize)
                    .fold((0, 0), |(vertex, fragment), pass| {
                        (vertex + pass[0], fragment + pass[1])
                    });
                stats.vertex_shader_invocations.push(vertex);
                stats.fragment_shader_invocations.push(fragment);
            }
        }
        Ok(stats)
    }
}

#[cfg(all(not(target_family = "wasm"), feature = "bench-support"))]
impl FrameQueries for GpuFrameProfiler {
    fn timestamp_writes(&mut self) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        if let Some(passes) = self.passes_per_frame.last_mut() {
            *passes += 1;
        }
        let timestamps = self.timestamps.as_mut()?;
        let (query_set, start_index) = timestamps.reserve(&self.device, 2);
        Some(wgpu::RenderPassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: Some(start_index),
            end_of_pass_write_index: Some(start_index + 1),
        })
    }

    fn pass_began(&mut self, pass: &mut wgpu::RenderPass<'_>) {
        if let Some(pass_statistics) = &mut self.pass_statistics {
            let (query_set, query_index) = pass_statistics.reserve(&self.device, 1);
            pass.begin_pipeline_statistics_query(query_set, query_index);
        }
    }

    fn pass_ending(&mut self, pass: &mut wgpu::RenderPass<'_>) {
        if self.pass_statistics.is_some() {
            pass.end_pipeline_statistics_query();
        }
    }
}

/// Query sets of one type, filled in order and read back all at once.
#[cfg(all(not(target_family = "wasm"), feature = "bench-support"))]
struct QueryPool {
    ty: wgpu::QueryType,
    sets: Vec<wgpu::QuerySet>,
    reserved: u32,
}

#[cfg(all(not(target_family = "wasm"), feature = "bench-support"))]
impl QueryPool {
    const QUERIES_PER_SET: u32 = wgpu::QUERY_SET_MAX_QUERIES;

    fn new(ty: wgpu::QueryType) -> Self {
        Self {
            ty,
            sets: Vec::new(),
            reserved: 0,
        }
    }

    /// Reserves `count` consecutive queries in one query set, returning the set and
    /// the first query's index. `count` must divide `QUERIES_PER_SET`.
    fn reserve(&mut self, device: &wgpu::Device, count: u32) -> (&wgpu::QuerySet, u32) {
        debug_assert_eq!(Self::QUERIES_PER_SET % count, 0);
        let set_index = (self.reserved / Self::QUERIES_PER_SET) as usize;
        if set_index == self.sets.len() {
            self.sets
                .push(device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("gpu_frame_profiler_queries"),
                    ty: self.ty,
                    count: Self::QUERIES_PER_SET,
                }));
        }
        let query_index = self.reserved % Self::QUERIES_PER_SET;
        self.reserved += count;
        (&self.sets[set_index], query_index)
    }

    /// Waits for every query reserved since the last call and returns their
    /// values in reservation order.
    fn read(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) -> anyhow::Result<Vec<u64>> {
        let reserved = std::mem::take(&mut self.reserved);
        if reserved == 0 {
            return Ok(Vec::new());
        }
        let values_per_query = match self.ty {
            wgpu::QueryType::PipelineStatistics(types) => types.bits().count_ones(),
            _ => 1,
        };
        let bytes_per_query = u64::from(values_per_query) * std::mem::size_of::<u64>() as u64;
        let size = u64::from(reserved) * bytes_per_query;
        let resolve_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gpu_frame_profiler_resolve"),
            size,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readback_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("gpu_frame_profiler_readback"),
            size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("gpu_frame_profiler_encoder"),
        });
        let mut remaining = reserved;
        for (index, query_set) in self.sets.iter().enumerate() {
            if remaining == 0 {
                break;
            }
            let queries = remaining.min(Self::QUERIES_PER_SET);
            let offset = index as u64 * u64::from(Self::QUERIES_PER_SET) * bytes_per_query;
            encoder.resolve_query_set(query_set, 0..queries, &resolve_buffer, offset);
            remaining -= queries;
        }
        encoder.copy_buffer_to_buffer(&resolve_buffer, 0, &readback_buffer, 0, size);
        let submission = queue.submit(std::iter::once(encoder.finish()));
        let (sender, receiver) = std::sync::mpsc::channel();
        readback_buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                sender.send(result).ok();
            });
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(std::time::Duration::from_secs(30)),
            })
            .context("waiting for GPU frame queries")?;
        receiver
            .recv_timeout(std::time::Duration::from_secs(30))
            .context("receiving GPU frame queries")?
            .context("mapping GPU frame queries")?;
        let mapped = readback_buffer.slice(..).get_mapped_range()?;
        Ok(bytemuck::cast_slice(&mapped).to_vec())
    }
}

#[cfg(all(
    not(target_family = "wasm"),
    any(test, feature = "bench-support", feature = "test-support")
))]
impl WgpuHeadlessRenderer {
    pub fn new() -> anyhow::Result<Self> {
        let (context, target_format) = WgpuContext::new_headless()?;
        // The device may be shared with earlier renderers; observe only errors raised from
        // here on, including any while this renderer builds its pipelines.
        let observed_error_generation = context.errors().current_generation();
        #[cfg(feature = "bench-support")]
        let gpu_frame_profiler = GpuFrameProfiler::new(&context.device, &context.queue);
        let atlas = Arc::new(WgpuAtlas::from_context(&context));
        let core = WgpuRendererCore::new(
            &context,
            atlas,
            target_format,
            wgpu::CompositeAlphaMode::Opaque,
        );

        Ok(Self {
            context,
            core,
            render_target: None,
            observed_error_generation,
            #[cfg(feature = "bench-support")]
            gpu_frame_profiler,
        })
    }

    fn ensure_render_target(&mut self, size: Size<DevicePixels>) -> anyhow::Result<()> {
        anyhow::ensure!(
            size.width.0 > 0 && size.height.0 > 0,
            "invalid headless render target size: {size:?}"
        );
        anyhow::ensure!(
            size.width.0 as u32 <= self.core.max_texture_size
                && size.height.0 as u32 <= self.core.max_texture_size,
            "headless render target size {size:?} exceeds maximum texture dimension {}",
            self.core.max_texture_size
        );
        if self
            .render_target
            .as_ref()
            .is_some_and(|target| target.size() == size)
        {
            return Ok(());
        }

        let texture = self
            .core
            .resources
            .device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("headless_render_target"),
                size: wgpu::Extent3d {
                    width: size.width.0 as u32,
                    height: size.height.0 as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.core.target_format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.render_target = Some(HeadlessRenderTarget { texture, view });
        Ok(())
    }

    fn check_gpu_errors(&mut self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.context.device_lost(),
            "GPU device was lost during headless rendering"
        );
        if let Some(error) = self
            .context
            .errors()
            .observe_error(&mut self.observed_error_generation)
        {
            anyhow::bail!("GPU error during headless rendering: {error}");
        }
        Ok(())
    }

    fn render(
        &mut self,
        scene: &Scene,
        size: Size<DevicePixels>,
        time_on_gpu: bool,
    ) -> anyhow::Result<()> {
        self.check_gpu_errors()?;
        self.ensure_render_target(size)?;
        let (target_texture, view) = {
            let target = self
                .render_target
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("Headless render target was not created"))?;
            (target.texture.clone(), target.view.clone())
        };
        #[cfg(feature = "bench-support")]
        let recorded_frame = self.gpu_frame_profiler.is_some() && time_on_gpu;
        #[cfg(feature = "bench-support")]
        let queries = self
            .gpu_frame_profiler
            .as_mut()
            .filter(|_| time_on_gpu)
            .map(|profiler| {
                profiler.passes_per_frame.push(0);
                profiler as &mut (dyn FrameQueries + 'static)
            });
        #[cfg(not(feature = "bench-support"))]
        let queries = {
            _ = time_on_gpu;
            None
        };
        let result = self.core.render_frame(
            scene,
            Some(&target_texture),
            &view,
            size,
            wgpu::Color::BLACK,
            queries,
        );
        #[cfg(feature = "bench-support")]
        if result.is_err() && recorded_frame {
            if let Some(profiler) = &mut self.gpu_frame_profiler {
                profiler.passes_per_frame.pop();
            }
        }
        result?;
        Ok(())
    }

    /// Copies the current render target back to the CPU. Dimensions come from the
    /// target texture itself, so the copy can never disagree with what was rendered.
    fn read_image(&mut self) -> anyhow::Result<image::RgbaImage> {
        let target = self
            .render_target
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("Headless render target was not created"))?;
        let width = target.texture.width();
        let height = target.texture.height();
        let bytes_per_row = width
            .checked_mul(4)
            .ok_or_else(|| anyhow::anyhow!("Headless render target row size overflowed"))?;
        let padded_bytes_per_row = bytes_per_row
            .checked_next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
            .ok_or_else(|| anyhow::anyhow!("Headless padded row size overflowed"))?;
        let buffer_size = u64::from(padded_bytes_per_row)
            .checked_mul(u64::from(height))
            .ok_or_else(|| anyhow::anyhow!("Headless readback buffer size overflowed"))?;
        anyhow::ensure!(
            buffer_size <= self.core.resources.device.limits().max_buffer_size,
            "Headless readback buffer size {buffer_size} exceeds maximum buffer size {}",
            self.core.resources.device.limits().max_buffer_size
        );
        let readback_buffer = self
            .core
            .resources
            .device
            .create_buffer(&wgpu::BufferDescriptor {
                label: Some("headless_readback_buffer"),
                size: buffer_size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
        let mut encoder =
            self.core
                .resources
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("headless_readback_encoder"),
                });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback_buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        let submission = self
            .core
            .resources
            .queue
            .submit(std::iter::once(encoder.finish()));
        let (sender, receiver) = std::sync::mpsc::channel();
        readback_buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                if sender.send(result).is_err() {
                    log::error!("Headless readback receiver was dropped before mapping completed");
                }
            });
        self.core
            .resources
            .device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(submission),
                timeout: Some(std::time::Duration::from_secs(30)),
            })
            .map_err(|error| anyhow::anyhow!("Failed to wait for headless rendering: {error}"))?;
        receiver
            .recv_timeout(std::time::Duration::from_secs(30))
            .map_err(|error| anyhow::anyhow!("Failed to receive headless mapping result: {error}"))?
            .map_err(|error| anyhow::anyhow!("Failed to map headless readback buffer: {error}"))?;
        self.check_gpu_errors()?;

        let mapped_data = readback_buffer.slice(..).get_mapped_range()?;
        let pixel_capacity = usize::try_from(u64::from(bytes_per_row) * u64::from(height))
            .map_err(|_| anyhow::anyhow!("Headless image size exceeds addressable memory"))?;
        let mut pixels = Vec::with_capacity(pixel_capacity);
        for row in mapped_data
            .chunks_exact(padded_bytes_per_row as usize)
            .take(height as usize)
        {
            pixels.extend_from_slice(&row[..bytes_per_row as usize]);
        }
        drop(mapped_data);
        readback_buffer.unmap();

        if self.core.target_format == wgpu::TextureFormat::Bgra8Unorm {
            for pixel in pixels.chunks_exact_mut(4) {
                pixel.swap(0, 2);
            }
        }

        image::RgbaImage::from_raw(width, height, pixels)
            .ok_or_else(|| anyhow::anyhow!("Failed to create image from headless pixel data"))
    }
}

#[cfg(all(
    not(target_family = "wasm"),
    any(test, feature = "bench-support", feature = "test-support")
))]
impl gpui::PlatformHeadlessRenderer for WgpuHeadlessRenderer {
    fn render_scene_to_image(
        &mut self,
        scene: &Scene,
        size: Size<DevicePixels>,
    ) -> anyhow::Result<image::RgbaImage> {
        self.render(scene, size, false)?;
        self.read_image()
    }

    fn render_scene(&mut self, scene: &Scene, size: Size<DevicePixels>) -> anyhow::Result<()> {
        self.render(scene, size, true)
    }

    fn sprite_atlas(&self) -> Arc<dyn gpui::PlatformAtlas> {
        self.core.atlas.clone()
    }

    #[cfg(feature = "bench-support")]
    fn take_gpu_stats(&mut self) -> anyhow::Result<gpui::GpuStats> {
        let Some(profiler) = &mut self.gpu_frame_profiler else {
            return Err(gpui::GpuStatsUnsupported.into());
        };
        let stats = profiler.take_stats(&self.context.queue)?;
        self.check_gpu_errors()?;
        Ok(stats)
    }
}

/// GPU queries a benchmark records around each render pass of a frame.
trait FrameQueries {
    /// Called before each render pass begins, for the pass's timestamp writes.
    fn timestamp_writes(&mut self) -> Option<wgpu::RenderPassTimestampWrites<'_>>;

    /// Called right after each of the frame's render passes begins.
    fn pass_began(&mut self, pass: &mut wgpu::RenderPass<'_>);

    /// Called right before each of the frame's render passes ends.
    fn pass_ending(&mut self, pass: &mut wgpu::RenderPass<'_>);
}

fn instance_range(range: Range<usize>) -> Range<u32> {
    range.start as u32..range.end as u32
}

#[cfg(not(target_family = "wasm"))]
fn create_surface(
    instance: &wgpu::Instance,
    raw_window_handle: raw_window_handle::RawWindowHandle,
) -> anyhow::Result<wgpu::Surface<'static>> {
    unsafe {
        instance
            .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                // Fall back to the display handle already provided via InstanceDescriptor::display.
                raw_display_handle: None,
                raw_window_handle,
            })
            .map_err(|e| anyhow::anyhow!("{e}"))
    }
}

struct RenderingParameters {
    gamma_ratios: [f32; 4],
    grayscale_enhanced_contrast: f32,
    subpixel_enhanced_contrast: f32,
}

impl RenderingParameters {
    fn new() -> Self {
        use std::env;

        let gamma = env::var("ZED_FONTS_GAMMA")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.8_f32)
            .clamp(1.0, 2.2);
        let gamma_ratios = get_gamma_correction_ratios(gamma);

        let grayscale_enhanced_contrast = env::var("ZED_FONTS_GRAYSCALE_ENHANCED_CONTRAST")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1.0_f32)
            .max(0.0);

        let subpixel_enhanced_contrast = env::var("ZED_FONTS_SUBPIXEL_ENHANCED_CONTRAST")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.5_f32)
            .max(0.0);

        Self {
            gamma_ratios,
            grayscale_enhanced_contrast,
            subpixel_enhanced_contrast,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{
        BorderStyle, ColorSpace, ContentMask, Corners, Edges, Hsla, MonochromeSprite, PathCurve,
        PathPaint, PathTile, Point, PolychromeSprite, Quad, Shadow, Size, SubpixelSprite,
        Underline, linear_color_stop, linear_gradient,
    };
    #[cfg(target_os = "linux")]
    use gpui::{DevicePixels, PlatformHeadlessRenderer, Scene};

    #[cfg(target_os = "linux")]
    fn device_size(width: i32, height: i32) -> Size<DevicePixels> {
        Size {
            width: DevicePixels(width),
            height: DevicePixels(height),
        }
    }

    #[cfg(target_os = "linux")]
    fn solid_quad(x: f32, y: f32, width: f32, height: f32, color: Hsla) -> Quad {
        let bounds = Bounds {
            origin: Point {
                x: x.into(),
                y: y.into(),
            },
            size: Size {
                width: width.into(),
                height: height.into(),
            },
        };
        Quad {
            order: 0,
            border_style: BorderStyle::Solid,
            bounds,
            content_mask: ContentMask { bounds },
            background: color.into(),
            border_color: color,
            corner_radii: Corners::default(),
            border_widths: Edges::default(),
        }
    }

    /// Channels are compared with a small tolerance so the assertions hold across
    /// drivers without pinning exact rasterizer output.
    #[cfg(target_os = "linux")]
    fn assert_pixel(image: &image::RgbaImage, x: u32, y: u32, expected: [u8; 4]) {
        let actual = image.get_pixel(x, y).0;
        assert!(
            actual
                .iter()
                .zip(expected)
                .all(|(actual, expected)| actual.abs_diff(expected) <= 3),
            "pixel ({x}, {y}) was {actual:?}, expected {expected:?}"
        );
    }

    #[cfg(target_os = "linux")]
    const RED: [u8; 4] = [255, 0, 0, 255];
    #[cfg(target_os = "linux")]
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    #[cfg(target_os = "linux")]
    const BLACK: [u8; 4] = [0, 0, 0, 255];

    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_draws_quads_with_distinct_colors() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let mut scene = Scene::default();
        scene.insert_primitive(solid_quad(0.0, 0.0, 32.0, 32.0, gpui::red()));
        scene.insert_primitive(solid_quad(32.0, 0.0, 32.0, 32.0, gpui::blue()));
        scene.finish();

        let image = renderer.render_scene_to_image(&scene, device_size(64, 32))?;
        assert_eq!(image.dimensions(), (64, 32));
        assert_pixel(&image, 8, 16, RED);
        assert_pixel(&image, 24, 16, RED);
        assert_pixel(&image, 40, 16, BLUE);
        assert_pixel(&image, 56, 16, BLUE);
        Ok(())
    }

    #[cfg(all(target_os = "linux", feature = "bench-support"))]
    #[test]
    fn headless_renderer_measures_each_rendered_frame_on_the_gpu() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let Some(profiler) = &renderer.gpu_frame_profiler else {
            assert!(renderer.take_gpu_stats().is_err());
            return Ok(());
        };
        let has_timestamps = profiler.timestamps.is_some();
        let has_pass_statistics = profiler.pass_statistics.is_some();

        let mut quad_scene = Scene::default();
        quad_scene.insert_primitive(solid_quad(0.0, 0.0, 32.0, 32.0, gpui::red()));
        quad_scene.finish();

        let mut builder = gpui::PathBuilder::fill();
        builder.move_to(gpui::point(gpui::px(0.), gpui::px(0.)));
        builder.line_to(gpui::point(gpui::px(16.), gpui::px(0.)));
        builder.line_to(gpui::point(gpui::px(16.), gpui::px(16.)));
        builder.close();
        let path = builder.build()?;
        let content_mask = ContentMask {
            bounds: gpui::Bounds {
                origin: gpui::point(gpui::px(0.), gpui::px(0.)),
                size: gpui::size(gpui::px(32.), gpui::px(32.)),
            },
        };
        let mut path_scene = Scene::default();
        path_scene.insert_primitive(solid_quad(0.0, 0.0, 32.0, 32.0, gpui::red()));
        path_scene.insert_primitive(PaintedPath::new(
            path,
            1.,
            content_mask,
            gpui::blue().into(),
        ));
        path_scene.finish();

        // More frames than one query set holds, to cover adding query sets.
        let frame_count = QueryPool::QUERIES_PER_SET as usize + 3;
        for frame in 0..frame_count {
            let scene = if frame % 2 == 0 {
                &quad_scene
            } else {
                &path_scene
            };
            renderer.render_scene(scene, device_size(32, 32))?;
        }
        renderer.render_scene_to_image(&quad_scene, device_size(32, 32))?;

        let stats = renderer.take_gpu_stats()?;
        let expected_frames = |supported: bool| if supported { frame_count } else { 0 };
        assert_eq!(stats.frame_times.len(), expected_frames(has_timestamps));
        assert_eq!(
            stats.fragment_shader_invocations.len(),
            expected_frames(has_pass_statistics)
        );
        // Invocations are deterministic, and adding a path draws more fragments.
        for (frame, invocations) in stats.fragment_shader_invocations.iter().enumerate() {
            assert_eq!(invocations, &stats.fragment_shader_invocations[frame % 2]);
        }
        if let [quad_frame, path_frame, ..] = stats.fragment_shader_invocations.as_slice() {
            assert!(path_frame > quad_frame && *quad_frame > 0);
        }

        assert!(renderer.take_gpu_stats()?.frame_times.is_empty());
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_captures_each_requested_size() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let mut scene = Scene::default();
        scene.insert_primitive(solid_quad(2.0, 2.0, 4.0, 3.0, gpui::red()));
        scene.finish();

        // 13 px rows are 52 bytes, forcing readback to strip copy-row padding.
        let image = renderer.render_scene_to_image(&scene, device_size(13, 7))?;
        assert_eq!(image.dimensions(), (13, 7));
        assert_pixel(&image, 0, 0, BLACK);
        assert_pixel(&image, 3, 3, RED);
        assert_pixel(&image, 12, 6, BLACK);

        let image = renderer.render_scene_to_image(&scene, device_size(17, 9))?;
        assert_eq!(image.dimensions(), (17, 9));
        assert_pixel(&image, 3, 3, RED);
        assert_pixel(&image, 16, 8, BLACK);

        let image = renderer.render_scene_to_image(&Scene::default(), device_size(13, 7))?;
        assert_eq!(image.dimensions(), (13, 7));
        assert!(image.pixels().all(|pixel| pixel.0 == BLACK));
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_reuses_target_for_same_size() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let target_texture = |renderer: &WgpuHeadlessRenderer| {
            renderer
                .render_target
                .as_ref()
                .map(|target| target.texture.clone())
        };

        renderer.render_scene(&Scene::default(), device_size(16, 16))?;
        let first = target_texture(&renderer);
        assert!(first.is_some());

        renderer.render_scene(&Scene::default(), device_size(16, 16))?;
        assert_eq!(target_texture(&renderer), first);

        renderer.render_scene(&Scene::default(), device_size(16, 17))?;
        assert_ne!(target_texture(&renderer), first);
        Ok(())
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn headless_renderer_rejects_invalid_sizes() -> anyhow::Result<()> {
        let mut renderer = WgpuHeadlessRenderer::new()?;
        let too_large = renderer.core.max_texture_size as i32 + 1;

        for size in [
            device_size(0, 8),
            device_size(8, 0),
            device_size(-1, 8),
            device_size(too_large, 8),
        ] {
            assert!(
                renderer.render_scene(&Scene::default(), size).is_err(),
                "{size:?} should be rejected"
            );
            assert!(
                renderer
                    .render_scene_to_image(&Scene::default(), size)
                    .is_err(),
                "{size:?} should be rejected"
            );
        }

        // Rejection must leave the renderer usable.
        let image = renderer.render_scene_to_image(&Scene::default(), device_size(4, 4))?;
        assert_eq!(image.dimensions(), (4, 4));
        Ok(())
    }

    #[test]
    fn webgl_shader_is_valid_wgsl_without_storage_buffers() {
        assert!(!WEBGL_SHADERS.contains("var<storage"));
        validate_wgsl(WEBGL_SHADERS, naga::valid::Capabilities::empty());
    }

    #[test]
    fn storage_buffer_shader_is_valid_wgsl() {
        validate_wgsl(STORAGE_BUFFER_SHADERS, naga::valid::Capabilities::empty());
    }

    #[test]
    fn subpixel_storage_buffer_shader_is_valid_wgsl() {
        validate_wgsl(
            SUBPIXEL_STORAGE_BUFFER_SHADERS,
            naga::valid::Capabilities::DUAL_SOURCE_BLENDING,
        );
    }

    #[test]
    fn subpixel_webgl_shader_is_valid_wgsl_without_storage_buffers() {
        assert!(!SUBPIXEL_WEBGL_SHADERS.contains("var<storage"));
        validate_wgsl(
            SUBPIXEL_WEBGL_SHADERS,
            naga::valid::Capabilities::DUAL_SOURCE_BLENDING,
        );
    }

    #[test]
    fn backdrop_blur_shader_is_valid_wgsl() {
        assert!(!BACKDROP_BLUR_SHADERS.contains("var<storage"));
        validate_wgsl(BACKDROP_BLUR_SHADERS, naga::valid::Capabilities::empty());
    }

    #[test]
    fn backdrop_blur_uniform_sizes_are_16_byte_aligned() {
        assert_eq!(std::mem::size_of::<BackdropBlurPassParams>(), 48);
        assert_eq!(std::mem::size_of::<BackdropBlurPassParams>() % 16, 0);
        assert_eq!(std::mem::size_of::<BackdropBlurCompositeParams>(), 96);
        assert_eq!(std::mem::size_of::<BackdropBlurCompositeParams>() % 16, 0);
    }

    #[test]
    fn backdrop_blur_plan_computes_levels_offsets_and_clipping() {
        let make_blur = |blur_radius: f32, bounds: Bounds<ScaledPixels>, mask: Bounds<ScaledPixels>| {
            BackdropBlur {
                order: 0,
                blur_radius: ScaledPixels(blur_radius),
                saturation: 1.2,
                pad: 0,
                bounds,
                corner_radii: Corners::default(),
                content_mask: ContentMask { bounds: mask },
            }
        };
        let rect = |x: f32, y: f32, w: f32, h: f32| Bounds {
            origin: Point {
                x: ScaledPixels(x),
                y: ScaledPixels(y),
            },
            size: Size {
                width: ScaledPixels(w),
                height: ScaledPixels(h),
            },
        };

        let mut bytes = Vec::new();
        let stride = 256u64;

        // Completely clipped out -> skipped without writing uniforms
        let skipped = WgpuRendererCore::plan_backdrop_blur(
            &make_blur(12.0, rect(10.0, 10.0, 40.0, 40.0), rect(60.0, 10.0, 40.0, 40.0)),
            200,
            200,
            stride,
            &mut bytes,
        )
        .unwrap();
        assert!(skipped.is_none());
        assert!(bytes.is_empty());

        // radius <= 12 -> 1 level (1 down + 0 up + 1 composite = 2 slots)
        let p1 = WgpuRendererCore::plan_backdrop_blur(
            &make_blur(12.0, rect(20.0, 20.0, 60.0, 40.0), rect(0.0, 0.0, 200.0, 200.0)),
            200,
            200,
            stride,
            &mut bytes,
        )
        .unwrap()
        .unwrap();
        assert_eq!(p1.levels, 1);
        assert_eq!(p1.downsample_offsets[0], 0);
        assert_eq!(p1.composite_offset, 256);
        assert_eq!(bytes.len(), 512);

        // 12 < radius <= 32 -> 2 levels (2 down + 1 up + 1 composite = 4 slots)
        let p2 = WgpuRendererCore::plan_backdrop_blur(
            &make_blur(24.0, rect(20.0, 20.0, 60.0, 40.0), rect(0.0, 0.0, 200.0, 200.0)),
            200,
            200,
            stride,
            &mut bytes,
        )
        .unwrap()
        .unwrap();
        assert_eq!(p2.levels, 2);
        assert_eq!(p2.downsample_offsets[0], 512);
        assert_eq!(p2.downsample_offsets[1], 768);
        assert_eq!(p2.upsample_offsets[0], 1024);
        assert_eq!(p2.composite_offset, 1280);
        assert_eq!(bytes.len(), 1536);

        // radius > 32 -> 3 levels (3 down + 2 up + 1 composite = 6 slots)
        let p3 = WgpuRendererCore::plan_backdrop_blur(
            &make_blur(48.0, rect(20.0, 20.0, 60.0, 40.0), rect(0.0, 0.0, 200.0, 200.0)),
            200,
            200,
            stride,
            &mut bytes,
        )
        .unwrap()
        .unwrap();
        assert_eq!(p3.levels, 3);
        assert_eq!(p3.downsample_offsets[0], 1536);
        assert_eq!(p3.downsample_offsets[1], 1792);
        assert_eq!(p3.downsample_offsets[2], 2048);
        assert_eq!(p3.upsample_offsets[1], 2304);
        assert_eq!(p3.upsample_offsets[0], 2560);
        assert_eq!(p3.composite_offset, 2816);
        assert_eq!(bytes.len(), 3072);
    }

    fn validate_wgsl(source: &str, capabilities: naga::valid::Capabilities) {
        let module = naga::front::wgsl::parse_str(source).expect("shader should parse");
        naga::valid::Validator::new(naga::valid::ValidationFlags::all(), capabilities)
            .validate(&module)
            .expect("shader should validate");
    }

    #[test]
    fn webgl_record_sizes_match_shader_word_strides() {
        assert_eq!(std::mem::size_of::<Quad>(), 40 * 4);
        assert_eq!(std::mem::size_of::<Shadow>(), 28 * 4);
        assert_eq!(std::mem::size_of::<PathTile>(), 14 * 4);
        assert_eq!(std::mem::size_of::<PathCurve>(), 10 * 4);
        assert_eq!(std::mem::size_of::<PathPaint>(), 28 * 4);
        assert_eq!(std::mem::size_of::<Underline>(), 16 * 4);
        assert_eq!(std::mem::size_of::<MonochromeSprite>(), 28 * 4);
        assert_eq!(std::mem::size_of::<SubpixelSprite>(), 28 * 4);
        assert_eq!(std::mem::size_of::<PolychromeSprite>(), 24 * 4);
    }

    #[test]
    fn webgl_quad_layout_matches_fixed_decoder() {
        let quad = Quad {
            order: 41,
            border_style: BorderStyle::Dashed,
            bounds: Bounds {
                origin: Point {
                    x: 1.0.into(),
                    y: 2.0.into(),
                },
                size: Size {
                    width: 3.0.into(),
                    height: 4.0.into(),
                },
            },
            content_mask: ContentMask {
                bounds: Bounds {
                    origin: Point {
                        x: 5.0.into(),
                        y: 6.0.into(),
                    },
                    size: Size {
                        width: 7.0.into(),
                        height: 8.0.into(),
                    },
                },
            },
            background: linear_gradient(
                11.0,
                linear_color_stop(
                    Hsla {
                        h: 12.0,
                        s: 13.0,
                        l: 14.0,
                        a: 15.0,
                    },
                    16.0,
                ),
                linear_color_stop(
                    Hsla {
                        h: 17.0,
                        s: 18.0,
                        l: 19.0,
                        a: 20.0,
                    },
                    21.0,
                ),
            )
            .color_space(ColorSpace::Oklab),
            border_color: Hsla {
                h: 22.0,
                s: 23.0,
                l: 24.0,
                a: 25.0,
            },
            corner_radii: Corners {
                top_left: 26.0.into(),
                top_right: 27.0.into(),
                bottom_right: 28.0.into(),
                bottom_left: 29.0.into(),
            },
            border_widths: Edges {
                top: 30.0.into(),
                right: 31.0.into(),
                bottom: 32.0.into(),
                left: 33.0.into(),
            },
        };

        let bytes = unsafe { WgpuRendererCore::instance_bytes(std::slice::from_ref(&quad)) };
        let words: &[u32] = bytemuck::cast_slice(bytes);
        assert_eq!(
            words,
            &[
                41,
                1,
                1.0_f32.to_bits(),
                2.0_f32.to_bits(),
                3.0_f32.to_bits(),
                4.0_f32.to_bits(),
                5.0_f32.to_bits(),
                6.0_f32.to_bits(),
                7.0_f32.to_bits(),
                8.0_f32.to_bits(),
                1,
                1,
                0,
                0,
                0,
                0,
                11.0_f32.to_bits(),
                12.0_f32.to_bits(),
                13.0_f32.to_bits(),
                14.0_f32.to_bits(),
                15.0_f32.to_bits(),
                16.0_f32.to_bits(),
                17.0_f32.to_bits(),
                18.0_f32.to_bits(),
                19.0_f32.to_bits(),
                20.0_f32.to_bits(),
                21.0_f32.to_bits(),
                0,
                22.0_f32.to_bits(),
                23.0_f32.to_bits(),
                24.0_f32.to_bits(),
                25.0_f32.to_bits(),
                26.0_f32.to_bits(),
                27.0_f32.to_bits(),
                28.0_f32.to_bits(),
                29.0_f32.to_bits(),
                30.0_f32.to_bits(),
                31.0_f32.to_bits(),
                32.0_f32.to_bits(),
                33.0_f32.to_bits(),
            ]
        );
    }

    #[test]
    fn env_bool_and_frame_latency_parsing() {
        assert!(!parse_env_bool(""));
        assert!(!parse_env_bool("0"));
        assert!(!parse_env_bool("false"));
        assert!(!parse_env_bool("FALSE"));
        assert!(!parse_env_bool("off"));
        assert!(!parse_env_bool(" no "));
        assert!(parse_env_bool("1"));
        assert!(parse_env_bool("true"));
        assert!(parse_env_bool("yes"));

        assert!(!resolve_async_present_enabled(None, false));
        assert!(resolve_async_present_enabled(None, true));
        assert!(!resolve_async_present_enabled(Some("0"), true));
        assert!(!resolve_async_present_enabled(Some("false"), true));
        assert!(resolve_async_present_enabled(Some("1"), false));

        assert_eq!(parse_frame_latency(None), 2);
        assert_eq!(parse_frame_latency(Some("0")), 1);
        assert_eq!(parse_frame_latency(Some(" 3 ")), 3);
        assert_eq!(parse_frame_latency(Some("invalid")), 2);
    }

    #[cfg(not(target_family = "wasm"))]
    #[test]
    fn async_presenter_shared_cancellation_and_recoverable_status() {
        let shared = Arc::new(AsyncPresenterShared::new(2));
        match shared.wait_for_free_slot(std::time::Duration::from_millis(50)) {
            SlotWaitResult::Slot(slot) => assert_eq!(slot, 0),
            _ => panic!("expected first free slot"),
        }
        match shared.wait_for_free_slot(std::time::Duration::from_millis(50)) {
            SlotWaitResult::Slot(slot) => assert_eq!(slot, 1),
            _ => panic!("expected second free slot"),
        }
        // All slots busy -> transient timeout without poisoning state.
        assert!(matches!(
            shared.wait_for_free_slot(std::time::Duration::from_millis(5)),
            SlotWaitResult::TimedOut
        ));

        // Returning a slot unblocks waiting callers.
        shared.return_slot(1);
        assert!(matches!(
            shared.wait_for_free_slot(std::time::Duration::from_millis(50)),
            SlotWaitResult::Slot(1)
        ));

        // Recoverable status is surfaced cleanly before exit.
        shared.set_status(AsyncPresentStatus::NeedsReconfigure(
            "surface outdated".to_string(),
        ));
        match shared.wait_for_free_slot(std::time::Duration::from_millis(50)) {
            SlotWaitResult::Status(AsyncPresentStatus::NeedsReconfigure(reason)) => {
                assert_eq!(reason, "surface outdated");
            }
            _ => panic!("expected NeedsReconfigure status"),
        }

        // Cancellation wakes blocked consumer thread cleanly.
        let consumer_shared = Arc::clone(&shared);
        let handle = std::thread::spawn(move || {
            let job = consumer_shared.pop_next_job();
            consumer_shared.mark_exited();
            job.is_none()
        });
        shared.cancelled.store(true, Ordering::Release);
        shared.cv.notify_all();
        assert!(handle.join().expect("presenter consumer exited cleanly"));
        assert!(matches!(
            shared.wait_for_free_slot(std::time::Duration::from_millis(50)),
            SlotWaitResult::Exited
        ));
    }
}

// Real-time element-level BackdropBlur shaders (Dual Kawase downsample/upsample,
// rounded-rect SDF composite, and fullscreen blit fallback for surfaces without COPY_SRC).

struct BackdropBlurPassParams {
    // Destination rect in normalized [0, 1] UV space: (x0, y0, x1, y1).
    dst_uv_rect: vec4<f32>,
    // Valid source texture UV clamp bounds: (min_u, min_v, max_u, max_v).
    src_uv_bounds: vec4<f32>,
    // (half_pixel.x, half_pixel.y, offset, 0.0).
    texel_offset: vec4<f32>,
}

struct BackdropBlurCompositeParams {
    // Clipped quad rect in physical pixels: (x, y, width, height).
    clipped_bounds: vec4<f32>,
    // Original blur element bounds in physical pixels: (x, y, width, height).
    element_bounds: vec4<f32>,
    // Content mask bounds in physical pixels: (x, y, width, height).
    content_mask: vec4<f32>,
    // Corner radii in physical pixels: (top_left, top_right, bottom_right, bottom_left).
    corner_radii: vec4<f32>,
    // Valid pyramid[0] texture UV clamp bounds: (min_u, min_v, max_u, max_v).
    src_uv_bounds: vec4<f32>,
    // (viewport_width, viewport_height, saturation, 0.0).
    viewport_and_saturation: vec4<f32>,
}

@group(0) @binding(0) var t_blur_src: texture_2d<f32>;
@group(0) @binding(1) var s_blur_src: sampler;

@group(1) @binding(0) var<uniform> pass_params: BackdropBlurPassParams;
@group(1) @binding(1) var<uniform> composite_params: BackdropBlurCompositeParams;

fn unit_quad_vertex(vertex_id: u32) -> vec2<f32> {
    var vertices = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
    );
    return vertices[vertex_id];
}

fn uv_to_ndc(uv: vec2<f32>) -> vec4<f32> {
    return vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
}

// --- Dual Kawase downsample / upsample --- //

struct BlurPassVarying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_backdrop_blur_pass(@builtin(vertex_index) vertex_id: u32) -> BlurPassVarying {
    let unit = unit_quad_vertex(vertex_id);
    let uv = mix(pass_params.dst_uv_rect.xy, pass_params.dst_uv_rect.zw, unit);

    var out: BlurPassVarying;
    out.position = uv_to_ndc(uv);
    out.uv = uv;
    return out;
}

@fragment
fn fs_backdrop_blur_downsample(input: BlurPassVarying) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let uv_min = pass_params.src_uv_bounds.xy;
    let uv_max = pass_params.src_uv_bounds.zw;
    let half_pixel = pass_params.texel_offset.xy;
    let offset = pass_params.texel_offset.z;
    let d = half_pixel * offset;

    var sum = textureSampleLevel(t_blur_src, s_blur_src, clamp(uv, uv_min, uv_max), 0.0) * 4.0;
    sum += textureSampleLevel(t_blur_src, s_blur_src, clamp(uv - d, uv_min, uv_max), 0.0);
    sum += textureSampleLevel(t_blur_src, s_blur_src, clamp(uv + d, uv_min, uv_max), 0.0);
    sum += textureSampleLevel(t_blur_src, s_blur_src, clamp(uv + vec2<f32>(d.x, -d.y), uv_min, uv_max), 0.0);
    sum += textureSampleLevel(t_blur_src, s_blur_src, clamp(uv - vec2<f32>(d.x, -d.y), uv_min, uv_max), 0.0);
    return sum * (1.0 / 8.0);
}

@fragment
fn fs_backdrop_blur_upsample(input: BlurPassVarying) -> @location(0) vec4<f32> {
    let uv = input.uv;
    let uv_min = pass_params.src_uv_bounds.xy;
    let uv_max = pass_params.src_uv_bounds.zw;
    let half_pixel = pass_params.texel_offset.xy;
    let offset = pass_params.texel_offset.z;
    let d = half_pixel * offset;

    var sum = textureSampleLevel(t_blur_src, s_blur_src, clamp(uv + vec2<f32>(-d.x * 2.0, 0.0), uv_min, uv_max), 0.0);
    sum += textureSampleLevel(t_blur_src, s_blur_src, clamp(uv + vec2<f32>(-d.x, d.y), uv_min, uv_max), 0.0) * 2.0;
    sum += textureSampleLevel(t_blur_src, s_blur_src, clamp(uv + vec2<f32>(0.0, d.y * 2.0), uv_min, uv_max), 0.0);
    sum += textureSampleLevel(t_blur_src, s_blur_src, clamp(uv + vec2<f32>(d.x, d.y), uv_min, uv_max), 0.0) * 2.0;
    sum += textureSampleLevel(t_blur_src, s_blur_src, clamp(uv + vec2<f32>(d.x * 2.0, 0.0), uv_min, uv_max), 0.0);
    sum += textureSampleLevel(t_blur_src, s_blur_src, clamp(uv + vec2<f32>(d.x, -d.y), uv_min, uv_max), 0.0) * 2.0;
    sum += textureSampleLevel(t_blur_src, s_blur_src, clamp(uv + vec2<f32>(0.0, -d.y * 2.0), uv_min, uv_max), 0.0);
    sum += textureSampleLevel(t_blur_src, s_blur_src, clamp(uv + vec2<f32>(-d.x, -d.y), uv_min, uv_max), 0.0) * 2.0;
    return sum * (1.0 / 12.0);
}

// --- Composite with rounded-rect SDF, content mask clipping, and saturation --- //

fn backdrop_pick_corner_radius(center_to_point: vec2<f32>, radii: vec4<f32>) -> f32 {
    if (center_to_point.x < 0.0) {
        if (center_to_point.y < 0.0) {
            return radii.x; // top_left
        } else {
            return radii.w; // bottom_left
        }
    } else {
        if (center_to_point.y < 0.0) {
            return radii.y; // top_right
        } else {
            return radii.z; // bottom_right
        }
    }
}

fn backdrop_quad_sdf(point: vec2<f32>, bounds: vec4<f32>, corner_radii: vec4<f32>) -> f32 {
    let half_size = bounds.zw * 0.5;
    let center = bounds.xy + half_size;
    let center_to_point = point - center;
    let corner_radius = backdrop_pick_corner_radius(center_to_point, corner_radii);
    let corner_to_point = abs(center_to_point) - half_size;
    let corner_center_to_point = corner_to_point + corner_radius;
    if (corner_radius == 0.0) {
        return max(corner_center_to_point.x, corner_center_to_point.y);
    }
    let signed_distance_to_inset_quad =
        length(max(vec2<f32>(0.0), corner_center_to_point)) +
        min(0.0, max(corner_center_to_point.x, corner_center_to_point.y));
    return signed_distance_to_inset_quad - corner_radius;
}

struct BlurCompositeVarying {
    @builtin(position) position: vec4<f32>,
}

@vertex
fn vs_backdrop_blur_composite(@builtin(vertex_index) vertex_id: u32) -> BlurCompositeVarying {
    let unit = unit_quad_vertex(vertex_id);
    let pos = composite_params.clipped_bounds.xy + unit * composite_params.clipped_bounds.zw;
    let uv = pos / composite_params.viewport_and_saturation.xy;

    var out: BlurCompositeVarying;
    out.position = uv_to_ndc(uv);
    return out;
}

@fragment
fn fs_backdrop_blur_composite(input: BlurCompositeVarying) -> @location(0) vec4<f32> {
    let pos = input.position.xy;
    let mask_origin = composite_params.content_mask.xy;
    let mask_max = mask_origin + composite_params.content_mask.zw;
    if (pos.x < mask_origin.x || pos.y < mask_origin.y || pos.x > mask_max.x || pos.y > mask_max.y) {
        return vec4<f32>(0.0);
    }

    let distance = backdrop_quad_sdf(pos, composite_params.element_bounds, composite_params.corner_radii);
    let alpha = saturate(0.5 - distance);
    if (alpha <= 0.0) {
        return vec4<f32>(0.0);
    }

    let uv = clamp(
        pos / composite_params.viewport_and_saturation.xy,
        composite_params.src_uv_bounds.xy,
        composite_params.src_uv_bounds.zw,
    );
    let sampled = textureSampleLevel(t_blur_src, s_blur_src, uv, 0.0);
    let saturation = composite_params.viewport_and_saturation.z;
    let luma = dot(sampled.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let rgb = clamp(mix(vec3<f32>(luma), sampled.rgb, saturation), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(rgb, alpha);
}

// --- Fullscreen blit (fallback when surface does not support COPY_SRC) --- //

struct BlurBlitVarying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_backdrop_blur_blit(@builtin(vertex_index) vertex_id: u32) -> BlurBlitVarying {
    let unit = unit_quad_vertex(vertex_id);

    var out: BlurBlitVarying;
    out.position = uv_to_ndc(unit);
    out.uv = unit;
    return out;
}

@fragment
fn fs_backdrop_blur_blit(input: BlurBlitVarying) -> @location(0) vec4<f32> {
    return textureSampleLevel(t_blur_src, s_blur_src, input.uv, 0.0);
}

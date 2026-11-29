// The borders of the panes (H13.1): the outline of a rounded rectangle, antialiased, with
// its own width and radius, drawn over the grids with premultiplied blending.

struct Uniforms {
    surface: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: Uniforms;

struct Instance {
    @location(0) rect: vec4<f32>, // x, y, width, height in pixels: the outer edge
    @location(1) color: u32,      // 0xAABBGGRR
    @location(2) width: f32,      // of the line, in pixels
    @location(3) radius: f32,     // of the outer corners, in pixels
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) rect: vec4<f32>,
    @location(1) @interpolate(flat) color: u32,
    @location(2) @interpolate(flat) width: f32,
    @location(3) @interpolate(flat) radius: f32,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32, instance: Instance) -> VertexOutput {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let pixel = instance.rect.xy + corners[index] * instance.rect.zw;
    var out: VertexOutput;
    out.position = vec4<f32>(
        pixel.x / u.surface.x * 2.0 - 1.0,
        1.0 - pixel.y / u.surface.y * 2.0,
        0.0,
        1.0,
    );
    out.rect = instance.rect;
    out.color = instance.color;
    out.width = instance.width;
    out.radius = instance.radius;
    return out;
}

// The signed distance from `p` to a rectangle centered at `center`, `half` its half size,
// with corners of `radius`: negative inside.
fn rounded_box(p: vec2<f32>, center: vec2<f32>, half: vec2<f32>, radius: f32) -> f32 {
    let r = min(radius, min(half.x, half.y));
    let q = abs(p - center) - half + vec2<f32>(r);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn unpack(color: u32) -> vec4<f32> {
    return vec4<f32>(
        f32(color & 0xffu),
        f32((color >> 8u) & 0xffu),
        f32((color >> 16u) & 0xffu),
        f32((color >> 24u) & 0xffu),
    ) / 255.0;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let p = in.position.xy;
    let half = in.rect.zw * 0.5;
    let center = in.rect.xy + half;
    let outer = rounded_box(p, center, half, in.radius);
    let inner = rounded_box(p, center, half - vec2<f32>(in.width), max(in.radius - in.width, 0.0));
    let coverage = clamp(0.5 - outer, 0.0, 1.0) * clamp(0.5 + inner, 0.0, 1.0);
    if coverage <= 0.0 {
        discard;
    }
    let color = unpack(in.color);
    let alpha = color.a * coverage;
    return vec4<f32>(color.rgb * alpha, alpha);
}

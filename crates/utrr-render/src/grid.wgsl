// Draws one quad per terminal cell. Each quad samples the glyph atlas for the cell's
// coverage and mixes the background and foreground colors with it.

struct Uniforms {
    surface: vec2<f32>,
    cell: vec2<f32>,
    origin: vec2<f32>,
    slots_per_row: u32,
    padding: u32,
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var atlas: texture_2d<f32>;

struct Instance {
    @location(0) position: u32, // column in the low 16 bits, row in the high 16 bits
    @location(1) glyph: u32,    // atlas slot; 0 is blank
    @location(2) fg: u32,       // 0xAABBGGRR
    @location(3) bg: u32,
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) glyph: u32,
    @location(2) @interpolate(flat) fg: u32,
    @location(3) @interpolate(flat) bg: u32,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32, instance: Instance) -> VertexOutput {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0),
        vec2<f32>(0.0, 1.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    );
    let corner = corners[index];
    let cell_position = vec2<f32>(f32(instance.position & 0xffffu), f32(instance.position >> 16u));
    let pixel = u.origin + (cell_position + corner) * u.cell;
    let ndc = vec2<f32>(
        pixel.x / u.surface.x * 2.0 - 1.0,
        1.0 - pixel.y / u.surface.y * 2.0,
    );

    var out: VertexOutput;
    out.position = vec4<f32>(ndc, 0.0, 1.0);
    out.local = corner * u.cell;
    out.glyph = instance.glyph;
    out.fg = instance.fg;
    out.bg = instance.bg;
    return out;
}

fn unpack(color: u32) -> vec3<f32> {
    return vec3<f32>(
        f32(color & 0xffu),
        f32((color >> 8u) & 0xffu),
        f32((color >> 16u) & 0xffu),
    ) / 255.0;
}

@fragment
fn fs_main(frag: VertexOutput) -> @location(0) vec4<f32> {
    let cell = vec2<i32>(u.cell);
    let local = min(vec2<i32>(frag.local), cell - vec2<i32>(1, 1));
    let slot = vec2<i32>(i32(frag.glyph % u.slots_per_row), i32(frag.glyph / u.slots_per_row));
    let coverage = textureLoad(atlas, slot * cell + local, 0).r;
    return vec4<f32>(mix(unpack(frag.bg), unpack(frag.fg), coverage), 1.0);
}

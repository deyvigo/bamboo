// Draws the tab bar in pixels: rounded rectangles with a border, and glyphs of the atlas
// anywhere, each cut to a horizontal range (the part of its tab that shows) and to a
// vertical one (the part of an entry of the sidebar that shows).
//
// `fs_background` paints the whole bar without blending: the color of the terminal
// around a pill of the color of the bar (the zone of the tabs), and the rounded rectangle
// of the active tab in the color of the terminal. `fs_main` draws the rest over it,
// premultiplied: rounded rectangles, glyphs, and shapes of lines (a rectangle with a
// negative radius, which is the stroke): with `border` 0 the cross that closes a tab, with
// 1 the `⌘` of a shortcut, with 2 the `+` that opens one.

struct Uniforms {
    surface: vec2<f32>,
    cell: vec2<f32>,
    // The active tab: x, y, width and height. A width of 0 is no active tab.
    hole: vec4<f32>,
    // The zone of the tabs, in the color of the bar.
    zone: vec4<f32>,
    slots_per_row: u32,
    hole_radius: f32,
    // The width of a border, in pixels.
    border: f32,
    bar_color: u32,    // 0xAABBGGRR
    active_color: u32, // 0xAABBGGRR
    zone_radius: f32,
    // Around the zone: the terminal, as its empty cells.
    outside_color: u32, // 0xAABBGGRR
};

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var color_atlas: texture_2d<f32>;

// The bit of `glyph` that says the slot is in `color_atlas`.
const COLOR_BIT: u32 = 0x80000000u;

struct Instance {
    @location(0) rect: vec4<f32>, // x, y, width, height in pixels
    @location(1) clip: vec2<f32>, // the range of x drawn
    @location(2) color: u32,      // the fill of a rectangle, the color of a glyph
    @location(3) border: u32,     // the border of a rectangle
    @location(4) radius: f32,
    @location(5) glyph: u32,      // 0: a rectangle; otherwise an atlas slot
    @location(6) rows: vec2<f32>, // the range of y drawn
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) @interpolate(flat) rect: vec4<f32>,
    @location(1) @interpolate(flat) clip: vec2<f32>,
    @location(2) @interpolate(flat) color: u32,
    @location(3) @interpolate(flat) border: u32,
    @location(4) @interpolate(flat) radius: f32,
    @location(5) @interpolate(flat) glyph: u32,
    @location(6) @interpolate(flat) rows: vec2<f32>,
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
    out.clip = instance.clip;
    out.color = instance.color;
    out.border = instance.border;
    out.radius = instance.radius;
    out.glyph = instance.glyph;
    out.rows = instance.rows;
    return out;
}

// A packed color, premultiplied by its alpha.
fn premultiplied(color: u32) -> vec4<f32> {
    let c = vec4<f32>(
        f32(color & 0xffu),
        f32((color >> 8u) & 0xffu),
        f32((color >> 16u) & 0xffu),
        f32(color >> 24u),
    ) / 255.0;
    return vec4<f32>(c.rgb * c.a, c.a);
}

// The signed distance from `p` to the edge of a rectangle with rounded corners: negative
// inside.
fn rounded(p: vec2<f32>, rect: vec4<f32>, radius: f32) -> f32 {
    let half = rect.zw * 0.5;
    let q = abs(p - (rect.xy + half)) - half + vec2<f32>(radius);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// The distance from `p` to the segment from `a` to `b`.
fn segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

// The distance from `p` to the line of a `⌘` filling `rect`, `stroke` thick: the sides
// of a square of half side `e` go on as far as `2e`, where they meet a loop of radius `e`
// around each corner, open towards the square.
fn command(p: vec2<f32>, rect: vec4<f32>, stroke: f32) -> f32 {
    let e = (min(rect.z, rect.w) - stroke) / 6.0;
    let q = abs(p - (rect.xy + rect.zw * 0.5));
    var distance = min(
        segment(q, vec2<f32>(e, 0.0), vec2<f32>(e, 2.0 * e)),
        segment(q, vec2<f32>(0.0, e), vec2<f32>(2.0 * e, e)),
    );
    let loop_center = q - vec2<f32>(2.0 * e);
    if loop_center.x >= 0.0 || loop_center.y >= 0.0 {
        distance = min(distance, abs(length(loop_center) - e));
    }
    return distance - stroke * 0.5;
}

// How much of the pixel a distance to an edge covers.
fn coverage(distance: f32) -> f32 {
    return clamp(0.5 - distance, 0.0, 1.0);
}

@fragment
fn fs_background(frag: VertexOutput) -> @location(0) vec4<f32> {
    let in_zone = coverage(rounded(frag.position.xy, u.zone, u.zone_radius));
    let bar = mix(premultiplied(u.outside_color), premultiplied(u.bar_color), in_zone);
    if u.hole.z <= 0.0 {
        return bar;
    }
    let inside = coverage(rounded(frag.position.xy, u.hole, u.hole_radius));
    return mix(bar, premultiplied(u.active_color), inside);
}

@fragment
fn fs_main(frag: VertexOutput) -> @location(0) vec4<f32> {
    let p = frag.position.xy;
    let across = min(p.x - frag.clip.x, frag.clip.y - p.x);
    let down = min(p.y - frag.rows.x, frag.rows.y - p.y);
    let shown = clamp(min(across, down) + 0.5, 0.0, 1.0);
    if shown <= 0.0 {
        discard;
    }
    if frag.glyph == 0u && frag.radius < 0.0 && frag.border == 2u {
        // The `+`, `-radius` thick, with round ends.
        let half = -frag.radius * 0.5;
        let c = frag.rect.xy + frag.rect.zw * 0.5;
        let reach = frag.rect.zw * 0.5 - vec2<f32>(half);
        let distance = min(
            segment(p, c - vec2<f32>(reach.x, 0.0), c + vec2<f32>(reach.x, 0.0)),
            segment(p, c - vec2<f32>(0.0, reach.y), c + vec2<f32>(0.0, reach.y)),
        ) - half;
        return premultiplied(frag.color) * coverage(distance) * shown;
    }
    if frag.glyph == 0u && frag.radius < 0.0 && frag.border == 1u {
        // The `⌘`, `-radius` thick.
        let distance = command(p, frag.rect, -frag.radius);
        return premultiplied(frag.color) * coverage(distance) * shown;
    }
    if frag.glyph == 0u && frag.radius < 0.0 {
        // A cross from corner to corner of the rectangle, `-radius` thick.
        let half = -frag.radius * 0.5;
        let a = frag.rect.xy + vec2<f32>(half);
        let b = frag.rect.xy + frag.rect.zw - vec2<f32>(half);
        let distance = min(
            segment(p, a, b),
            segment(p, vec2<f32>(b.x, a.y), vec2<f32>(a.x, b.y)),
        ) - half;
        return premultiplied(frag.color) * coverage(distance) * shown;
    }
    if frag.glyph == 0u {
        let distance = rounded(p, frag.rect, frag.radius);
        let outer = coverage(distance);
        let border = premultiplied(frag.border);
        var inner = outer;
        if border.a > 0.0 {
            inner = coverage(distance + u.border);
        }
        let color = premultiplied(frag.color) * inner + border * (outer - inner);
        return color * shown;
    }
    // The glyph is drawn `rect.zw` big, smaller than its cell in the atlas: the pixel is
    // read between the four texels around it. At the size of the cell it falls on one.
    let cell = vec2<i32>(u.cell);
    let index = frag.glyph & ~COLOR_BIT;
    let slot = vec2<i32>(i32(index % u.slots_per_row), i32(index / u.slots_per_row));
    let at = (p - frag.rect.xy) * u.cell / frag.rect.zw - vec2<f32>(0.5);
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    let last = cell - vec2<i32>(1);
    let t00 = slot * cell + clamp(base, vec2<i32>(0), last);
    let t10 = slot * cell + clamp(base + vec2<i32>(1, 0), vec2<i32>(0), last);
    let t01 = slot * cell + clamp(base + vec2<i32>(0, 1), vec2<i32>(0), last);
    let t11 = slot * cell + clamp(base + vec2<i32>(1, 1), vec2<i32>(0), last);
    if (frag.glyph & COLOR_BIT) != 0u {
        let top = mix(textureLoad(color_atlas, t00, 0), textureLoad(color_atlas, t10, 0), f.x);
        let bottom = mix(textureLoad(color_atlas, t01, 0), textureLoad(color_atlas, t11, 0), f.x);
        return mix(top, bottom, f.y) * shown;
    }
    let top = mix(textureLoad(atlas, t00, 0).r, textureLoad(atlas, t10, 0).r, f.x);
    let bottom = mix(textureLoad(atlas, t01, 0).r, textureLoad(atlas, t11, 0).r, f.x);
    let ink = mix(top, bottom, f.y);
    let color = premultiplied(frag.color);
    return color * ink * shown;
}

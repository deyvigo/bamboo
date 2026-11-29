// The steps of the expand animation of the cursor, see `CURSOR_STEPS` in grid.rs.
const CURSOR_STEPS: f32 = 16.0;

// Draws one quad per terminal cell. Each quad samples the glyph atlas for the cell's
// coverage and mixes the background and foreground colors with it, then draws the
// underline, the strikethrough and the cursor over the result.

struct Uniforms {
    surface: vec2<f32>,
    cell: vec2<f32>,
    origin: vec2<f32>,
    slots_per_row: u32,
    baseline: u32,
    cursor_color: u32, // 0xAABBGGRR
    background: u32,   // 0xAABBGGRR, the terminal background
    flags: u32,        // CURSOR_ONLY
};

// Draws only what the cursor paints, transparent elsewhere: the block with its glyph, or
// the strokes of the bar and the underline. For the cursor layer of macOS (H12.6).
const CURSOR_ONLY: u32 = 1u;

@group(0) @binding(0) var<uniform> u: Uniforms;
@group(0) @binding(1) var atlas: texture_2d<f32>;
// The glyphs that are pictures in color (emoji), premultiplied RGBA. Until there is one it
// is a 1x1 texture that is never read.
@group(0) @binding(2) var color_atlas: texture_2d<f32>;

// The bit of `glyph` that says the slot is in `color_atlas`.
const COLOR_BIT: u32 = 0x80000000u;

struct Instance {
    @location(0) position: u32, // column in the low 16 bits, row in the high 16 bits
    @location(1) glyph: u32,    // atlas slot; 0 is blank; bit 31: the slot is in the color atlas
    @location(2) fg: u32,       // 0xAABBGGRR
    @location(3) bg: u32,
    @location(4) decoration: u32, // underline color 0x00BBGGRR; decorations and cursor in the top byte
};

struct VertexOutput {
    @builtin(position) position: vec4<f32>,
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) glyph: u32,
    @location(2) @interpolate(flat) fg: u32,
    @location(3) @interpolate(flat) bg: u32,
    @location(4) @interpolate(flat) decoration: u32,
    @location(5) @interpolate(flat) fraction: f32,
};

@vertex
fn vs_main(
    @builtin(vertex_index) index: u32,
    @builtin(instance_index) instance_index: u32,
    instance: Instance,
) -> VertexOutput {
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
    out.decoration = instance.decoration;
    // Only the animated cursor instances use it: their index in the cursor buffer is the
    // animation step.
    out.fraction = f32(instance_index) / CURSOR_STEPS;
    return out;
}

fn unpack(color: u32) -> vec3<f32> {
    return vec3<f32>(
        f32(color & 0xffu),
        f32((color >> 8u) & 0xffu),
        f32((color >> 16u) & 0xffu),
    ) / 255.0;
}

// The thickness, in pixels, of underlines and of the cursor's strips and outline.
fn thickness() -> f32 {
    return max(1.0, round(u.cell.y / 16.0));
}

// Coverage (0..1) of a horizontal line of `thickness` pixels whose top edge is at `top`,
// for the pixel row `y`.
fn line(y: f32, top: f32, thickness: f32) -> f32 {
    return select(0.0, 1.0, y >= top && y < top + thickness);
}

// Coverage of the underline of `shape` at the pixel `p` (center of the pixel, in cell
// coordinates). The line sits right below the baseline and is moved up when the cell
// has no room for it.
fn underline(shape: u32, p: vec2<f32>) -> f32 {
    let height = u.cell.y;
    let thickness = thickness();
    let baseline = f32(u.baseline);
    // Rows the widest shape (double or curly) needs below its top edge.
    let extent = select(thickness, thickness * 3.0, shape == 2u || shape == 3u);
    let top = min(baseline + thickness, height - extent);
    switch shape {
        case 1u: {
            return line(p.y, top, thickness);
        }
        case 2u: {
            return max(line(p.y, top, thickness), line(p.y, top + thickness * 2.0, thickness));
        }
        case 3u: {
            // A sine wave one cell wide whose crests are `thickness` apart from the
            // middle of the band.
            let period = u.cell.x;
            let center = top + thickness * 1.5;
            let wave = center + sin(p.x / period * 6.2831853) * thickness;
            return clamp(thickness * 0.5 + 0.5 - abs(p.y - wave), 0.0, 1.0);
        }
        case 4u: {
            let on = (p.x % (thickness * 2.0)) < thickness;
            return select(0.0, line(p.y, top, thickness), on);
        }
        case 5u: {
            let period = max(u.cell.x * 0.5, 2.0);
            let on = (p.x % period) < period * 0.75;
            return select(0.0, line(p.y, top, thickness), on);
        }
        default: {
            return 0.0;
        }
    }
}

@fragment
fn fs_main(frag: VertexOutput) -> @location(0) vec4<f32> {
    let cell = vec2<i32>(u.cell);
    let local = min(vec2<i32>(frag.local), cell - vec2<i32>(1, 1));
    let is_color = (frag.glyph & COLOR_BIT) != 0u;
    let index = frag.glyph & ~COLOR_BIT;
    let slot = vec2<i32>(i32(index % u.slots_per_row), i32(index / u.slots_per_row));
    let texel = slot * cell + local;
    // The output is premultiplied by its alpha. Only the default background of a cell is
    // translucent: the text, the lines and the cursor are drawn over it fully opaque.
    let bg_alpha = f32(frag.bg >> 24u) / 255.0;
    var coverage = 0.0;
    var color: vec3<f32>;
    var alpha: f32;
    if is_color {
        // A picture ignores the foreground color: it goes over the background as it is.
        let picture = textureLoad(color_atlas, texel, 0);
        coverage = picture.a;
        color = unpack(frag.bg) * bg_alpha * (1.0 - picture.a) + picture.rgb;
        alpha = picture.a + bg_alpha * (1.0 - picture.a);
    } else {
        // The blank slot is not read: it has no ink.
        if index != 0u {
            coverage = textureLoad(atlas, texel, 0).r;
        }
        color = mix(unpack(frag.bg) * bg_alpha, unpack(frag.fg), coverage);
        alpha = mix(bg_alpha, 1.0, coverage);
    }

    let shape = (frag.decoration >> 24u) & 7u;
    let strikethrough = ((frag.decoration >> 27u) & 1u) == 1u;
    let p = vec2<f32>(local) + vec2<f32>(0.5, 0.5);
    if shape != 0u {
        let line_coverage = underline(shape, p);
        color = mix(color, unpack(frag.decoration), line_coverage);
        alpha = mix(alpha, 1.0, line_coverage);
    }
    if strikethrough {
        let thickness = thickness();
        let top = f32(u.baseline) - round(u.cell.y * 0.3);
        let line_coverage = line(p.y, top, thickness);
        color = mix(color, unpack(frag.fg), line_coverage);
        alpha = mix(alpha, 1.0, line_coverage);
    }

    // The cursor goes last so it also covers an underline. Code 1, the block, is drawn on
    // the CPU by swapping the colors, except when it is animated (bit 31).
    let cursor = (frag.decoration >> 28u) & 7u;
    let animated = (frag.decoration >> 31u) == 1u;
    // Whether the pixel is inside the animated band: centered vertically, except for the
    // underline, which is centered horizontally.
    var inside = true;
    if animated {
        if cursor == 2u {
            inside = abs(p.x - u.cell.x * 0.5) < frag.fraction * u.cell.x * 0.5;
        } else {
            inside = abs(p.y - u.cell.y * 0.5) < frag.fraction * u.cell.y * 0.5;
        }
    }
    if animated && cursor == 1u && inside {
        color = mix(unpack(u.cursor_color), unpack(u.background), coverage);
        alpha = 1.0;
    }
    var cursor_hit = false;
    if cursor >= 2u && inside {
        let t = thickness();
        let bottom = p.y >= u.cell.y - t;
        let left = p.x < t;
        var hit = false;
        if cursor == 2u {
            hit = bottom;
        } else if cursor == 3u {
            hit = left;
        } else if cursor == 4u {
            hit = left || bottom || p.y < t || p.x >= u.cell.x - t;
        } else if cursor == 5u {
            // The left cell of the outline around a wide character: no right edge.
            hit = left || bottom || p.y < t;
        } else if cursor == 6u {
            // The right cell: no left edge.
            hit = bottom || p.y < t || p.x >= u.cell.x - t;
        }
        if hit {
            color = unpack(u.cursor_color);
            alpha = 1.0;
            cursor_hit = true;
        }
    }
    // Only the cursor instances are drawn in this mode; code 0 is the block, whose cell
    // is the cursor as a whole.
    if (u.flags & CURSOR_ONLY) != 0u && cursor >= 2u && !cursor_hit {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(color, alpha);
}

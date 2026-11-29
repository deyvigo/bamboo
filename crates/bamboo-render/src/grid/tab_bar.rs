//! The tab bar above the grid, drawn in pixels with a pipeline of its own (`bar.wgsl`):
//! tabs with rounded corners, the active one with a border, and the glyphs of their titles
//! anywhere, cut to the part of each tab that shows.
//!
//! The bar is a list of shapes from back to front ([`bar_scene`], which needs no GPU),
//! turned into instances when something changed.

use std::time::{Duration, Instant};

use bamboo_font::{CellMetrics, FaceStyle, Font, LineGlyph};
use bamboo_ui::{
    BAR_INSET_PT, Range, STRIP_MARGIN_PT, Sidebar, SidebarBar, SidebarHit, StripBar, StripOptions,
    TabStrip,
};

use super::{
    GridRenderer, activity_line_height, alpha_byte, pack_color, pack_color_alpha, veil_alpha,
};
use crate::Rgb;
use crate::atlas::{BLANK_SLOT, COLOR_BIT, ColorAtlas, GlyphAtlas};
use crate::palette;

/// Share of the text color mixed into the background of the bar, out of 256 (8 %).
const BAR_TINT: u32 = 20;
/// Share of the text color mixed into the background for the titles of the tabs that are
/// not active, out of 256 (60 %).
const INACTIVE_TEXT: u32 = 154;
/// Share of the text color mixed into the background for the border of the active tab,
/// out of 256 (40 %).
const BORDER_TINT: u32 = 102;
/// The room between two tabs, in points.
const TAB_GAP_PT: f32 = 2.0;
/// The width of the border of the active tab, in points.
const BORDER_PT: f32 = 1.0;
/// The button that closes a tab, shown while the pointer is over it.
/// How big the text of the bars is, against their font: the shortcut and the `+` are
/// drawn at its full size.
pub const TEXT_SCALE: f32 = 0.85;
/// The ring around the `×` under the pointer, against the side of the `×`.
const CLOSE_RING: f32 = 2.0;
/// The side of the cross that closes a tab, in cells, and its stroke, in points.
const CLOSE_CELLS: f32 = 0.9;
const CLOSE_STROKE_PT: f32 = 1.3;
/// The side of the `+` against its button.
const PLUS_SIZE: f32 = 0.5;
/// How long a tab takes to open, close or move to its place.
pub(crate) const TAB_TRANSITION: Duration = Duration::from_millis(180);
/// The room between the modifiers of a shortcut and its key, in cells.
const SHORTCUT_GAP_CELLS: f32 = 0.4;
/// The side of the `⌘` drawn as a shape, in cells of the terminal, and its stroke, in
/// points.
const COMMAND_CELLS: f32 = 1.1;
const COMMAND_STROKE_PT: f32 = 1.1;
/// Below room for this many cells of text for the title, a tab does not show its
/// shortcut.
const MIN_TITLE_CELLS: f32 = 4.0;
/// Bytes of one instance of the bar: rectangle, clip, colors, radius, glyph and rows.
pub(crate) const BAR_INSTANCE_SIZE: usize = 48;
/// The rows of a shape not cut vertically: all of them.
const ALL_ROWS: Range = Range {
    start: -1.0e9,
    end: 1.0e9,
};
/// Bytes of the uniform block of the bar, see `Uniforms` in `bar.wgsl`.
const BAR_UNIFORM_SIZE: usize = 80;

/// The name of a tab being edited in the bar: the text of its label, with a cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabEdit {
    /// The tab whose label is the text being edited.
    pub index: usize,
    /// The cursor, in characters of the label.
    pub cursor: usize,
    /// All the text is selected: it shows selected and without a cursor.
    pub selected: bool,
    /// The characters the input method is composing, as `(first, count)`: they are in
    /// the text, underlined (H11.5).
    pub composing: Option<(usize, usize)>,
}

/// The box of a search over the terminal (H11.1): its text being edited and the count.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchBox {
    pub text: String,
    /// The cursor, in characters of the text.
    pub cursor: usize,
    /// All the text is selected: it shows selected and without a cursor.
    pub selected: bool,
    /// The position of the current match from 1 (0 without one) and the number of
    /// matches; `None` shows no count, as for an empty text.
    pub count: Option<(usize, usize)>,
    /// The characters the input method is composing, as in [`TabEdit::composing`].
    pub composing: Option<(usize, usize)>,
}

/// How many cells of the text of the bar the field of the search box is wide.
const SEARCH_FIELD_CELLS: f32 = 24.0;
/// The room kept for the count, in cells of the text of the bar: `999/9999` fits.
const SEARCH_COUNT_CELLS: f32 = 8.0;
/// How far the box is from the right edge and from the tab bar, and how much room is
/// around its text, in points.
const SEARCH_MARGIN_PT: f32 = 8.0;
const SEARCH_PAD_PT: f32 = 6.0;

/// The shapes of the search box: a rounded card with its right edge at `right` and its
/// top at `top`, kept right of `left`, with the field and the count. The card is `fill`
/// (opaque, so the terminal does not show through the text).
fn search_box_shapes(
    search: &SearchBox,
    (left, right, top): (f32, f32, f32),
    text: (f32, f32),
    colors: BarColors,
    fill: u32,
    (scale, radius): (f32, f32),
    measure: &mut dyn Measure,
) -> Vec<Shape> {
    let pad = (SEARCH_PAD_PT * scale).round();
    let gap = text.0;
    let count = search
        .count
        .map(|(at, total)| format!("{at}/{total}"))
        .unwrap_or_default();
    let count_chars: Vec<char> = count.chars().collect();
    let count_width = measure
        .width(&count_chars, false, false)
        .max(SEARCH_COUNT_CELLS * text.0)
        .round();
    let field = (SEARCH_FIELD_CELLS * text.0).round();
    let width = (2.0 * pad + field + gap + count_width).min((right - left).max(0.0));
    let x = (right - width).round();
    let height = text.1 + 2.0 * pad;
    if width <= 2.0 * pad {
        return Vec::new();
    }
    let clip = Range::new(x, x + width);
    let mut shapes = vec![Shape::Rect(RectShape {
        rect: [x, top, width, height],
        clip,
        fill,
        border: colors.border,
        radius: radius.min(height / 2.0),
    })];
    let y = top + pad;
    // The count at the right, and the field in what is left of the card.
    let count_x = x + width - pad - count_width;
    let field_room = (count_x - gap - (x + pad)).max(0.0);
    field_shapes(
        &mut shapes,
        measure,
        Field {
            x: x + pad,
            y,
            run_y: Some(y),
            cell: text,
            colors,
            clip: Range::new(x + pad, x + pad + field_room),
            bold: false,
        },
        &search.text,
        TabEdit {
            index: 0,
            cursor: search.cursor,
            selected: search.selected,
            composing: search.composing,
        },
        field_room,
    );
    if !count_chars.is_empty() {
        let used = measure.width(&count_chars, false, false);
        shapes.push(Shape::Text(TextRun {
            x: (x + width - pad - used).round(),
            chars: count_chars,
            fg: colors.dim,
            clip,
            big: false,
            y: Some(y),
            bold: false,
        }));
    }
    shapes
}

/// What the bar shows.
#[derive(Debug, Default)]
pub(super) struct TabBar {
    labels: Vec<String>,
    active: usize,
    edit: Option<TabEdit>,
    /// The narrowest a tab gets and how far the row of tabs is scrolled.
    strip: StripOptions,
    /// The tab under the pointer, which shows its `×`.
    hover: Option<TabHover>,
    /// The pointer is over the `+` that opens a tab.
    new_tab_hover: bool,
    /// What the configuration sets of the bar.
    pub(super) style: TabBarStyle,
    /// The shortcut of each tab, in the order of the labels.
    shortcuts: Vec<Option<String>>,
    /// Which tabs have the line of activity, and its color.
    activity: Vec<bool>,
    activity_color: Option<Rgb>,
    /// What identifies each tab across changes, to animate the ones that come, go or
    /// move. Empty: the tabs are told apart by their index and nothing animates.
    ids: Vec<u64>,
    /// Where each tab was last drawn, from where a transition starts.
    drawn: Vec<Drawn>,
    /// A change of the tabs being animated: where they were and since when.
    transition: Option<(Vec<Drawn>, Instant)>,
    /// The sidebar: its width in points (0 is none), its entries, the active one and
    /// what is under the pointer.
    sidebar_pt: f32,
    /// The room the buttons of the window take at the left of the top row, in points:
    /// the tab bar starts after them when the sidebar is narrower.
    title_buttons_pt: f32,
    sidebar_entries: Vec<SidebarEntry>,
    sidebar_active: usize,
    sidebar_hover: Option<SidebarHit>,
    /// The entry of the sidebar whose name is being edited, with its cursor.
    sidebar_edit: Option<TabEdit>,
    /// What identifies each window of the sidebar, in order; where each entry was last
    /// drawn (its top); and a change of their order being animated, from where they
    /// were and since when.
    sidebar_ids: Vec<u64>,
    sidebar_drawn: Vec<(u64, f32)>,
    sidebar_transition: Option<(Vec<(u64, f32)>, Instant)>,
    /// How far the column of entries is scrolled, in pixels, before the layout limits it.
    sidebar_scroll: f32,
    /// The width the sidebar is drawn with over the terminal while it peeks, in points:
    /// `None` draws it with `sidebar_pt`, the width that moves the terminal aside.
    sidebar_overlay_pt: Option<f32>,
    /// The button that folds and unfolds the sidebar is not drawn: the sidebar is hidden
    /// by the configuration and only peeks.
    no_sidebar_toggle: bool,
    /// The box of a search, drawn over the terminal at its top right.
    search: Option<SearchBox>,
    dirty: bool,
}

/// The font of the bars, at a size of its own, with the atlases of its glyphs.
/// The text of the bars is proportional: each glyph goes where the advances leave it, in
/// a slot of the atlas of its own as tall as the cell and [`SLOT_EMS`] wide, with its
/// origin [`SLOT_PAD_EMS`] in, so a symbol wider than a cell keeps all its ink.
pub(super) struct BarFont {
    font: Font,
    /// Its size in points, which the scale of the display turns into pixels.
    size_pt: f32,
    /// The size of a slot of the atlases, and where the origin of a glyph is in it.
    slot: CellMetrics,
    pad: i64,
    atlas: GlyphAtlas,
    color_atlas: ColorAtlas,
}

/// The width of a slot of the atlas of the bars, in ems.
const SLOT_EMS: f32 = 2.0;
/// Where the origin of a glyph is in its slot, in ems from the left: room for the ink
/// that goes left of it.
const SLOT_PAD_EMS: f32 = 0.5;

impl BarFont {
    fn new(device: &wgpu::Device, font: Font, size_pt: f32) -> Self {
        let (slot, pad) = Self::slot(&font);
        Self {
            font,
            size_pt,
            slot,
            pad,
            atlas: GlyphAtlas::new(device, slot),
            color_atlas: ColorAtlas::new(device, slot),
        }
    }

    fn slot(font: &Font) -> (CellMetrics, i64) {
        let em = font.em();
        let slot = CellMetrics {
            width: (em * SLOT_EMS).ceil().max(1.0) as u32,
            ..font.cell_metrics()
        };
        (slot, (em * SLOT_PAD_EMS).round() as i64)
    }

    /// Rasterizes it again for another scale of the display, with empty atlases.
    pub(super) fn resize(&mut self, device: &wgpu::Device, scale_factor: f64) {
        self.font.set_size(self.size_pt, scale_factor);
        (self.slot, self.pad) = Self::slot(&self.font);
        self.atlas = GlyphAtlas::new(device, self.slot);
        self.color_atlas = ColorAtlas::new(device, self.slot);
    }
}

/// Measures text as the bars draw it.
pub(crate) trait Measure {
    /// The width of `chars` in pixels, drawn at the size of the text of the bars, or at
    /// the size of the shortcuts (`big`).
    fn width(&mut self, chars: &[char], bold: bool, big: bool) -> f32;
}

/// Measures with a font: its line, scaled to the size the bars draw it at.
struct FontMeasure<'a> {
    font: &'a mut Font,
    /// What the text and the shortcuts are against the font.
    text_scale: f32,
    big_scale: f32,
    line: Vec<LineGlyph>,
}

impl Measure for FontMeasure<'_> {
    fn width(&mut self, chars: &[char], bold: bool, big: bool) -> f32 {
        let style = FaceStyle {
            bold,
            ..FaceStyle::REGULAR
        };
        let width = self.font.shape_line(chars, style, &mut self.line);
        width * if big { self.big_scale } else { self.text_scale }
    }
}

/// What measures the text of the bars: their font, or the one of the terminal when they
/// have none.
fn bar_measure<'a>(
    bar_font: &'a mut Option<BarFont>,
    font: &'a mut Font,
    size: BarSize,
) -> FontMeasure<'a> {
    let font = match bar_font {
        Some(bar) => &mut bar.font,
        None => font,
    };
    FontMeasure {
        font,
        text_scale: text_cell(size.cell).1 / size.cell.1,
        big_scale: 1.0,
        line: Vec::new(),
    }
}

/// `text` without what takes no room (controls, zero-width marks), cut with `…` to fit
/// `room` pixels, and its width. `None` when not even `…` fits.
fn fit_text(
    measure: &mut dyn Measure,
    text: &str,
    room: f32,
    bold: bool,
    big: bool,
) -> Option<(Vec<char>, f32)> {
    use unicode_width::UnicodeWidthChar;
    let chars: Vec<char> = text
        .chars()
        .filter(|ch| matches!(ch.width(), Some(1..=2)))
        .collect();
    if chars.is_empty() || room <= 0.0 {
        return None;
    }
    let width = measure.width(&chars, bold, big);
    if width <= room {
        return Some((chars, width));
    }
    // The longest start that fits with `…`: what fits is a start of what fits.
    let cut = |count: usize| -> Vec<char> {
        let mut cut: Vec<char> = chars[..count].to_vec();
        while cut.last() == Some(&' ') {
            cut.pop();
        }
        cut.push('…');
        cut
    };
    let (mut fits, mut too_long) = (0, chars.len());
    while too_long - fits > 1 {
        let middle = (fits + too_long) / 2;
        if measure.width(&cut(middle), bold, big) <= room {
            fits = middle;
        } else {
            too_long = middle;
        }
    }
    let shown = cut(fits);
    let width = measure.width(&shown, bold, big);
    (width <= room).then_some((shown, width))
}

/// What the entry of a window shows in the sidebar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidebarEntry {
    /// What it shows: its name, or the folder its active tab is in (`~`, `dev`). The
    /// letter of its icon is the first one of it.
    pub label: String,
    /// The color of its square icon, one of [`SIDEBAR_ICON_COLORS`].
    pub icon: Rgb,
    /// It has the line of activity: a tab of it wrote something while it was not shown.
    pub activity: bool,
}

/// The colors the icon of a window of the sidebar is picked from.
pub const SIDEBAR_ICON_COLORS: [Rgb; 8] = [
    Rgb::from_hex(0xe5534b),
    Rgb::from_hex(0xf28c28),
    Rgb::from_hex(0xe0b62e),
    Rgb::from_hex(0x3fb950),
    Rgb::from_hex(0x2ea3a3),
    Rgb::from_hex(0x4a8fe7),
    Rgb::from_hex(0x8b6ee0),
    Rgb::from_hex(0xd16ba5),
];

/// The color of the letter on an icon of `color`: dark on the light ones, white on the
/// others.
fn icon_letter_color(color: Rgb) -> Rgb {
    let luma = 299 * u32::from(color.r) + 587 * u32::from(color.g) + 114 * u32::from(color.b);
    if luma > 160_000 {
        Rgb::from_hex(0x1b1b1f)
    } else {
        Rgb::from_hex(0xffffff)
    }
}

impl TabBar {
    /// Whether a tab or an entry of the sidebar is still coming, going or moving to its
    /// place.
    pub fn animating(&self) -> bool {
        self.transition.is_some() || self.sidebar_transition.is_some()
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
}

/// The pipelines of the bar and what they draw from. The bind group is created again
/// whenever the atlases change.
pub(super) struct BarGpu {
    /// Paints the whole bar, replacing what is there.
    background: wgpu::RenderPipeline,
    /// Draws the shapes over it.
    over: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniforms: wgpu::Buffer,
    pub(super) bind_group: Option<wgpu::BindGroup>,
    pub(super) instances: Option<wgpu::Buffer>,
    /// Instances the buffer holds.
    pub(super) capacity: usize,
    /// Instances to draw: the background first, then the shapes.
    pub(super) count: u32,
}

impl BarGpu {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("tab bar bindings"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(BAR_UNIFORM_SIZE as u64),
                    },
                    count: None,
                },
                texture(1),
                texture(2),
            ],
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("tab bar uniforms"),
            size: BAR_UNIFORM_SIZE as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("tab bar shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("bar.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("tab bar pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = |label, entry, blend| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    buffers: &[Some(wgpu::VertexBufferLayout {
                        array_stride: BAR_INSTANCE_SIZE as u64,
                        step_mode: wgpu::VertexStepMode::Instance,
                        attributes: &wgpu::vertex_attr_array![
                            0 => Float32x4,
                            1 => Float32x2,
                            2 => Uint32,
                            3 => Uint32,
                            4 => Float32,
                            5 => Uint32,
                            6 => Float32x2,
                        ],
                    })],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            // Like the cells of the grid, the background replaces the color the frame was
            // cleared with: the active tab is as translucent as the terminal.
            background: pipeline("tab bar background", "fs_background", None),
            over: pipeline(
                "tab bar shapes",
                "fs_main",
                Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            ),
            layout,
            uniforms,
            bind_group: None,
            instances: None,
            capacity: 0,
            count: 0,
        }
    }
}

/// The opacity of the bar for a terminal of `opacity`: half as transparent.
pub(crate) fn bar_opacity(opacity: f32) -> f32 {
    let opacity = opacity.clamp(0.0, 1.0);
    1.0 - (1.0 - opacity) * 0.5
}

/// The colors of the bar, packed for the instances.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BarColors {
    /// The bar, and so the tabs that are not active.
    pub bar: u32,
    /// The active tab: the background of the terminal, as opaque as the bar.
    pub active: u32,
    /// The title of the active tab, the `×` and the `+`.
    pub text: u32,
    /// The titles of the other tabs and the shortcuts.
    pub dim: u32,
    /// Text over `text` or `dim`: the cursor and the selection of a name being edited.
    pub inverse: u32,
    /// The border of the active tab.
    pub border: u32,
    /// Around the zone of the tabs: the terminal, as translucent as its empty cells.
    pub outside: u32,
    /// The border of the icons of the sidebar; 0 draws none.
    pub icon_border: u32,
}

/// What the configuration sets of the bar; `None` follows the theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabBarStyle {
    /// The zone of the tabs (`tab-bar-background`).
    pub background: Option<Rgb>,
    /// The border of the active tab and the ring of the `×` (`tab-bar-border`).
    pub border: Option<Rgb>,
    /// How opaque the zone of the tabs is, from 0 to 1 (`tab-bar-opacity`).
    pub opacity: Option<f32>,
    /// The radius of the corners of the boxes of both bars, in points (`bar-radius`).
    pub radius_pt: f32,
    /// The width of every border of both bars, in points; 0 draws none
    /// (`bar-border-width`).
    pub border_pt: f32,
    /// The radius of the corners of the icons of the sidebar, in points
    /// (`sidebar-icon-radius`).
    pub icon_radius_pt: f32,
    /// The border of the icons of the sidebar; `None` draws none (`sidebar-icon-border`).
    pub icon_border: Option<Rgb>,
}

impl Default for TabBarStyle {
    /// The look without configuration.
    fn default() -> Self {
        Self {
            background: None,
            border: None,
            opacity: None,
            radius_pt: bamboo_ui::SIDEBAR_RADIUS_PT,
            border_pt: BORDER_PT,
            icon_radius_pt: bamboo_ui::SIDEBAR_ICON_RADIUS_PT,
            icon_border: None,
        }
    }
}

/// The width of the borders of the bars in pixels for `points` at `scale`: at least a
/// pixel, unless there is no border.
fn border_pixels(points: f32, scale: f32) -> f32 {
    if points <= 0.0 {
        0.0
    } else {
        (points * scale).round().max(1.0)
    }
}

/// The tab under the pointer, and whether the pointer is on its `×`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabHover {
    pub index: usize,
    pub close: bool,
}

impl BarColors {
    /// The colors for a terminal of `background` and `foreground` with `opacity`. They do
    /// not follow a reversed screen: the bar belongs to the window, not to the program.
    ///
    /// In a translucent window the zone of the tabs, the active tab included, is more
    /// opaque than the terminal: unless `style` says how opaque, it hides half of what
    /// the terminal lets through, and the active tab as much as the rest, so its round
    /// ends blend with the zone. In an opaque window, the opacity of `style` lays the
    /// zone over the color of the terminal.
    pub fn new(background: Rgb, foreground: Rgb, opacity: f32, style: TabBarStyle) -> Self {
        let zone = style
            .background
            .unwrap_or_else(|| palette::mix(background, foreground, BAR_TINT));
        let (bar, active) = if opacity < 1.0 {
            let alpha = alpha_byte(style.opacity.unwrap_or_else(|| bar_opacity(opacity)));
            (
                pack_color_alpha(zone, alpha),
                pack_color_alpha(background, alpha),
            )
        } else {
            let over = (style.opacity.unwrap_or(1.0) * 256.0).round() as u32;
            (
                pack_color(palette::mix(background, zone, over)),
                pack_color(background),
            )
        };
        Self {
            bar,
            active,
            text: pack_color(foreground),
            dim: pack_color(palette::mix(background, foreground, INACTIVE_TEXT)),
            inverse: pack_color(background),
            border: pack_color(
                style
                    .border
                    .unwrap_or_else(|| palette::mix(background, foreground, BORDER_TINT)),
            ),
            outside: pack_color_alpha(background, veil_alpha(opacity, false)),
            icon_border: style.icon_border.map_or(0, pack_color),
        }
    }
}

/// The size of the bar and of its cells, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BarSize {
    pub width: f32,
    pub height: f32,
    pub cell: (f32, f32),
    /// From the top of a cell to the baseline of its text.
    pub baseline: f32,
    pub scale: f32,
    /// The radius of the corners of the boxes (`bar-radius`), in pixels.
    pub radius: f32,
}

/// A rectangle with rounded corners: its fill, and its border if not transparent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RectShape {
    /// x, y, width and height.
    pub rect: [f32; 4],
    pub clip: Range,
    pub fill: u32,
    pub border: u32,
    pub radius: f32,
}

/// Cells of text from the pixel `x`, on the row of text of the bar.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TextRun {
    pub x: f32,
    /// The text, laid out by the advances of its glyphs from `x`.
    pub chars: Vec<char>,
    pub fg: u32,
    pub clip: Range,
    /// Drawn at the size of the terminal (the shortcut and the `+`) instead of the
    /// smaller text of the bar.
    pub big: bool,
    /// The top of its row, when it is not one of the rows of the tab bar (the sidebar).
    pub y: Option<f32>,
    /// Drawn with the bold face of the font (the letter of an icon of the sidebar).
    pub bold: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Shape {
    Rect(RectShape),
    Text(TextRun),
    /// The cross that closes a tab: from corner to corner of `rect`, `stroke` thick.
    Cross {
        rect: [f32; 4],
        clip: Range,
        color: u32,
        stroke: f32,
    },
    /// The `+` that opens a tab, from side to side of `rect`, `stroke` thick.
    Plus {
        rect: [f32; 4],
        clip: Range,
        color: u32,
        stroke: f32,
    },
    /// The `⌘` of a shortcut, drawn as a shape so that no font cuts it: a square with a
    /// loop at each corner, filling `rect`, `stroke` thick.
    Command {
        rect: [f32; 4],
        clip: Range,
        color: u32,
        stroke: f32,
    },
    /// The shapes after it are cut to these rows, up to the next one: what shows of an
    /// entry of the sidebar. `None` draws all the rows again.
    Rows(Option<Range>),
}

/// What the bar draws.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct BarScene {
    /// The rectangle of the active tab and its radius, painted with the background.
    pub hole: Option<([f32; 4], f32)>,
    /// The zone of the tabs, a pill in the color of the bar, and its radius.
    pub zone: ([f32; 4], f32),
    /// The top of the row of text.
    pub text_y: f32,
    /// The cell of the text of the bar, smaller than the one of the terminal.
    pub text_cell: (f32, f32),
    /// The top of the row of the text at the size of the terminal.
    pub big_y: f32,
    /// From back to front.
    pub shapes: Vec<Shape>,
    /// Where each tab was drawn.
    pub drawn: Vec<Drawn>,
}

/// What the tabs show, in the order of the labels.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BarContent<'a> {
    pub labels: &'a [String],
    pub active: usize,
    pub edit: Option<TabEdit>,
    pub hover: Option<TabHover>,
    /// The pointer is over the `+` that opens a tab.
    pub new_tab_hover: bool,
    pub shortcuts: &'a [Option<String>],
    pub activity: &'a [bool],
    pub activity_color: u32,
    /// What identifies each tab; empty to use the index.
    pub ids: &'a [u64],
}

/// Where a tab is drawn: its place in the layout, moved along a transition.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Drawn {
    pub id: u64,
    /// Its index now; `None` for a tab that is closing.
    pub index: Option<usize>,
    pub x: f32,
    pub width: f32,
    pub visible: Range,
    /// The width its content is laid out at: the one it has, or had, in the layout. The
    /// content stays centered in the tab while it grows or shrinks.
    pub content_width: f32,
    pub label: String,
    /// How much of its text shows, from 0 to 1.
    pub fade: f32,
}

/// The part of the way from `from` to `to` at `progress`.
fn lerp(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}

/// A color with its alpha times `fade`.
fn faded(color: u32, fade: f32) -> u32 {
    if fade >= 1.0 {
        return color;
    }
    let alpha = ((color >> 24) as f32 * fade.clamp(0.0, 1.0)).round() as u32;
    (color & 0x00ff_ffff) | alpha << 24
}

/// Where the tabs are drawn at `progress` (eased, 0 to 1) of the way from `from` to
/// `target`: the ones that stay slide and resize, the new ones grow from their middle and
/// the ones that left shrink to theirs, fading.
pub(crate) fn transition(from: &[Drawn], target: &[Drawn], progress: f32) -> Vec<Drawn> {
    let mut drawn: Vec<Drawn> = from
        .iter()
        .filter(|old| old.index.is_some() || old.width > 0.0)
        .filter(|old| target.iter().all(|new| new.id != old.id))
        .map(|old| {
            let width = old.width * (1.0 - progress);
            let x = old.x + (old.width - width) / 2.0;
            Drawn {
                index: None,
                x,
                width,
                visible: intersect(old.visible, Range::new(x, x + width)),
                fade: old.fade * (1.0 - progress),
                ..old.clone()
            }
        })
        .collect();
    drawn.extend(
        target
            .iter()
            .map(|new| match from.iter().find(|old| old.id == new.id) {
                Some(old) => Drawn {
                    x: lerp(old.x, new.x, progress),
                    width: lerp(old.width, new.width, progress),
                    visible: Range::new(
                        lerp(old.visible.start, new.visible.start, progress),
                        lerp(old.visible.end, new.visible.end, progress),
                    ),
                    fade: lerp(old.fade, new.fade, progress),
                    ..new.clone()
                },
                None => {
                    let width = new.width * progress;
                    let x = new.x + (new.width - width) / 2.0;
                    Drawn {
                        x,
                        width,
                        visible: intersect(new.visible, Range::new(x, x + width)),
                        fade: progress,
                        ..new.clone()
                    }
                }
            }),
    );
    drawn
}

/// The part of `a` inside `b`, empty at the start of `a` if none.
fn intersect(a: Range, b: Range) -> Range {
    let start = a.start.max(b.start);
    let end = a.end.min(b.end);
    if end > start {
        Range::new(start, end)
    } else {
        Range::new(a.start, a.start)
    }
}

/// The cells of `text` in at most `room` cells, cut with `…`, without the blanks around
/// it. `None` when nothing fits.
/// Where the tabs are in a bar `height` tall and how tall they are: [`BAR_INSET_PT`] in
/// from the top and the bottom, but never shorter than a cell (`cell`) while it fits.
/// The entries of the sidebar are as tall.
fn tab_row(height: f32, cell: f32, scale: f32) -> (f32, f32) {
    let inset = (BAR_INSET_PT * scale).round();
    let tab_height = height - 2.0 * inset;
    if tab_height < cell {
        let tab_height = cell.min(height);
        (((height - tab_height) / 2.0).floor(), tab_height)
    } else {
        (inset, tab_height)
    }
}

/// The cell of the text of the bar, smaller than `cell`, the one of the terminal.
fn text_cell(cell: (f32, f32)) -> (f32, f32) {
    (
        (cell.0 * TEXT_SCALE).round().max(1.0),
        (cell.1 * TEXT_SCALE).round().max(1.0),
    )
}

impl BarScene {
    /// Moves everything `dx` pixels to the right.
    fn shift(&mut self, dx: f32) {
        if dx == 0.0 {
            return;
        }
        let range = |range: &mut Range| {
            range.start += dx;
            range.end += dx;
        };
        if let Some((hole, _)) = &mut self.hole {
            hole[0] += dx;
        }
        self.zone.0[0] += dx;
        for shape in &mut self.shapes {
            match shape {
                Shape::Rect(rect) => {
                    rect.rect[0] += dx;
                    range(&mut rect.clip);
                }
                Shape::Text(run) => {
                    run.x += dx;
                    range(&mut run.clip);
                }
                Shape::Cross { rect, clip, .. }
                | Shape::Plus { rect, clip, .. }
                | Shape::Command { rect, clip, .. } => {
                    rect[0] += dx;
                    range(clip);
                }
                Shape::Rows(_) => {}
            }
        }
    }
}

/// Moves `entries` (the tops of their places in the layout) along a change of their
/// order: each one is `progress` (eased, 0 to 1) of the way from where `from` says the
/// entry with its id was drawn, and an entry that was not drawn is in its place. Without
/// ids for every entry, nothing moves. Returns where each one is drawn, by id.
fn glide_entries(
    entries: &mut [bamboo_ui::Rect],
    ids: &[u64],
    from: Option<(&[(u64, f32)], f32)>,
) -> Vec<(u64, f32)> {
    if ids.len() < entries.len() {
        return Vec::new();
    }
    entries
        .iter_mut()
        .zip(ids)
        .map(|(entry, &id)| {
            if let Some((from, progress)) = from
                && progress < 1.0
                && let Some(&(_, start)) = from.iter().find(|(drawn, _)| *drawn == id)
            {
                entry.y = start + (entry.y - start) * progress;
            }
            (id, entry.y)
        })
        .collect()
}

/// The sizes the sidebar is drawn with, in pixels.
#[derive(Clone, Copy, Debug)]
struct SidebarMetrics {
    colors: BarColors,
    /// The cell of the text of the bar.
    text: (f32, f32),
    /// The width of the lines of the `+`.
    stroke: f32,
    /// The width of the sidebar and the height of the window.
    size: (f32, f32),
    /// The width of the line down its right edge.
    edge: f32,
    /// Where that line starts: 0, or the bottom of the tab bar when the buttons of the
    /// window stand where it would be.
    line_top: f32,
    /// The width and the color of the line of activity of an entry.
    activity: (f32, u32),
}

/// The button that folds the sidebar: the icon of a window with its sidebar, a rounded
/// outline and a line down its left third, in the middle of a square as tall as the
/// tabs that takes the clicks. Nothing is drawn around it.
fn sidebar_toggle_shapes(rect: [f32; 4], colors: BarColors, scale: f32) -> Vec<Shape> {
    let [x, y, diameter, _] = rect;
    let clip = Range::new(x, x + diameter);
    let width = (diameter * 0.5).round();
    let height = (diameter * 0.4).round();
    let icon = [
        (x + (diameter - width) / 2.0).round(),
        (y + (diameter - height) / 2.0).round(),
        width,
        height,
    ];
    let stroke = (BORDER_PT * scale).round().max(1.0);
    vec![
        Shape::Rect(RectShape {
            rect: icon,
            clip,
            fill: 0,
            border: colors.text,
            radius: (2.0 * scale).round(),
        }),
        Shape::Rect(RectShape {
            rect: [(icon[0] + width / 3.0).round(), icon[1], stroke, height],
            clip,
            fill: colors.text,
            border: 0,
            radius: 0.0,
        }),
    ]
}

/// A straight line of the color of the borders over `rect`.
fn border_line(rect: [f32; 4], colors: BarColors) -> Shape {
    Shape::Rect(RectShape {
        rect,
        clip: Range::new(rect[0], rect[0] + rect[2]),
        fill: colors.border,
        border: 0,
        radius: 0.0,
    })
}

/// What the button that opens a window says next to its `+`.
pub const NEW_WINDOW_LABEL: &str = "New Space";

/// What the sidebar draws: a rounded card per window that fits, with the folder of its
/// active tab, the `+` that opens a window, and a line of the color of the borders down
/// its right edge, the whole height of the window, `edge` pixels wide. `size` is the
/// width of the sidebar and the height of the window. The entry `edit` names shows the
/// field of its name being edited instead of its label. The active window has the
/// background of the terminal and the border of the active tab; the others, the color
/// of the zone of the tabs, and the border while the pointer is over them.
fn sidebar_shapes(
    sidebar: &Sidebar,
    entries: &[SidebarEntry],
    active: usize,
    hover: Option<SidebarHit>,
    edit: Option<TabEdit>,
    metrics: SidebarMetrics,
    measure: &mut dyn Measure,
) -> Vec<Shape> {
    let SidebarMetrics {
        colors,
        text,
        stroke,
        size,
        edge,
        line_top,
        activity,
    } = metrics;
    let mut shapes = Vec::new();
    if size.0 > 0.0 && size.1 > line_top {
        shapes.push(border_line(
            [size.0 - edge, line_top, edge, size.1 - line_top],
            colors,
        ));
    }
    let card = |rect: bamboo_ui::Rect, fill, border| {
        Shape::Rect(RectShape {
            rect: [rect.x, rect.y, rect.width, rect.height],
            clip: Range::new(rect.x, rect.x + rect.width),
            fill,
            border,
            radius: sidebar.radius,
        })
    };
    let pad = sidebar.padding;
    // From the back to the front, so the entries of a stack go under the next ones and
    // the active one over everything; each one cut to the rows of it that show.
    for index in sidebar.back_to_front() {
        let (Some(rect), Some(entry)) = (sidebar.entries.get(index), entries.get(index)) else {
            continue;
        };
        let rect = *rect;
        let shown = sidebar
            .places
            .get(index)
            .map_or(Range::new(rect.y, rect.y + rect.height), |place| {
                place.visible
            });
        if shown.is_empty() {
            continue;
        }
        let is_active = index == active;
        // An entry going under the others fades as it goes, and its icon and name are
        // not drawn once less than half of the icon shows (as the tabs, H8.8 R10).
        let icon = sidebar.icon(rect);
        let fade = if is_active || shown.width() >= rect.height - 0.01 {
            1.0
        } else {
            ((shown.width() - icon.height / 2.0) / (rect.height / 2.0)).clamp(0.0, 1.0)
        };
        let hovered = hover == Some(SidebarHit::Entry(index));
        let (fill, border) = if is_active {
            (colors.active, colors.border)
        } else if hovered {
            (colors.bar, colors.border)
        } else {
            (colors.bar, 0)
        };
        shapes.push(Shape::Rows(Some(shown)));
        shapes.push(card(rect, fill, border));
        if entry.activity {
            // Down the right edge, over the line that parts the sidebar from the
            // terminal, as tall as the card; the cards end before it.
            let (width, color) = activity;
            let x = size.0 - width;
            shapes.push(Shape::Rect(RectShape {
                rect: [x, rect.y, width, rect.height],
                clip: Range::new(x, size.0),
                fill: color,
                border: 0,
                radius: 0.0,
            }));
        }
        if fade <= 0.0 {
            continue;
        }
        // The icon: a rounded square of its color, with the first letter of the folder
        // in the middle. A sidebar narrower than the icon (peeking from nothing) cuts it
        // at the edge of its card.
        let icon_clip = Range::new(icon.x, (icon.x + icon.width).min(rect.x + rect.width));
        shapes.push(Shape::Rect(RectShape {
            rect: [icon.x, icon.y, icon.width, icon.height],
            clip: icon_clip,
            fill: faded(pack_color(entry.icon), fade),
            border: if colors.icon_border == 0 {
                0
            } else {
                faded(colors.icon_border, fade)
            },
            radius: sidebar.icon_radius.min(icon.width.min(icon.height) / 2.0),
        }));
        let letter: String = entry
            .label
            .chars()
            .next()
            .map(|first| first.to_uppercase().collect())
            .unwrap_or_default();
        if let Some((chars, width)) = fit_text(measure, &letter, icon.width, true, false) {
            shapes.push(Shape::Text(TextRun {
                x: (icon.x + (icon.width - width) / 2.0).round(),
                chars,
                fg: faded(pack_color(icon_letter_color(entry.icon)), fade),
                clip: icon_clip,
                big: false,
                y: Some((icon.y + (icon.height - text.1) / 2.0).round()),
                bold: true,
            }));
        }
        // The folder, after the icon: in bold in the active entry.
        let text_x = icon.x + icon.width + pad;
        let room = (rect.x + rect.width - pad - text_x).max(0.0);
        let clip = Range::new(rect.x, rect.x + rect.width);
        let fg = faded(if is_active { colors.text } else { colors.dim }, fade);
        let y = (rect.y + (rect.height - text.1) / 2.0).round();
        if let Some(edit) = edit.filter(|edit| edit.index == index) {
            field_shapes(
                &mut shapes,
                measure,
                Field {
                    x: text_x,
                    y,
                    run_y: Some(y),
                    cell: text,
                    colors,
                    clip,
                    bold: is_active,
                },
                &entry.label,
                edit,
                room,
            );
        } else if let Some((chars, _)) = fit_text(measure, &entry.label, room, is_active, false) {
            shapes.push(Shape::Text(TextRun {
                x: text_x.round(),
                chars,
                fg,
                clip,
                big: false,
                y: Some(y),
                bold: is_active,
            }));
        }
    }
    shapes.push(Shape::Rows(None));
    if let Some(button) = sidebar.new_window {
        let border = if hover == Some(SidebarHit::NewWindow) {
            colors.border
        } else {
            0
        };
        shapes.push(card(button, colors.bar, border));
        // The `+` where the icons of the entries are and the label where their folders
        // are: folded, only the `+` fits, in the middle.
        let slot = sidebar.icon(button);
        let side = (text.1 * 0.7).round();
        let clip = Range::new(button.x, button.x + button.width);
        shapes.push(Shape::Plus {
            rect: [
                (slot.x + (slot.width - side) / 2.0).round(),
                (slot.y + (slot.height - side) / 2.0).round(),
                side,
                side,
            ],
            clip,
            color: colors.text,
            stroke,
        });
        let text_x = slot.x + slot.width + pad;
        let room = (button.x + button.width - pad - text_x).max(0.0);
        if let Some((chars, _)) = fit_text(measure, NEW_WINDOW_LABEL, room, false, false) {
            shapes.push(Shape::Text(TextRun {
                x: text_x.round(),
                chars,
                fg: colors.dim,
                clip,
                big: false,
                y: Some((button.y + (button.height - text.1) / 2.0).round()),
                bold: false,
            }));
        }
    }
    shapes
}

/// Where things go inside the tabs.
/// What one tab shows.
struct TabText<'a> {
    label: &'a str,
    shortcut: Option<&'a str>,
    /// The pointer is over it: it shows its `×`.
    hovered: bool,
    /// The pointer is over its `×`: a ring shows around it.
    close_hovered: bool,
    /// Its name is being edited.
    edit: Option<TabEdit>,
    active: bool,
    /// How much of its text shows, from 0 to 1.
    fade: f32,
}

struct TabFrame<'a> {
    strip: &'a TabStrip,
    scale: f32,
    cell: (f32, f32),
    /// The cell of the text, smaller than `cell`.
    text: (f32, f32),
    text_y: f32,
    /// The top of the row of text at the size of the terminal, and its baseline.
    big_y: f32,
    baseline: f32,
    colors: BarColors,
}

/// A part of a shortcut and the pixels it takes.
enum Piece {
    Key(String, f32),
    Gap(f32),
    /// The `⌘`, drawn as a shape of this side.
    Command(f32),
    /// Another modifier, a glyph.
    Modifier(char, f32),
}

impl Piece {
    fn width(&self) -> f32 {
        match self {
            Piece::Key(_, width)
            | Piece::Gap(width)
            | Piece::Command(width)
            | Piece::Modifier(_, width) => *width,
        }
    }
}

/// A shortcut split into its modifiers and its key, which are drawn a little apart.
fn shortcut_parts(text: &str) -> (String, String) {
    let split = text
        .char_indices()
        .find(|(_, ch)| !"⌃⌥⇧⌘".contains(*ch))
        .map_or(text.len(), |(at, _)| at);
    (text[..split].to_owned(), text[split..].to_owned())
}

impl TabFrame<'_> {
    /// The pixels a shortcut takes: its cells, and the gap between the modifiers and the
    /// key.
    fn shortcut_width(&self, measure: &mut dyn Measure, text: &str) -> f32 {
        self.shortcut_pieces(measure, text)
            .iter()
            .map(Piece::width)
            .sum()
    }

    /// What a shortcut draws, from right to left: its key, a gap, and its modifiers, at
    /// the size of the text of the terminal.
    fn shortcut_pieces(&self, measure: &mut dyn Measure, text: &str) -> Vec<Piece> {
        let (mods, key) = shortcut_parts(text);
        let cell = self.cell.0;
        let mut pieces = Vec::new();
        if !key.is_empty() {
            let chars: Vec<char> = key.chars().collect();
            let width = measure.width(&chars, false, true);
            pieces.push(Piece::Key(key, width));
            if !mods.is_empty() {
                pieces.push(Piece::Gap((cell * SHORTCUT_GAP_CELLS).round()));
            }
        }
        for ch in mods.chars().rev() {
            pieces.push(if ch == '⌘' {
                Piece::Command((cell * COMMAND_CELLS).round())
            } else {
                Piece::Modifier(ch, measure.width(&[ch], false, true))
            });
        }
        pieces
    }

    /// The title (or the field of the name being edited), the shortcut and the `×` of a
    /// tab laid out `width` wide from `x`, cut to `clip`. The title is centered in the
    /// tab: it keeps the same room on both sides, the larger of what the `×` and the
    /// shortcut need.
    fn content(
        &self,
        shapes: &mut Vec<Shape>,
        measure: &mut dyn Measure,
        x: f32,
        width: f32,
        text: TabText<'_>,
        clip: Range,
    ) {
        let TabText {
            label,
            shortcut,
            hovered,
            close_hovered,
            edit,
            active,
            fade,
        } = text;
        let (cell, _) = self.text;
        // The `×` takes a cell of the terminal, where the click finds it.
        let close = self.cell.0;
        let padding = self.strip.padding();
        // Half a cell of air between the title and what is beside it.
        let room = |side: f32| -> f32 {
            (width - 2.0 * (padding + side.max(close) + cell / 2.0)).max(0.0)
        };
        let shortcut = shortcut.map(|text| (text, self.shortcut_width(measure, text)));
        let (shortcut, title_room) = match shortcut {
            Some((text, side)) if room(side) >= MIN_TITLE_CELLS * cell => (Some(text), room(side)),
            _ => (None, room(close)),
        };
        let side = (width - title_room) / 2.0;
        let run = |x: f32, chars: Vec<char>, fg, big| {
            Shape::Text(TextRun {
                x: x.round(),
                chars,
                fg: faded(fg, fade),
                clip,
                big,
                y: None,
                bold: false,
            })
        };
        if let Some(edit) = edit {
            let field = Field {
                x: x + side,
                y: self.text_y,
                run_y: None,
                cell: self.text,
                colors: self.colors,
                clip,
                bold: false,
            };
            field_shapes(shapes, measure, field, label, edit, title_room);
        } else if let Some((chars, title_width)) =
            fit_text(measure, label, title_room, false, false)
        {
            let start = x + (width - title_width) / 2.0;
            let fg = if active {
                self.colors.text
            } else {
                self.colors.dim
            };
            shapes.push(run(start, chars, fg, false));
        }
        if let Some(text) = shortcut {
            let color = faded(self.colors.dim, fade);
            let mut right = x + width - padding;
            for piece in self.shortcut_pieces(measure, text) {
                right -= piece.width();
                match piece {
                    Piece::Key(key, _) => {
                        shapes.push(run(right, key.chars().collect(), self.colors.dim, true));
                    }
                    Piece::Gap(_) => {}
                    Piece::Command(side) => {
                        // On the baseline, as tall as a capital.
                        let top = (self.big_y + self.baseline - side).round();
                        shapes.push(Shape::Command {
                            rect: [right.round(), top, side, side],
                            clip,
                            color,
                            stroke: (COMMAND_STROKE_PT * self.scale).max(1.0),
                        });
                    }
                    Piece::Modifier(ch, _) => {
                        shapes.push(run(right, vec![ch], self.colors.dim, true));
                    }
                }
            }
        }
        if hovered && edit.is_none() {
            let height = self.text.1;
            let side = (close * CLOSE_CELLS).round();
            let left = (x + padding + (close - side) / 2.0).round();
            let top = (self.text_y + (height - side) / 2.0).round();
            if close_hovered {
                let ring = (side * CLOSE_RING).round();
                let (cx, cy) = (left + side / 2.0, top + side / 2.0);
                shapes.push(Shape::Rect(RectShape {
                    rect: [cx - ring / 2.0, cy - ring / 2.0, ring, ring],
                    clip,
                    fill: 0,
                    border: faded(self.colors.border, fade),
                    radius: ring / 2.0,
                }));
            }
            shapes.push(Shape::Cross {
                rect: [left, top, side, side],
                clip,
                color: faded(self.colors.text, fade),
                stroke: (CLOSE_STROKE_PT * self.scale).max(1.0),
            });
        }
    }
}

/// Where a field being edited goes and how it looks.
#[derive(Clone, Copy)]
struct Field {
    /// Where its text starts and the top of its row.
    x: f32,
    y: f32,
    /// The row its text runs give: `None` is the one of the tab bar.
    run_y: Option<f32>,
    /// The cell of the text.
    cell: (f32, f32),
    colors: BarColors,
    clip: Range,
    /// Its text is drawn with the bold face (the name of an entry of the sidebar).
    bold: bool,
}

/// A name being edited at `field`, in `room` pixels: its text, and its cursor (a block
/// over the character it is on, which shows inverted, or after the end) or its
/// selection. The text shows from its start when the cursor fits; otherwise from the
/// first character that leaves the cursor in. The tabs and the entries of the sidebar
/// draw it alike.
fn field_shapes(
    shapes: &mut Vec<Shape>,
    measure: &mut dyn Measure,
    field: Field,
    text: &str,
    edit: TabEdit,
    room: f32,
) {
    let Field {
        x,
        y,
        run_y,
        cell: (cell, height),
        colors,
        clip,
        bold,
    } = field;
    let x = x.round();
    let chars: Vec<char> = text.chars().collect();
    let cursor = edit.cursor.min(chars.len());
    // Where each character starts, and the end.
    let starts: Vec<f32> = (0..=chars.len())
        .map(|count| measure.width(&chars[..count], bold, false))
        .collect();
    let cursor_width = if cursor < chars.len() {
        starts[cursor + 1] - starts[cursor]
    } else {
        cell
    };
    let mut first = 0;
    while first < cursor && starts[cursor] + cursor_width - starts[first] > room {
        first += 1;
    }
    let mut end = first;
    while end < chars.len() && starts[end + 1] - starts[first] <= room {
        end += 1;
    }
    let at = |index: usize| x + starts[index] - starts[first];
    let rect = |from: f32, width: f32, fill| {
        Shape::Rect(RectShape {
            rect: [from, y, width, height],
            clip,
            fill,
            border: 0,
            radius: 0.0,
        })
    };
    let run = |from: f32, chars: Vec<char>, fg| {
        Shape::Text(TextRun {
            x: from,
            chars,
            fg,
            clip,
            big: false,
            y: run_y,
            bold,
        })
    };
    let shown = chars[first..end].to_vec();
    if let Some((start, count)) = edit.composing {
        // A line under what is being composed, cut to what shows of it.
        let from = start.clamp(first, end);
        let to = (start + count).clamp(first, end);
        let thickness = (height / 16.0).round().max(1.0);
        if to > from {
            shapes.push(rect(at(from), at(to) - at(from), colors.text));
            if let Some(Shape::Rect(line)) = shapes.last_mut() {
                line.rect[1] = y + height - thickness;
                line.rect[3] = thickness;
            }
        }
    }
    if edit.selected {
        if !shown.is_empty() {
            shapes.push(rect(x, at(end) - x, colors.dim));
            shapes.push(run(x, shown, colors.inverse));
        }
        return;
    }
    if shown.iter().any(|ch| *ch != ' ') {
        shapes.push(run(x, shown, colors.text));
    }
    // The cursor over the text, and the character under it again, inverted.
    shapes.push(rect(at(cursor), cursor_width, colors.text));
    if let Some(&ch) = chars.get(cursor).filter(|ch| **ch != ' ' && cursor < end) {
        shapes.push(run(at(cursor), vec![ch], colors.inverse));
    }
}

/// Where each tab goes in the layout, with nothing animated.
fn targets(content: &BarContent<'_>, strip: &TabStrip) -> Vec<Drawn> {
    strip
        .tabs
        .iter()
        .map(|place| Drawn {
            id: content
                .ids
                .get(place.index)
                .copied()
                .filter(|_| content.ids.len() == content.labels.len())
                .unwrap_or(place.index as u64),
            index: Some(place.index),
            x: place.x,
            width: strip.width,
            visible: place.visible,
            content_width: strip.width,
            label: content.labels[place.index].clone(),
            fade: 1.0,
        })
        .collect()
}

/// What a bar of `size` shows with `content`, scrolled as `options` says. With `from`,
/// the tabs are on their way from where they were drawn then, `progress` (eased, 0 to 1)
/// of the way.
pub(crate) fn bar_scene(
    content: &BarContent<'_>,
    size: BarSize,
    options: StripOptions,
    colors: BarColors,
    from: Option<(&[Drawn], f32)>,
    measure: &mut dyn Measure,
) -> BarScene {
    let strip = TabStrip::layout(
        content.labels.len(),
        content.active,
        StripBar {
            width: size.width,
            height: size.height,
            cell: size.cell.0,
            scale: size.scale,
        },
        options,
    );
    let target = targets(content, &strip);
    let drawn = match from {
        Some((from, progress)) if progress < 1.0 => transition(from, &target, progress),
        _ => target,
    };
    let scale = size.scale;
    let (tab_y, tab_height) = tab_row(size.height, size.cell.1, scale);
    let gap = (TAB_GAP_PT * scale / 2.0).round();
    let whole = Range::new(0.0, size.width);
    let rect_of = |tab: &Drawn| {
        let width = (tab.width - 2.0 * gap).max(0.0);
        [tab.x + gap, tab_y, width, tab_height]
    };
    // Rounded corners like the entries of the sidebar, never more than half the tab, so
    // a tab that grows from nothing stays rounded.
    let corner = size.radius.min(tab_height / 2.0);
    let radius_of = |tab: &Drawn| corner.min(rect_of(tab)[2] / 2.0);
    let text = text_cell(size.cell);
    let frame = TabFrame {
        strip: &strip,
        scale,
        cell: size.cell,
        text,
        text_y: ((size.height - text.1) / 2.0).floor().max(0.0),
        big_y: ((size.height - size.cell.1) / 2.0).floor().max(0.0),
        baseline: size.baseline,
        colors,
    };
    let of_index = |index: usize| drawn.iter().find(|tab| tab.index == Some(index));
    let mut scene = BarScene {
        hole: of_index(content.active).map(|tab| (rect_of(tab), radius_of(tab))),
        zone: {
            // Around the tabs, as tall as they are: from the start of the first to the
            // end of the last, so their corners meet its own.
            let start = strip.zone().start + gap;
            let end = strip.zone().end - gap;
            ([start, tab_y, (end - start).max(0.0), tab_height], corner)
        },
        text_y: frame.text_y,
        text_cell: text,
        big_y: frame.big_y,
        shapes: Vec::new(),
        drawn: Vec::new(),
    };
    let shapes = &mut scene.shapes;
    // The tabs that are closing go behind, then the others from the back to the front.
    let order = drawn
        .iter()
        .filter(|tab| tab.index.is_none())
        .chain(strip.back_to_front().into_iter().filter_map(of_index));
    for tab in order {
        let clip = tab.visible;
        if clip.is_empty() {
            continue;
        }
        let active = tab.index == Some(content.active);
        let stacked = tab
            .index
            .and_then(|index| strip.tabs.get(index))
            .is_some_and(|place| place.stack.is_some());
        // A tab in a stack shows too little for a border: a bit of it would look like a
        // stray mark.
        let hovered =
            !stacked && tab.index.is_some() && content.hover.map(|hover| hover.index) == tab.index;
        if active || hovered {
            // The active tab has its border; another one, while the pointer is over it,
            // cut to what shows of it.
            shapes.push(Shape::Rect(RectShape {
                rect: rect_of(tab),
                clip: if active { whole } else { clip },
                fill: 0,
                border: colors.border,
                radius: radius_of(tab),
            }));
        }
        let mut fade = tab.fade;
        if !active && stacked {
            // A tab going under the others fades as it goes, so no sliver of its text
            // is left at the edge.
            fade *= ((clip.width() - 2.0 * size.cell.0) / (tab.width / 2.0)).clamp(0.0, 1.0);
        }
        if !active && (clip.width() < 2.0 * size.cell.0 || fade <= 0.0) {
            continue;
        }
        let index = tab.index;
        let text = TabText {
            label: &tab.label,
            shortcut: index
                .and_then(|index| content.shortcuts.get(index))
                .and_then(Option::as_deref),
            hovered: index.is_some() && content.hover.map(|hover| hover.index) == index,
            close_hovered: index
                .is_some_and(|index| content.hover == Some(TabHover { index, close: true })),
            edit: content.edit.filter(|edit| Some(edit.index) == index),
            active,
            fade,
        };
        let x = tab.x + (tab.width - tab.content_width) / 2.0;
        frame.content(shapes, measure, x, tab.content_width, text, clip);
    }
    let activity_height = activity_line_height(f64::from(scale)).min(size.height as u32) as f32;
    for tab in &drawn {
        let Some(index) = tab.index else {
            continue;
        };
        if !content.activity.get(index).copied().unwrap_or(false) {
            continue;
        }
        let radius = radius_of(tab);
        let start = tab.visible.start.max(tab.x + radius);
        let end = tab.visible.end.min(tab.x + tab.width - radius);
        if end > start {
            shapes.push(Shape::Rect(RectShape {
                rect: [
                    start,
                    size.height - activity_height,
                    end - start,
                    activity_height,
                ],
                clip: whole,
                fill: content.activity_color,
                border: 0,
                radius: 0.0,
            }));
        }
    }
    if let Some(button) = strip.new_tab {
        // A rounded square as tall as the tabs, after the gap at the start of the
        // button: a card like the button that opens a window in the sidebar.
        let diameter = tab_height.min(button.width()).round();
        let left = button.end - diameter;
        let center = (left + diameter / 2.0, tab_y + tab_height / 2.0);
        if diameter > 0.0 {
            shapes.push(Shape::Rect(RectShape {
                rect: [left, tab_y, diameter, diameter],
                clip: whole,
                fill: colors.bar,
                // Under the pointer it shows its border, like the button that opens a
                // window in the sidebar.
                border: if content.new_tab_hover {
                    colors.border
                } else {
                    0
                },
                radius: size.radius.min(diameter / 2.0),
            }));
            let side = (diameter * PLUS_SIZE).round();
            shapes.push(Shape::Plus {
                rect: [center.0 - side / 2.0, center.1 - side / 2.0, side, side],
                clip: whole,
                color: colors.text,
                stroke: (CLOSE_STROKE_PT * scale).max(1.0),
            });
        }
    }
    scene.drawn = drawn;
    scene
}

/// One instance of the bar as the GPU reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BarInstance {
    pub rect: [f32; 4],
    pub clip: Range,
    pub color: u32,
    pub border: u32,
    pub radius: f32,
    /// `0` for a rectangle; otherwise the slot of a glyph.
    pub glyph: u32,
    /// The rows drawn, from top to bottom.
    pub rows: Range,
}

impl BarInstance {
    pub fn write(&self, out: &mut Vec<u8>) {
        for value in self.rect {
            out.extend_from_slice(&value.to_le_bytes());
        }
        out.extend_from_slice(&self.clip.start.to_le_bytes());
        out.extend_from_slice(&self.clip.end.to_le_bytes());
        out.extend_from_slice(&self.color.to_le_bytes());
        out.extend_from_slice(&self.border.to_le_bytes());
        out.extend_from_slice(&self.radius.to_le_bytes());
        out.extend_from_slice(&self.glyph.to_le_bytes());
        out.extend_from_slice(&self.rows.start.to_le_bytes());
        out.extend_from_slice(&self.rows.end.to_le_bytes());
    }
}

impl GridRenderer {
    /// Shows the tabs `labels` in the bar, with `active` as the active one. The bar is
    /// built again on the next frame only when something changed.
    pub fn set_tab_bar(&mut self, labels: &[&str], active: usize) {
        let same = self.tab_bar.active == active
            && self
                .tab_bar
                .labels
                .iter()
                .map(String::as_str)
                .eq(labels.iter().copied());
        if same {
            return;
        }
        self.tab_bar.labels = labels.iter().map(|label| label.to_string()).collect();
        self.tab_bar.active = active;
        self.tab_bar.dirty = true;
    }

    /// How narrow the tabs get and how far the row of tabs is scrolled.
    pub fn set_tab_strip(&mut self, options: StripOptions) {
        if self.tab_bar.strip != options {
            self.tab_bar.strip = options;
            self.tab_bar.dirty = true;
        }
    }

    /// What identifies each tab, in the order of the labels. When it changes (a tab
    /// opened, closed or moved) the tabs glide from where they were drawn to their new
    /// places.
    pub fn set_tab_ids(&mut self, ids: &[u64]) {
        if self.tab_bar.ids == ids {
            return;
        }
        if !self.tab_bar.ids.is_empty() && !self.tab_bar.drawn.is_empty() {
            self.tab_bar.transition = Some((self.tab_bar.drawn.clone(), Instant::now()));
        }
        self.tab_bar.ids = ids.to_vec();
        self.tab_bar.dirty = true;
    }

    /// What identifies each window of the sidebar, in the order of the entries. When it
    /// changes (a window moved or closed) the entries glide from where they were drawn
    /// to their new places, as the tabs do.
    pub fn set_sidebar_ids(&mut self, ids: &[u64]) {
        if self.tab_bar.sidebar_ids == ids {
            return;
        }
        if !self.tab_bar.sidebar_ids.is_empty() && !self.tab_bar.sidebar_drawn.is_empty() {
            self.tab_bar.sidebar_transition =
                Some((self.tab_bar.sidebar_drawn.clone(), Instant::now()));
        }
        self.tab_bar.sidebar_ids = ids.to_vec();
        self.tab_bar.dirty = true;
    }

    /// Forgets the tabs drawn so far: the next ones appear in their places without
    /// gliding, as when another window of the sidebar is shown.
    pub fn reset_tab_ids(&mut self) {
        self.tab_bar.ids.clear();
        self.tab_bar.drawn.clear();
        self.tab_bar.transition = None;
        self.tab_bar.dirty = true;
    }

    /// Whether the tabs are still gliding to their places: the bar needs more frames.
    pub fn tab_bar_animating(&self) -> bool {
        self.tab_bar.animating()
    }

    /// Whether the pointer is over the `+` that opens a tab, which then shows its border.
    pub fn set_new_tab_hover(&mut self, hover: bool) {
        if self.tab_bar.new_tab_hover != hover {
            self.tab_bar.new_tab_hover = hover;
            self.tab_bar.dirty = true;
        }
    }

    /// The tab under the pointer, which shows its `×`, or `None`.
    pub fn set_tab_hover(&mut self, hover: Option<TabHover>) {
        if self.tab_bar.hover != hover {
            self.tab_bar.hover = hover;
            self.tab_bar.dirty = true;
        }
    }

    /// The shortcut each tab shows on its right, in the order of the labels.
    pub fn set_tab_shortcuts(&mut self, shortcuts: &[Option<String>]) {
        if self.tab_bar.shortcuts != shortcuts {
            self.tab_bar.shortcuts = shortcuts.to_vec();
            self.tab_bar.dirty = true;
        }
    }

    /// Marks with the line of activity the tabs that are `true` in `activity`, in the
    /// order of the labels.
    pub fn set_tab_activity(&mut self, activity: &[bool]) {
        if self.tab_bar.activity != activity {
            self.tab_bar.activity = activity.to_vec();
            self.tab_bar.dirty = true;
        }
    }

    /// The font of the text of the tab bar and the sidebar, loaded at `size_pt`: from now
    /// on its size does not change with the one of the terminal. The tab bar may change
    /// height with it: the caller fits the grid to the window again.
    pub fn set_bar_font(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        font: Font,
        size_pt: f32,
    ) {
        self.bar_font = Some(BarFont::new(device, font, size_pt));
        self.bar_gpu.bind_group = None;
        self.tab_bar.transition = None;
        self.tab_bar.dirty = true;
        self.invalidate_all();
        self.write_uniforms(queue);
    }

    /// The cell of the font of the bars, at its full size: the text of the bars is
    /// [`TEXT_SCALE`] of it.
    pub fn bar_cell_metrics(&self) -> CellMetrics {
        self.bar_font
            .as_ref()
            .map_or_else(|| self.font.cell_metrics(), |bar| bar.font.cell_metrics())
    }

    /// The atlas slot of a glyph of the bars, or a blank one when the atlas is full.
    fn bar_glyph_slot(&mut self, queue: &wgpu::Queue, glyph: &LineGlyph, style: FaceStyle) -> u32 {
        let Some(bar) = &mut self.bar_font else {
            return self
                .glyph_slot(queue, &glyph.glyph, style, true)
                .unwrap_or(BLANK_SLOT);
        };
        let (slot, pad) = (bar.slot, bar.pad);
        let font = &mut bar.font;
        if font.is_color(&glyph.glyph) {
            if bar.color_atlas.ensure(&self.device) {
                // The shader reads the atlas that now exists instead of the 1×1 texture.
                self.bar_gpu.bind_group = None;
            }
            bar.color_atlas
                .slot_with(queue, &glyph.glyph, &mut self.color_scratch, |out| {
                    font.rasterize_line_color(glyph, slot, pad, out);
                })
                .map_or(BLANK_SLOT, |slot| slot | COLOR_BIT)
        } else {
            bar.atlas
                .slot_with(queue, &glyph.glyph, style, |out| {
                    font.rasterize_line_glyph(glyph, style, slot, pad, out);
                })
                .unwrap_or(BLANK_SLOT)
        }
    }

    /// The width of the sidebar in points; 0 is no sidebar. The tab bar and the grid
    /// start after it: the caller fits the grid to the window again.
    pub fn set_sidebar(&mut self, queue: &wgpu::Queue, width_pt: f32) {
        if self.tab_bar.sidebar_pt != width_pt {
            self.tab_bar.sidebar_pt = width_pt;
            self.tab_bar.dirty = true;
            self.invalidate_all();
            self.write_uniforms(queue);
        }
    }

    /// The room the buttons of the window take at the left of the top row, in points;
    /// 0 when there are none (full screen).
    pub fn set_title_buttons(&mut self, width_pt: f32) {
        if self.tab_bar.title_buttons_pt != width_pt {
            self.tab_bar.title_buttons_pt = width_pt;
            self.tab_bar.dirty = true;
        }
    }

    fn top_row_left(&self) -> u32 {
        let buttons = (f64::from(self.tab_bar.title_buttons_pt) * self.settings.scale_factor)
            .round()
            .max(0.0) as u32;
        self.sidebar_width().max(buttons)
    }

    /// The button that folds and unfolds the sidebar, in physical pixels: a circle as
    /// tall as the tabs in the top row of the sidebar, as far left of its line as the
    /// `+` is from the right edge. `None` without a sidebar, or when the sidebar is too
    /// narrow for it next to the buttons of the window (or to its margin, without them).
    pub fn sidebar_toggle_rect(&self) -> Option<[f32; 4]> {
        let width = self.sidebar_drawn_width() as f32;
        if width <= 0.0 || self.tab_bar.no_sidebar_toggle {
            return None;
        }
        let scale = self.settings.scale_factor as f32;
        let (y, height) = tab_row(
            self.tab_bar_height() as f32,
            self.bar_cell_metrics().height as f32,
            scale,
        );
        let diameter = height.round();
        let margin = (STRIP_MARGIN_PT * scale).round();
        let x = width - margin - diameter;
        let buttons = (self.tab_bar.title_buttons_pt * scale).round();
        (x >= buttons.max(margin)).then_some([x, y, diameter, diameter])
    }

    /// Where the tab bar starts, in physical pixels: after the sidebar, and after the
    /// buttons of the window when the sidebar is narrower than them.
    pub fn tab_bar_left(&self) -> u32 {
        self.top_row_left()
    }

    /// The width of the sidebar in physical pixels: 0 without one. The terminal and the
    /// tab bar start after it.
    pub fn sidebar_width(&self) -> u32 {
        (f64::from(self.tab_bar.sidebar_pt) * self.settings.scale_factor)
            .round()
            .max(0.0) as u32
    }

    /// The width the sidebar is drawn with, in physical pixels: the one it peeks with
    /// over the terminal, or else [`Self::sidebar_width`]. Its entries, its button and
    /// the clicks on them are placed in it.
    pub fn sidebar_drawn_width(&self) -> u32 {
        match self.tab_bar.sidebar_overlay_pt {
            Some(width_pt) => (f64::from(width_pt) * self.settings.scale_factor)
                .round()
                .max(0.0) as u32,
            None => self.sidebar_width(),
        }
    }

    /// Draws the sidebar `width_pt` wide over the terminal and the tab bar, with an
    /// opaque background, without moving them: the sidebar peeks. `None` draws it as wide
    /// as it moves the terminal aside again. Only the bar is drawn again, not the grid.
    pub fn set_sidebar_overlay(&mut self, width_pt: Option<f32>) {
        if self.tab_bar.sidebar_overlay_pt != width_pt {
            self.tab_bar.sidebar_overlay_pt = width_pt;
            self.tab_bar.dirty = true;
        }
    }

    /// Whether the button that folds and unfolds the sidebar is drawn and takes clicks.
    pub fn set_sidebar_toggle(&mut self, shown: bool) {
        if self.tab_bar.no_sidebar_toggle == shown {
            self.tab_bar.no_sidebar_toggle = !shown;
            self.tab_bar.dirty = true;
        }
    }

    /// How far the column of entries of the sidebar is scrolled, in pixels. The layout
    /// limits it to what the column has to scroll.
    pub fn set_sidebar_scroll(&mut self, scroll: f32) {
        if self.tab_bar.sidebar_scroll != scroll {
            self.tab_bar.sidebar_scroll = scroll;
            self.tab_bar.dirty = true;
        }
    }

    /// Where the entries of `count` windows and the `+` go in the sidebar, in pixels of
    /// the window: the renderer draws them there, and the clicks find them there.
    pub fn sidebar_layout_of(&self, count: usize) -> Sidebar {
        let metrics = self.bar_cell_metrics();
        let scale = self.settings.scale_factor as f32;
        let mut sidebar = Sidebar::layout(
            count,
            self.tab_bar.sidebar_active,
            SidebarBar {
                width: self.sidebar_drawn_width() as f32,
                height: self.surface_size.1 as f32,
                top: self.tab_bar_height() as f32,
                entry: tab_row(
                    self.tab_bar_height() as f32,
                    metrics.height as f32,
                    self.settings.scale_factor as f32,
                )
                .1,
                scale,
            },
            self.tab_bar.sidebar_scroll,
        );
        // The corners the configuration sets (H8.11); where things go does not change.
        sidebar.radius = self.tab_bar.style.radius_pt * scale;
        sidebar.icon_radius = self.tab_bar.style.icon_radius_pt * scale;
        sidebar
    }

    /// How many cells of text the label of an entry has room for at the width the
    /// sidebar has now, as [`sidebar_shapes`] places it.
    pub fn sidebar_label_cells(&self) -> usize {
        let sidebar = self.sidebar_layout_of(0);
        let Some(entry) = sidebar.new_window else {
            return 0;
        };
        let metrics = self.bar_cell_metrics();
        let text = text_cell((metrics.width as f32, metrics.height as f32));
        let icon = sidebar.icon(entry);
        let text_x = icon.x + icon.width + sidebar.padding;
        ((entry.x + entry.width - sidebar.padding - text_x) / text.0)
            .floor()
            .max(0.0) as usize
    }

    fn sidebar_layout(&self) -> Sidebar {
        self.sidebar_layout_of(self.tab_bar.sidebar_entries.len())
    }

    /// The windows of the sidebar, in order, and which one is active.
    pub fn set_sidebar_entries(&mut self, entries: &[SidebarEntry], active: usize) {
        if self.tab_bar.sidebar_entries != entries || self.tab_bar.sidebar_active != active {
            self.tab_bar.sidebar_entries = entries.to_vec();
            self.tab_bar.sidebar_active = active;
            self.tab_bar.dirty = true;
        }
    }

    /// What of the sidebar is under the pointer: it shows its border.
    pub fn set_sidebar_hover(&mut self, hover: Option<SidebarHit>) {
        if self.tab_bar.sidebar_hover != hover {
            self.tab_bar.sidebar_hover = hover;
            self.tab_bar.dirty = true;
        }
    }

    /// Shows the label of an entry of the sidebar as a field being edited, or no field
    /// with `None`. Give it the entries first, with the text being edited in its label.
    pub fn set_sidebar_edit(&mut self, edit: Option<TabEdit>) {
        if self.tab_bar.sidebar_edit != edit {
            self.tab_bar.sidebar_edit = edit;
            self.tab_bar.dirty = true;
        }
    }

    /// The colors and the opacity of the bar that the configuration sets.
    pub fn set_tab_bar_style(&mut self, style: TabBarStyle) {
        if self.tab_bar.style != style {
            self.tab_bar.style = style;
            self.tab_bar.dirty = true;
        }
    }

    /// The color of the line of activity.
    pub fn set_tab_activity_color(&mut self, color: Rgb) {
        if self.tab_bar.activity_color != Some(color) {
            self.tab_bar.activity_color = Some(color);
            self.tab_bar.dirty = true;
        }
    }

    /// Shows the label of a tab as a field being edited, or no field with `None`. Give
    /// it the labels first, with the text being edited in its tab.
    pub fn set_tab_edit(&mut self, edit: Option<TabEdit>) {
        if self.tab_bar.edit != edit {
            self.tab_bar.edit = edit;
            self.tab_bar.dirty = true;
        }
    }

    /// Shows the box of a search over the terminal, or none with `None`.
    pub fn set_search_box(&mut self, search: Option<SearchBox>) {
        if self.tab_bar.search != search {
            self.tab_bar.search = search;
            self.tab_bar.dirty = true;
        }
    }

    /// Builds the instances of the bar into its buffer, which grows only when the bar
    /// needs more than it holds, and its uniform block.
    pub(super) fn write_tab_bar(&mut self, queue: &wgpu::Queue) {
        self.tab_bar.dirty = false;
        self.bar_gpu.count = 0;
        let height = self.tab_bar_height();
        if height == 0 || self.surface_size.0 == 0 {
            return;
        }
        let metrics = self.bar_cell_metrics();
        // The tab bar starts after the sidebar, and after the buttons of the window.
        let sidebar_width = self.sidebar_width() as f32;
        let left = self.tab_bar_left() as f32;
        let row_left = self.top_row_left() as f32;
        let toggle = self.sidebar_toggle_rect();
        if self.surface_size.0 as f32 <= left {
            return;
        }
        let size = BarSize {
            width: self.surface_size.0 as f32 - left,
            height: height as f32,
            cell: (metrics.width as f32, metrics.height as f32),
            baseline: metrics.baseline as f32,
            scale: self.settings.scale_factor as f32,
            radius: self.tab_bar.style.radius_pt * self.settings.scale_factor as f32,
        };
        let colors = BarColors::new(
            self.settings.background,
            self.settings.foreground,
            self.settings.opacity,
            self.tab_bar.style,
        );
        let content = BarContent {
            labels: &self.tab_bar.labels,
            active: self.tab_bar.active,
            edit: self.tab_bar.edit,
            hover: self.tab_bar.hover,
            new_tab_hover: self.tab_bar.new_tab_hover,
            shortcuts: &self.tab_bar.shortcuts,
            activity: &self.tab_bar.activity,
            activity_color: pack_color(
                self.tab_bar
                    .activity_color
                    .unwrap_or(self.settings.foreground),
            ),
            ids: &self.tab_bar.ids,
        };
        let progress = self.tab_bar.transition.as_ref().map(|(_, start)| {
            let t = start.elapsed().as_secs_f32() / TAB_TRANSITION.as_secs_f32();
            1.0 - (1.0 - t.min(1.0)).powi(3)
        });
        let from = self
            .tab_bar
            .transition
            .as_ref()
            .zip(progress)
            .map(|((from, _), progress)| (from.as_slice(), progress));
        let mut scene = bar_scene(
            &content,
            size,
            self.tab_bar.strip,
            colors,
            from,
            &mut bar_measure(&mut self.bar_font, &mut self.font, size),
        );
        if progress.is_some_and(|progress| progress >= 1.0) {
            self.tab_bar.transition = None;
        }
        self.tab_bar.drawn = scene.drawn.clone();
        scene.shift(left);
        let mut sidebar = self.sidebar_layout();
        let progress = self.tab_bar.sidebar_transition.as_ref().map(|(_, start)| {
            let t = start.elapsed().as_secs_f32() / TAB_TRANSITION.as_secs_f32();
            1.0 - (1.0 - t.min(1.0)).powi(3)
        });
        let from = self
            .tab_bar
            .sidebar_transition
            .as_ref()
            .zip(progress)
            .map(|((from, _), progress)| (from.as_slice(), progress));
        let placed: Vec<f32> = sidebar.entries.iter().map(|entry| entry.y).collect();
        self.tab_bar.sidebar_drawn =
            glide_entries(&mut sidebar.entries, &self.tab_bar.sidebar_ids, from);
        // What shows of an entry moves with it while it glides.
        for ((entry, place), y) in sidebar.entries.iter().zip(&mut sidebar.places).zip(placed) {
            let dy = entry.y - y;
            place.visible.start += dy;
            place.visible.end += dy;
        }
        if progress.is_some_and(|progress| progress >= 1.0) {
            self.tab_bar.sidebar_transition = None;
        }
        let edge = size.scale.round().max(1.0);
        let drawn_width = self.sidebar_drawn_width() as f32;
        if let Some(search) = &self.tab_bar.search {
            // Over the terminal, under a sidebar that peeks.
            let margin = (SEARCH_MARGIN_PT * size.scale).round();
            let zone = palette::mix(self.settings.background, self.settings.foreground, BAR_TINT);
            let shapes = search_box_shapes(
                search,
                (
                    sidebar_width + margin,
                    self.surface_size.0 as f32 - margin,
                    size.height + margin,
                ),
                scene.text_cell,
                colors,
                pack_color(self.tab_bar.style.background.unwrap_or(zone)),
                (size.scale, size.radius),
                &mut bar_measure(&mut self.bar_font, &mut self.font, size),
            );
            scene.shapes.extend(shapes);
        }
        if self.tab_bar.sidebar_overlay_pt.is_some() && drawn_width > 0.0 {
            // Peeking, the sidebar covers the terminal and the tab bar: nothing of them
            // shows through it, even in a translucent window.
            let rect = [0.0, 0.0, drawn_width, self.surface_size.1 as f32];
            scene.shapes.push(Shape::Rect(RectShape {
                rect,
                clip: Range::new(0.0, drawn_width),
                fill: pack_color(self.settings.background),
                border: 0,
                radius: 0.0,
            }));
        }
        scene.shapes.extend(sidebar_shapes(
            &sidebar,
            &self.tab_bar.sidebar_entries,
            self.tab_bar.sidebar_active,
            self.tab_bar.sidebar_hover,
            self.tab_bar.sidebar_edit,
            SidebarMetrics {
                colors,
                text: scene.text_cell,
                stroke: (CLOSE_STROKE_PT * size.scale).max(1.0),
                size: (drawn_width, self.surface_size.1 as f32),
                edge,
                line_top: if row_left > drawn_width {
                    size.height - edge
                } else {
                    0.0
                },
                activity: (
                    activity_line_height(f64::from(size.scale)) as f32,
                    content.activity_color,
                ),
            },
            &mut bar_measure(&mut self.bar_font, &mut self.font, size),
        ));
        if let Some(rect) = toggle {
            scene
                .shapes
                .extend(sidebar_toggle_shapes(rect, colors, size.scale));
        }
        // The line along the bottom of the tab bar, from the one down the sidebar (where
        // they meet is the corner of the terminal) to the right. It goes under the tabs:
        // the line of activity of a tab covers it.
        let from = (sidebar_width - edge).max(0.0);
        let width = self.surface_size.0 as f32 - from;
        if width > 0.0 {
            scene.shapes.insert(
                0,
                border_line([from, size.height - edge, width, edge], colors),
            );
        }

        let whole = Range::new(left, left + size.width);
        let mut bytes = Vec::new();
        BarInstance {
            rect: [left, 0.0, size.width, size.height],
            clip: whole,
            color: 0,
            border: 0,
            radius: 0.0,
            glyph: 0,
            rows: ALL_ROWS,
        }
        .write(&mut bytes);
        let mut line: Vec<LineGlyph> = Vec::new();
        let mut rows = ALL_ROWS;
        for shape in &scene.shapes {
            match shape {
                Shape::Rows(cut) => rows = cut.unwrap_or(ALL_ROWS),
                Shape::Rect(rect) => BarInstance {
                    rect: rect.rect,
                    clip: rect.clip,
                    color: rect.fill,
                    border: rect.border,
                    radius: rect.radius,
                    glyph: 0,
                    rows,
                }
                .write(&mut bytes),
                Shape::Cross {
                    rect,
                    clip,
                    color,
                    stroke,
                } => BarInstance {
                    rect: *rect,
                    clip: *clip,
                    color: *color,
                    border: 0,
                    radius: -stroke,
                    glyph: 0,
                    rows,
                }
                .write(&mut bytes),
                Shape::Plus {
                    rect,
                    clip,
                    color,
                    stroke,
                } => BarInstance {
                    rect: *rect,
                    clip: *clip,
                    color: *color,
                    // A negative radius is a shape drawn with lines: 2 is the `+`.
                    border: 2,
                    radius: -stroke,
                    glyph: 0,
                    rows,
                }
                .write(&mut bytes),
                Shape::Command {
                    rect,
                    clip,
                    color,
                    stroke,
                } => BarInstance {
                    rect: *rect,
                    clip: *clip,
                    color: *color,
                    // A negative radius is a shape drawn with lines: 1 is the `⌘`.
                    border: 1,
                    radius: -stroke,
                    glyph: 0,
                    rows,
                }
                .write(&mut bytes),
                Shape::Text(run) => {
                    let style = FaceStyle {
                        bold: run.bold,
                        ..FaceStyle::REGULAR
                    };
                    let (height, y) = if run.big {
                        (size.cell.1, scene.big_y)
                    } else {
                        (scene.text_cell.1, scene.text_y)
                    };
                    let y = run.y.unwrap_or(y);
                    let font = match &mut self.bar_font {
                        Some(bar) => &mut bar.font,
                        None => &mut self.font,
                    };
                    font.shape_line(&run.chars, style, &mut line);
                    // The slot of a glyph, and where the origin of the glyph is in it.
                    let (slot, pad) = match &self.bar_font {
                        Some(bar) => (bar.slot, bar.pad as f32),
                        None => (self.font.cell_metrics(), 0.0),
                    };
                    let scale = height / slot.height as f32;
                    let (width, tall) = (slot.width as f32 * scale, slot.height as f32 * scale);
                    for glyph in &line {
                        let x = run.x + (glyph.x - pad) * scale;
                        if x + width <= run.clip.start || x >= run.clip.end {
                            continue;
                        }
                        // A full atlas leaves the glyph blank: the bar never empties it.
                        let slot = self.bar_glyph_slot(queue, glyph, style);
                        if slot == BLANK_SLOT {
                            continue;
                        }
                        BarInstance {
                            rect: [x, y, width, tall],
                            clip: run.clip,
                            color: run.fg,
                            border: 0,
                            radius: 0.0,
                            glyph: slot,
                            rows,
                        }
                        .write(&mut bytes);
                    }
                }
            }
        }

        let count = bytes.len() / BAR_INSTANCE_SIZE;
        let gpu = &mut self.bar_gpu;
        if gpu.capacity < count || gpu.instances.is_none() {
            // Room for a few more, so a tab more does not create it again.
            let capacity = count.next_power_of_two().max(64);
            gpu.instances = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("tab bar instances"),
                size: (capacity * BAR_INSTANCE_SIZE) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            gpu.capacity = capacity;
        }
        if let Some(instances) = &gpu.instances {
            queue.write_buffer(instances, 0, &bytes);
        }
        gpu.count = count as u32;
        let (hole, hole_radius) = scene.hole.unwrap_or(([0.0; 4], 0.0));
        queue.write_buffer(
            &gpu.uniforms,
            0,
            &bar_uniform_bytes(BarUniforms {
                surface: (self.surface_size.0 as f32, self.surface_size.1 as f32),
                // What the shader reads a glyph from: one slot of the atlas.
                cell: match &self.bar_font {
                    Some(bar) => (bar.slot.width as f32, bar.slot.height as f32),
                    None => size.cell,
                },
                hole,
                zone: scene.zone.0,
                slots_per_row: self
                    .bar_font
                    .as_ref()
                    .map_or_else(|| self.atlas.layout(), |bar| bar.atlas.layout())
                    .per_row,
                hole_radius,
                border: border_pixels(self.tab_bar.style.border_pt, size.scale),
                bar: colors.bar,
                active: colors.active,
                zone_radius: scene.zone.1,
                outside: colors.outside,
            }),
        );
        if gpu.bind_group.is_none() {
            let (atlas, color_atlas) = match &self.bar_font {
                Some(bar) => (bar.atlas.view(), bar.color_atlas.view()),
                None => (self.atlas.view(), self.color_atlas.view()),
            };
            gpu.bind_group = Some(self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("tab bar bind group"),
                layout: &gpu.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: gpu.uniforms.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(atlas),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(color_atlas),
                    },
                ],
            }));
        }
        #[cfg(test)]
        {
            self.stats.tab_bar_writes += 1;
        }
    }

    /// Draws the background of the bar, then its shapes.
    pub(super) fn draw_tab_bar(&self, pass: &mut wgpu::RenderPass<'_>) {
        let gpu = &self.bar_gpu;
        let (Some(bind_group), Some(instances)) = (&gpu.bind_group, &gpu.instances) else {
            return;
        };
        if gpu.count == 0 {
            return;
        }
        pass.set_bind_group(0, bind_group, &[]);
        pass.set_vertex_buffer(0, instances.slice(..));
        pass.set_pipeline(&gpu.background);
        pass.draw(0..6, 0..1);
        if gpu.count > 1 {
            pass.set_pipeline(&gpu.over);
            pass.draw(0..6, 1..gpu.count);
        }
    }
}

/// The uniform block of the bar.
#[derive(Clone, Copy, Debug)]
struct BarUniforms {
    surface: (f32, f32),
    cell: (f32, f32),
    hole: [f32; 4],
    zone: [f32; 4],
    slots_per_row: u32,
    hole_radius: f32,
    border: f32,
    bar: u32,
    active: u32,
    zone_radius: f32,
    outside: u32,
}

/// Serializes the uniform block as `Uniforms` in `bar.wgsl` lays it out.
fn bar_uniform_bytes(uniforms: BarUniforms) -> [u8; BAR_UNIFORM_SIZE] {
    let mut bytes = [0u8; BAR_UNIFORM_SIZE];
    let words: [[u8; 4]; 19] = [
        uniforms.surface.0.to_le_bytes(),
        uniforms.surface.1.to_le_bytes(),
        uniforms.cell.0.to_le_bytes(),
        uniforms.cell.1.to_le_bytes(),
        uniforms.hole[0].to_le_bytes(),
        uniforms.hole[1].to_le_bytes(),
        uniforms.hole[2].to_le_bytes(),
        uniforms.hole[3].to_le_bytes(),
        uniforms.zone[0].to_le_bytes(),
        uniforms.zone[1].to_le_bytes(),
        uniforms.zone[2].to_le_bytes(),
        uniforms.zone[3].to_le_bytes(),
        uniforms.slots_per_row.to_le_bytes(),
        uniforms.hole_radius.to_le_bytes(),
        uniforms.border.to_le_bytes(),
        uniforms.bar.to_le_bytes(),
        uniforms.active.to_le_bytes(),
        uniforms.zone_radius.to_le_bytes(),
        uniforms.outside.to_le_bytes(),
    ];
    for (index, word) in words.iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(word);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLORS: BarColors = BarColors {
        bar: 1,
        active: 2,
        text: 3,
        dim: 4,
        inverse: 5,
        border: 6,
        outside: 8,
        icon_border: 0,
    };
    const ACTIVITY: u32 = 7;

    /// The `⌘` of the shortcuts: their rectangle and color.
    fn commands(scene: &BarScene) -> Vec<([f32; 4], u32)> {
        scene
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Command { rect, color, .. } => Some((*rect, *color)),
                _ => None,
            })
            .collect()
    }

    /// The crosses that close tabs: their rectangle and color.
    fn crosses(scene: &BarScene) -> Vec<([f32; 4], u32)> {
        scene
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Cross { rect, color, .. } => Some((*rect, *color)),
                _ => None,
            })
            .collect()
    }

    /// A sidebar 200 wide in a window 600 tall, text cells of 9 × 14.
    const TEST_METRICS: SidebarMetrics = SidebarMetrics {
        colors: COLORS,
        text: (9.0, 14.0),
        stroke: 1.3,
        size: (200.0, 600.0),
        edge: 1.0,
        line_top: 0.0,
        activity: (2.0, ACTIVITY),
    };

    /// Measures as a monospace font with cells of 9 pixels for the text (as [`SIZE`]
    /// and [`TEST_METRICS`] give) and of 10 for the shortcuts: a wide character takes two.
    struct CellMeasure {
        text: f32,
        big: f32,
    }

    impl CellMeasure {
        fn test() -> Self {
            Self {
                text: 9.0,
                big: 10.0,
            }
        }

        /// As a monospace font of the cells of `size`.
        fn of(size: BarSize) -> Self {
            Self {
                text: text_cell(size.cell).0,
                big: size.cell.0,
            }
        }
    }

    impl Measure for CellMeasure {
        fn width(&mut self, chars: &[char], _bold: bool, big: bool) -> f32 {
            use unicode_width::UnicodeWidthChar;
            let cells: usize = chars.iter().map(|ch| ch.width().unwrap_or(0)).sum();
            cells as f32 * if big { self.big } else { self.text }
        }
    }

    /// A bar 1000 pixels wide and 36 tall, cells of 10 × 16 at a scale of 1.
    const SIZE: BarSize = BarSize {
        width: 1000.0,
        height: 36.0,
        cell: (10.0, 16.0),
        baseline: 12.0,
        scale: 1.0,
        radius: 6.0,
    };

    fn labels(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn shortcuts(count: usize) -> Vec<Option<String>> {
        (1..=count).map(|n| Some(format!("⌘{n}"))).collect()
    }

    struct Bar {
        labels: Vec<String>,
        active: usize,
        edit: Option<TabEdit>,
        hover: Option<TabHover>,
        new_tab_hover: bool,
        shortcuts: Vec<Option<String>>,
        activity: Vec<bool>,
        scroll: f32,
    }

    impl Bar {
        fn new(names: &[&str], active: usize) -> Self {
            Self {
                labels: labels(names),
                active,
                edit: None,
                hover: None,
                new_tab_hover: false,
                shortcuts: shortcuts(names.len()),
                activity: Vec::new(),
                scroll: 0.0,
            }
        }

        fn scene(&self) -> BarScene {
            self.scene_in(SIZE)
        }

        fn scene_in(&self, size: BarSize) -> BarScene {
            bar_scene(
                &BarContent {
                    labels: &self.labels,
                    active: self.active,
                    edit: self.edit,
                    hover: self.hover,
                    new_tab_hover: self.new_tab_hover,
                    shortcuts: &self.shortcuts,
                    activity: &self.activity,
                    activity_color: ACTIVITY,
                    ids: &[],
                },
                size,
                StripOptions {
                    min_width: 12,
                    scroll: self.scroll,
                },
                COLORS,
                None,
                &mut CellMeasure::of(size),
            )
        }
    }

    fn texts(scene: &BarScene) -> Vec<(f32, String, u32)> {
        scene
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text(run) => Some((run.x, run.chars.iter().collect(), run.fg)),
                _ => None,
            })
            .collect()
    }

    /// The rectangles in the zone of the tabs: not the button of the `+`.
    fn rects(scene: &BarScene) -> Vec<RectShape> {
        let end = scene.zone.0[0] + scene.zone.0[2];
        all_rects(scene)
            .into_iter()
            .filter(|rect| rect.rect[0] < end)
            .collect()
    }

    fn all_rects(scene: &BarScene) -> Vec<RectShape> {
        scene
            .shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Rect(rect) => Some(*rect),
                _ => None,
            })
            .collect()
    }

    fn text_of(scene: &BarScene, text: &str) -> Option<(f32, u32)> {
        texts(scene)
            .into_iter()
            .find(|(_, found, _)| found == text)
            .map(|(x, _, fg)| (x, fg))
    }

    #[test]
    fn the_active_tab_is_a_rounded_hole_with_a_border_and_the_others_have_nothing() {
        let scene = Bar::new(&["zsh", "vim"], 1).scene();
        // Two tabs of 479 from 6: the second from 485, less a pixel of gap on each side.
        let (hole, radius) = scene.hole.expect("an active tab");
        // As tall as the zone of the tabs: 4 from the top and the bottom.
        assert_eq!(hole, [486.0, 4.0, 477.0, 28.0]);
        assert_eq!(radius, 6.0, "the corners of the entries of the sidebar");
        let rects = rects(&scene);
        assert_eq!(rects.len(), 1, "only the border of the active tab");
        assert_eq!(rects[0].rect, hole);
        assert_eq!((rects[0].fill, rects[0].border), (0, COLORS.border));
    }

    #[test]
    fn the_title_is_centered_with_the_shortcut_on_its_right() {
        let scene = Bar::new(&["zsh", "vim"], 0).scene();
        // The text of the bar has cells of 9 × 14 (85 % of 10 × 16). A tab of 479 from 6:
        // `zsh` is 27 wide, so it starts at 6 + 226.
        assert_eq!(scene.text_cell, (9.0, 14.0));
        assert_eq!(text_of(&scene, "zsh"), Some((232.0, COLORS.text)));
        assert_eq!(text_of(&scene, "vim"), Some((711.0, COLORS.dim)));
        // The shortcut is at the size of the terminal: the key of `⌘1` ends at the
        // padding of 12, and the `⌘`, a shape of 11 on the baseline (12 below the row at
        // 8), is 4 pixels before it. The active tab draws last.
        assert_eq!(text_of(&scene, "1"), Some((463.0, COLORS.dim)));
        assert_eq!(
            commands(&scene),
            [
                ([927.0, 11.0, 11.0, 11.0], COLORS.dim),
                ([448.0, 11.0, 11.0, 11.0], COLORS.dim)
            ]
        );
        assert_eq!(text_of(&scene, "2"), Some((942.0, COLORS.dim)));
        assert!(crosses(&scene).is_empty(), "no pointer over a tab");
        assert_eq!(text_of(&scene, "+"), None, "the `+` is a shape");
    }

    #[test]
    fn the_pointer_over_a_tab_shows_its_close_button() {
        let mut bar = Bar::new(&["zsh", "vim"], 0);
        bar.hover = Some(TabHover {
            index: 1,
            close: false,
        });
        let scene = bar.scene();
        // A cross of 9 pixels, centered in the cell after the padding of 12, and on the
        // row of text.
        assert_eq!(crosses(&scene), [([498.0, 14.0, 9.0, 9.0], COLORS.text)]);
        assert_eq!(
            text_of(&scene, "vim").map(|(x, _)| x),
            Some(711.0),
            "it stays centered"
        );
    }

    /// A proportional font: `i` and `l` 3 pixels wide, `…` 6, the rest 9.
    struct Proportional;

    impl Measure for Proportional {
        fn width(&mut self, chars: &[char], _bold: bool, _big: bool) -> f32 {
            chars
                .iter()
                .map(|ch| match ch {
                    'i' | 'l' => 3.0,
                    '…' => 6.0,
                    _ => 9.0,
                })
                .sum()
        }
    }

    #[test]
    fn a_title_is_cut_with_an_ellipsis_after_the_last_char_that_fits() {
        let fit = |text: &str, room: f32| {
            fit_text(&mut Proportional, text, room, false, false)
                .map(|(chars, width)| (chars.into_iter().collect::<String>(), width))
        };
        assert_eq!(fit("fill", 18.0), Some(("fill".into(), 18.0)));
        // `fil…` is 21 wide and `fill…` 24: only the first fits in 22, and `fills` (27) not.
        assert_eq!(fit("fills", 22.0), Some(("fil…".into(), 21.0)));
        assert_eq!(
            fit("a b", 16.0),
            Some(("a…".into(), 15.0)),
            "no space before …"
        );
        assert_eq!(fit("abc", 6.0), Some(("…".into(), 6.0)));
        assert_eq!(fit("abc", 5.0), None);
        assert_eq!(fit("", 50.0), None);
        assert_eq!(fit("\u{7}", 50.0), None, "nothing that takes room");
    }

    #[test]
    fn a_title_is_centered_by_its_own_width() {
        let bar = Bar::new(&["iii", "mmm"], 0);
        let scene = bar_scene(
            &BarContent {
                labels: &bar.labels,
                active: 0,
                edit: None,
                hover: None,
                new_tab_hover: false,
                shortcuts: &bar.shortcuts,
                activity: &[],
                activity_color: ACTIVITY,
                ids: &[],
            },
            SIZE,
            StripOptions {
                min_width: 12,
                scroll: 0.0,
            },
            COLORS,
            None,
            &mut Proportional,
        );
        let start = |label: &str| text_of(&scene, label).unwrap().0;
        // Both tabs are as wide; `iii` (9) starts 9 further in than `mmm` (27).
        let tab = scene.drawn[1].x - scene.drawn[0].x;
        assert_eq!(start("mmm") - tab - start("iii"), -9.0);
    }

    #[test]
    fn a_narrow_tab_drops_its_shortcut_before_its_title() {
        // 30 tabs at the minimum of 12 cells: 120 − 2 × (12 + 25) leaves 5 cells for the
        // title with the shortcut.
        let names: Vec<String> = (0..30).map(|n| format!("tab{n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let scene = Bar::new(&names, 0).scene();
        assert!(!commands(&scene).is_empty());
        // With cells of 4, tabs of 48 leave no room with the shortcut, so it goes and the
        // title takes what is left: 4 cells of 3.
        let narrower = BarSize {
            cell: (4.0, 16.0),
            ..SIZE
        };
        let scene = Bar::new(&names, 0).scene_in(narrower);
        assert!(commands(&scene).is_empty());
        assert!(
            texts(&scene)
                .iter()
                .any(|(_, text, _)| text.starts_with('t'))
        );
    }

    #[test]
    fn a_long_title_is_cut_with_an_ellipsis() {
        let long = "a".repeat(120);
        let scene = Bar::new(&[&long], 0).scene();
        let (_, text, _) = texts(&scene)
            .into_iter()
            .find(|(_, text, _)| text.starts_with('a'))
            .unwrap();
        // 958 − 2 × (12 + 25 + 4.5) = 875: 97 cells of 9 (the shortcut is a key of 10, a
        // gap of 4 and a `⌘` of 11, and half a cell of air).
        assert_eq!(text.chars().count(), 97);
        assert!(text.ends_with('…'));
    }

    #[test]
    fn the_tabs_of_a_stack_draw_no_edge_and_are_cut_to_what_shows() {
        let names: Vec<String> = (0..20).map(|n| format!("t{n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut bar = Bar::new(&names, 10);
        bar.scroll = 150.0;
        let scene = bar.scene();
        assert_eq!(rects(&scene).len(), 1, "only the border of the active tab");
        // Tab 0 is under tab 1, which shows from the edge up to tab 2, at 96.
        assert!(text_of(&scene, "t0").is_none());
        let t1 = scene.shapes.iter().find_map(|shape| match shape {
            Shape::Text(run) if run.chars.starts_with(&['t', '1']) => Some(run.clip),
            _ => None,
        });
        assert_eq!(t1, Some(Range::new(6.0, 96.0)));
    }

    #[test]
    fn the_line_of_activity_runs_under_what_shows_of_its_tab() {
        let mut bar = Bar::new(&["a", "b", "c", "d"], 0);
        bar.activity = vec![false, true, false, false];
        let scene = bar.scene();
        let line: Vec<RectShape> = rects(&scene)
            .into_iter()
            .filter(|rect| rect.fill == ACTIVITY)
            .collect();
        assert_eq!(line.len(), 1);
        // Tabs of 239.5: tab 1 from 245.5, less the radius of 6 on each side; 2 pixels at
        // the bottom.
        assert_eq!(line[0].rect, [251.5, 34.0, 227.5, 2.0]);
    }

    #[test]
    fn the_cursor_of_a_field_is_a_cell_of_the_text_color() {
        let mut bar = Bar::new(&["api", "b"], 0);
        bar.edit = Some(TabEdit {
            index: 0,
            cursor: 3,
            selected: false,
            composing: None,
        });
        let scene = bar.scene();
        // The field starts where the 44 cells of 9 of the title do: 6 + (479 − 396) / 2,
        // rounded.
        let cursor = rects(&scene)
            .into_iter()
            .find(|rect| rect.fill == COLORS.text)
            .unwrap();
        assert_eq!(cursor.rect, [48.0 + 27.0, 11.0, 9.0, 14.0]);
        assert_eq!(text_of(&scene, "api"), Some((48.0, COLORS.text)));
        bar.edit = Some(TabEdit {
            index: 0,
            cursor: 1,
            selected: false,
            composing: None,
        });
        // The whole text, then the cursor over the `p` and the `p` again, inverted.
        let scene = bar.scene();
        assert_eq!(text_of(&scene, "p"), Some((57.0, COLORS.inverse)));
        assert_eq!(text_of(&scene, "api"), Some((48.0, COLORS.text)));
    }

    #[test]
    fn a_selected_field_has_the_dim_color_and_no_cursor() {
        let mut bar = Bar::new(&["api", "b"], 0);
        bar.edit = Some(TabEdit {
            index: 0,
            cursor: 3,
            selected: true,
            composing: None,
        });
        let scene = bar.scene();
        assert!(rects(&scene).iter().all(|rect| rect.fill != COLORS.text));
        let selection = rects(&scene)
            .into_iter()
            .find(|rect| rect.fill == COLORS.dim)
            .unwrap();
        assert_eq!(selection.rect, [48.0, 11.0, 27.0, 14.0]);
        assert_eq!(text_of(&scene, "api"), Some((48.0, COLORS.inverse)));
    }

    fn drawn(id: u64, index: Option<usize>, x: f32, width: f32) -> Drawn {
        Drawn {
            id,
            index,
            x,
            width,
            visible: Range::new(x, x + width),
            content_width: width,
            label: format!("t{id}"),
            fade: 1.0,
        }
    }

    #[test]
    fn a_new_tab_grows_from_its_middle_and_the_others_slide() {
        let from = [drawn(1, Some(0), 0.0, 200.0)];
        let target = [
            drawn(1, Some(0), 0.0, 100.0),
            drawn(2, Some(1), 100.0, 100.0),
        ];
        let half = transition(&from, &target, 0.5);
        assert_eq!((half[0].x, half[0].width), (0.0, 150.0));
        assert_eq!((half[1].x, half[1].width), (125.0, 50.0));
        assert_eq!(half[1].fade, 0.5);
        assert_eq!(
            half[1].content_width, 100.0,
            "its text keeps its final layout"
        );
        assert_eq!(transition(&from, &target, 1.0)[1].width, 100.0);
    }

    #[test]
    fn a_closed_tab_shrinks_to_its_middle_and_fades() {
        let from = [
            drawn(1, Some(0), 0.0, 100.0),
            drawn(2, Some(1), 100.0, 100.0),
        ];
        let target = [drawn(2, Some(0), 0.0, 200.0)];
        let half = transition(&from, &target, 0.5);
        let gone = half.iter().find(|tab| tab.id == 1).unwrap();
        assert_eq!(gone.index, None);
        assert_eq!((gone.x, gone.width, gone.fade), (25.0, 50.0, 0.5));
        let stays = half.iter().find(|tab| tab.id == 2).unwrap();
        assert_eq!((stays.x, stays.width), (50.0, 150.0));
    }

    #[test]
    fn a_transition_draws_the_closing_tab_behind_and_ends_in_the_layout() {
        let bar = Bar::new(&["a", "b"], 0);
        let end = bar.scene();
        let from = [
            drawn(0, Some(0), 6.0, 300.0),
            drawn(9, Some(1), 306.0, 300.0),
        ];
        let content = BarContent {
            labels: &bar.labels,
            active: 0,
            edit: None,
            hover: None,
            new_tab_hover: false,
            shortcuts: &bar.shortcuts,
            activity: &[],
            activity_color: ACTIVITY,
            ids: &[0, 1],
        };
        let options = StripOptions {
            min_width: 12,
            scroll: 0.0,
        };
        let half = bar_scene(
            &content,
            SIZE,
            options,
            COLORS,
            Some((&from, 0.5)),
            &mut CellMeasure::test(),
        );
        assert_eq!(half.drawn.len(), 3, "t9 is closing, tab 1 is new");
        assert_eq!(half.drawn[0].index, None);
        let done = bar_scene(
            &content,
            SIZE,
            options,
            COLORS,
            Some((&from, 1.0)),
            &mut CellMeasure::test(),
        );
        assert_eq!(done.drawn, end.drawn);
    }

    fn search_box(text: &str, count: Option<(usize, usize)>) -> Vec<Shape> {
        let search = SearchBox {
            text: text.to_owned(),
            cursor: text.chars().count(),
            selected: false,
            count,
            composing: None,
        };
        search_box_shapes(
            &search,
            (0.0, 1000.0, 40.0),
            (9.0, 14.0),
            COLORS,
            0x1234_5678,
            (1.0, 6.0),
            &mut CellMeasure::test(),
        )
    }

    #[test]
    fn the_search_box_is_a_card_at_the_right_with_the_field_and_the_count() {
        let shapes = search_box("needle", Some((3, 12)));
        let Shape::Rect(card) = &shapes[0] else {
            panic!("{shapes:?}")
        };
        // 6 of padding each side, 24 cells of field, a cell of gap, 8 of count.
        let width = 12.0 + 24.0 * 9.0 + 9.0 + 8.0 * 9.0;
        assert_eq!(card.rect, [1000.0 - width, 40.0, width, 26.0]);
        assert_eq!(card.fill, 0x1234_5678);
        assert_eq!(card.border, COLORS.border);
        let texts: Vec<(f32, String)> = shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text(run) => Some((run.x, run.chars.iter().collect())),
                _ => None,
            })
            .collect();
        assert_eq!(texts[0], (1000.0 - width + 6.0, "needle".to_owned()));
        // The count ends at the padding.
        assert_eq!(texts[1], (1000.0 - 6.0 - 4.0 * 9.0, "3/12".to_owned()));
    }

    #[test]
    fn an_empty_search_shows_no_count_and_a_narrow_window_keeps_the_box_inside() {
        let shapes = search_box("", None);
        assert!(
            !shapes.iter().any(|shape| matches!(shape, Shape::Text(_))),
            "{shapes:?}"
        );
        let search = SearchBox {
            text: "x".to_owned(),
            cursor: 1,
            selected: false,
            count: Some((0, 0)),
            composing: None,
        };
        let shapes = search_box_shapes(
            &search,
            (100.0, 250.0, 40.0),
            (9.0, 14.0),
            COLORS,
            0,
            (1.0, 6.0),
            &mut CellMeasure::test(),
        );
        let Shape::Rect(card) = &shapes[0] else {
            panic!()
        };
        assert_eq!(card.rect[0], 100.0);
        assert_eq!(card.rect[2], 150.0);
    }

    #[test]
    fn a_field_underlines_what_is_being_composed() {
        let mut shapes = Vec::new();
        let field = Field {
            x: 0.0,
            y: 0.0,
            run_y: None,
            cell: (9.0, 16.0),
            colors: COLORS,
            clip: Range::new(-1.0e9, 1.0e9),
            bold: false,
        };
        // `ab´c` with `´` being composed and the cursor after it.
        let edit = TabEdit {
            index: 0,
            cursor: 3,
            selected: false,
            composing: Some((2, 1)),
        };
        field_shapes(
            &mut shapes,
            &mut CellMeasure::test(),
            field,
            "ab´c",
            edit,
            900.0,
        );
        let lines: Vec<[f32; 4]> = shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Rect(rect) if rect.rect[3] == 1.0 => Some(rect.rect),
                _ => None,
            })
            .collect();
        assert_eq!(lines, [[18.0, 15.0, 9.0, 1.0]]);
    }

    /// The text a field shows and where its cursor is, in cells of 9 pixels, in `room`
    /// cells.
    fn field_view(text: &str, cursor: usize, room: usize) -> (String, f32) {
        let mut shapes = Vec::new();
        let field = Field {
            x: 0.0,
            y: 0.0,
            run_y: None,
            cell: (9.0, 14.0),
            colors: COLORS,
            clip: Range::new(-1.0e9, 1.0e9),
            bold: false,
        };
        let edit = TabEdit {
            index: 0,
            cursor,
            selected: false,
            composing: None,
        };
        let room = room as f32 * 9.0;
        field_shapes(
            &mut shapes,
            &mut CellMeasure::test(),
            field,
            text,
            edit,
            room,
        );
        let shown = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Text(run) if run.fg == COLORS.text => Some(run.chars.iter().collect()),
                _ => None,
            })
            .unwrap_or_default();
        let cursor = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Rect(rect) if rect.fill == COLORS.text => Some(rect.rect[0] / 9.0),
                _ => None,
            })
            .unwrap();
        (shown, cursor)
    }

    #[test]
    fn the_view_of_a_field_starts_at_the_start_while_the_cursor_fits() {
        assert_eq!(field_view("api", 3, 21), ("api".to_owned(), 3.0));
        assert_eq!(field_view("abcdef", 0, 3), ("abc".to_owned(), 0.0));
    }

    #[test]
    fn the_view_of_a_field_moves_to_keep_the_cursor_in() {
        // Five cells: the cursor at the end needs one, so the last four characters.
        assert_eq!(field_view("abcdefgh", 8, 5), ("efgh".to_owned(), 4.0));
        assert_eq!(
            field_view("abcdefgh", 6, 5),
            ("cdefg".to_owned(), 4.0),
            "on the g"
        );
    }

    #[test]
    fn a_wide_character_takes_its_width_in_the_view() {
        assert_eq!(
            field_view("漢字x", 2, 3),
            ("字x".to_owned(), 2.0),
            "on the x"
        );
    }

    #[test]
    fn the_bar_follows_the_opacity_and_the_active_tab_the_empty_cells() {
        let background = Rgb::from_hex(0x000000);
        let foreground = Rgb::from_hex(0xffffff);
        let opaque = BarColors::new(background, foreground, 1.0, TabBarStyle::default());
        assert_eq!(opaque.bar >> 24, 255);
        assert_eq!(opaque.active >> 24, 255);
        assert_eq!(opaque.bar & 0xff, 19, "8 % of the text over the background");
        assert_eq!(opaque.border & 0xff, 101, "40 % for the border");
        let translucent = BarColors::new(background, foreground, 0.5, TabBarStyle::default());
        assert_eq!(
            translucent.bar >> 24,
            191,
            "half as transparent as the terminal"
        );
        assert_eq!(translucent.active >> 24, 191, "the active tab as the bar");
    }

    /// 30 windows named `w0` to `w29` in a sidebar 600 tall, the last one active,
    /// scrolled by `scroll`.
    fn crowded_sidebar(scroll: f32) -> (Sidebar, Vec<SidebarEntry>) {
        let sidebar = Sidebar::layout(
            30,
            29,
            SidebarBar {
                width: 200.0,
                height: 600.0,
                top: 40.0,
                entry: 26.0,
                scale: 1.0,
            },
            scroll,
        );
        let entries = (0..30)
            .map(|index| SidebarEntry {
                label: format!("w{index}"),
                icon: SIDEBAR_ICON_COLORS[index % SIDEBAR_ICON_COLORS.len()],
                activity: false,
            })
            .collect();
        (sidebar, entries)
    }

    /// The text runs of `shapes`, with the rows they are cut to.
    fn runs_with_rows(shapes: &[Shape]) -> Vec<(String, Option<Range>, u32)> {
        let mut rows = None;
        let mut runs = Vec::new();
        for shape in shapes {
            match shape {
                Shape::Rows(cut) => rows = *cut,
                Shape::Text(run) => runs.push((run.chars.iter().collect(), rows, run.fg)),
                _ => {}
            }
        }
        runs
    }

    #[test]
    fn stacked_entries_are_cut_to_what_shows_and_fade_under_the_others() {
        // Scrolled by 350, entry 11 is at the front of the stack at the top and shows 10
        // of its 26; the ones before it show nothing.
        let (sidebar, entries) = crowded_sidebar(350.0);
        assert_eq!(sidebar.places[11].visible, Range::new(70.0, 80.0));
        let shapes = sidebar_shapes(
            &sidebar,
            &entries,
            29,
            None,
            None,
            TEST_METRICS,
            &mut CellMeasure::test(),
        );
        let runs = runs_with_rows(&shapes);
        let run = |label: &str| runs.iter().find(|(text, _, _)| text == label).cloned();
        assert!((0..11).all(|index| run(&format!("w{index}")).is_none()));
        // Entry 11 shows more than half of its icon (9 of 18): it is drawn, cut to its
        // rows and faded; the one in its place below it, whole.
        let (_, rows, fg) = run("w11").unwrap();
        assert_eq!(rows, Some(Range::new(70.0, 80.0)));
        // It shows 1 past half of its icon, of the 13 of half the entry.
        assert_eq!(
            fg,
            faded(COLORS.dim, 1.0 / 13.0),
            "fainter than one in its place"
        );
        let (_, rows, fg) = run("w12").unwrap();
        assert_eq!(rows, Some(Range::new(80.0, 106.0)));
        assert_eq!(fg, COLORS.dim);
        // The active one is drawn last, whole and bright; nothing after it is cut.
        let last = runs.iter().rposition(|(text, _, _)| text == "w29").unwrap();
        assert_eq!(runs[last].2, COLORS.text);
        assert!(
            runs[last + 1..]
                .iter()
                .all(|(text, _, _)| text == "New Space")
        );
        assert!(matches!(
            shapes
                .iter()
                .rev()
                .find(|shape| matches!(shape, Shape::Rows(_))),
            Some(Shape::Rows(None))
        ));
    }

    #[test]
    fn an_entry_that_shows_less_than_half_of_its_icon_keeps_only_its_card() {
        // Scrolled by 354, entry 11 shows 6 of its 26: less than 9, half of its icon.
        let (sidebar, entries) = crowded_sidebar(354.0);
        assert_eq!(sidebar.places[11].visible, Range::new(70.0, 76.0));
        let shapes = sidebar_shapes(
            &sidebar,
            &entries,
            29,
            None,
            None,
            TEST_METRICS,
            &mut CellMeasure::test(),
        );
        let runs = runs_with_rows(&shapes);
        assert!(runs.iter().all(|(text, _, _)| text != "w11"));
        // Its card is there, cut to the 6 rows.
        let mut rows = None;
        let cut_cards = shapes.iter().filter(|shape| match shape {
            Shape::Rows(cut) => {
                rows = *cut;
                false
            }
            Shape::Rect(rect) => rect.radius == 6.0 && rows == Some(Range::new(70.0, 76.0)),
            _ => false,
        });
        assert_eq!(cut_cards.count(), 1);
    }

    #[test]
    fn the_name_being_edited_in_the_sidebar_is_bold_only_in_the_active_entry() {
        let (sidebar, entries) = crowded_sidebar(0.0);
        let field_bold = |index: usize| {
            let edit = TabEdit {
                index,
                cursor: 0,
                selected: true,
                composing: None,
            };
            let shapes = sidebar_shapes(
                &sidebar,
                &entries,
                29,
                None,
                Some(edit),
                TEST_METRICS,
                &mut CellMeasure::test(),
            );
            let name = format!("w{index}");
            shapes
                .iter()
                .find_map(|shape| match shape {
                    Shape::Text(run)
                        if run.chars.iter().collect::<String>() == name
                            && run.fg == COLORS.inverse =>
                    {
                        Some(run.bold)
                    }
                    _ => None,
                })
                .unwrap()
        };
        assert!(field_bold(29), "the active one");
        assert!(!field_bold(2));
    }

    #[test]
    fn a_sidebar_of_no_width_draws_nothing() {
        let sidebar = Sidebar::layout(
            3,
            0,
            SidebarBar {
                width: 0.0,
                height: 600.0,
                top: 40.0,
                entry: 26.0,
                scale: 1.0,
            },
            0.0,
        );
        let entries = crowded_sidebar(0.0).1;
        let metrics = SidebarMetrics {
            size: (0.0, 600.0),
            ..TEST_METRICS
        };
        let shapes = sidebar_shapes(
            &sidebar,
            &entries[..3],
            0,
            None,
            None,
            metrics,
            &mut CellMeasure::test(),
        );
        assert!(
            shapes
                .iter()
                .all(|shape| matches!(shape, Shape::Rows(None))),
            "{shapes:?}"
        );
    }

    #[test]
    fn a_sidebar_narrower_than_its_icons_cuts_them_at_the_card() {
        // Peeking from nothing, 20 wide: the cards are 12, the icons wider.
        let width = 20.0;
        let sidebar = Sidebar::layout(
            3,
            0,
            SidebarBar {
                width,
                height: 600.0,
                top: 40.0,
                entry: 26.0,
                scale: 1.0,
            },
            0.0,
        );
        let entries = crowded_sidebar(0.0).1;
        let metrics = SidebarMetrics {
            size: (width, 600.0),
            ..TEST_METRICS
        };
        let shapes = sidebar_shapes(
            &sidebar,
            &entries[..3],
            0,
            None,
            None,
            metrics,
            &mut CellMeasure::test(),
        );
        for shape in &shapes {
            let clip = match shape {
                Shape::Rect(rect) => rect.clip,
                Shape::Text(run) => run.clip,
                Shape::Plus { clip, .. } => *clip,
                _ => continue,
            };
            assert!(clip.end <= width, "{shape:?}");
        }
    }

    /// The lines of activity in `shapes`, with the rows each is cut to.
    fn activity_lines(shapes: &[Shape]) -> Vec<([f32; 4], Option<Range>)> {
        let mut rows = None;
        let mut lines = Vec::new();
        for shape in shapes {
            match shape {
                Shape::Rows(cut) => rows = *cut,
                Shape::Rect(rect) if rect.fill == ACTIVITY => lines.push((rect.rect, rows)),
                _ => {}
            }
        }
        lines
    }

    #[test]
    fn a_marked_entry_has_a_line_over_the_edge_as_tall_as_its_card() {
        let (sidebar, mut entries) = crowded_sidebar(0.0);
        let shapes = |entries: &[SidebarEntry]| {
            sidebar_shapes(
                &sidebar,
                entries,
                29,
                None,
                None,
                TEST_METRICS,
                &mut CellMeasure::test(),
            )
        };
        assert!(
            activity_lines(&shapes(&entries)).is_empty(),
            "no marks, no line"
        );
        entries[1].activity = true;
        let lines = activity_lines(&shapes(&entries));
        let card = sidebar.entries[1];
        // 2 wide, at the right edge of the sidebar (200), over the line of 1 at 199.
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].0, [198.0, card.y, 2.0, card.height]);
        assert_eq!(lines[0].1, Some(sidebar.places[1].visible));
        // Opaque, and to the right of every card.
        assert!(
            sidebar
                .entries
                .iter()
                .all(|entry| entry.x + entry.width <= 198.0)
        );
    }

    #[test]
    fn the_line_of_an_entry_in_a_stack_is_cut_to_what_shows() {
        // Scrolled to the end, the first entries are in the stack at the top.
        let (sidebar, mut entries) = crowded_sidebar(10_000.0);
        let stacked = (0..29)
            .find(|&index| {
                let place = sidebar.places[index];
                !place.visible.is_empty()
                    && place.visible.width() < sidebar.entries[index].height - 0.01
            })
            .expect("an entry partly shown");
        entries[stacked].activity = true;
        let shapes = sidebar_shapes(
            &sidebar,
            &entries,
            29,
            None,
            None,
            TEST_METRICS,
            &mut CellMeasure::test(),
        );
        let lines = activity_lines(&shapes);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].1, Some(sidebar.places[stacked].visible));
    }

    #[test]
    fn the_sidebar_draws_cards_with_the_folder_and_a_plus() {
        let sidebar = Sidebar::layout(
            2,
            0,
            SidebarBar {
                width: 200.0,
                height: 600.0,
                top: 32.0,
                entry: 26.0,
                scale: 1.0,
            },
            0.0,
        );
        let entries = [
            SidebarEntry {
                label: "~".into(),
                icon: SIDEBAR_ICON_COLORS[5],
                activity: false,
            },
            SidebarEntry {
                label: "ondesanmarcos".into(),
                icon: SIDEBAR_ICON_COLORS[2],
                activity: false,
            },
        ];
        let shapes = sidebar_shapes(
            &sidebar,
            &entries,
            0,
            Some(SidebarHit::Entry(1)),
            None,
            TEST_METRICS,
            &mut CellMeasure::test(),
        );
        let scene = BarScene {
            shapes,
            ..BarScene::default()
        };
        let mut cards: Vec<RectShape> = all_rects(&scene);
        // The icons: squares of 18, 4 in from each card (4 from the sides), of their color, radius 4.
        let icons: Vec<RectShape> = cards
            .iter()
            .copied()
            .filter(|rect| rect.radius == 4.0)
            .collect();
        cards.retain(|rect| rect.radius != 4.0);
        // The active entry is drawn last, over the others.
        assert_eq!(icons.len(), 2);
        assert_eq!(icons[1].rect, [8.0, 66.0, 18.0, 18.0]);
        assert_eq!(icons[1].fill, pack_color(SIDEBAR_ICON_COLORS[5]));
        assert_eq!(icons[0].fill, pack_color(SIDEBAR_ICON_COLORS[2]));
        // First the line down the right edge, the whole height, of the color of borders.
        let line = cards.remove(0);
        assert_eq!(line.rect, [199.0, 0.0, 1.0, 600.0]);
        assert_eq!(
            (line.fill, line.border, line.radius),
            (COLORS.border, 0, 0.0)
        );
        // The active card: the background of the terminal and the border; the other one,
        // under the pointer, the zone and the border; the `+`, the zone alone. Radius 6.
        assert_eq!(cards.len(), 3);
        assert_eq!(cards[1].rect, [4.0, 62.0, 192.0, 26.0]);
        assert_eq!(
            (cards[1].fill, cards[1].border),
            (COLORS.active, COLORS.border)
        );
        assert_eq!(cards[1].radius, 6.0);
        assert_eq!(
            (cards[0].fill, cards[0].border),
            (COLORS.bar, COLORS.border)
        );
        assert_eq!((cards[2].fill, cards[2].border), (COLORS.bar, 0));
        // The `+` first, at the top, the entries after it.
        assert_eq!(cards[2].rect, [4.0, 32.0, 192.0, 26.0]);
        // The folder 6 after the icon (from 32): the active one brighter.
        let runs = |text: &str| -> Vec<(f32, Option<f32>, u32)> {
            scene
                .shapes
                .iter()
                .filter_map(|shape| match shape {
                    Shape::Text(run) if run.chars.iter().collect::<String>() == text => {
                        Some((run.x, run.y, run.fg))
                    }
                    _ => None,
                })
                .collect()
        };
        assert_eq!(runs("ondesanmarcos"), [(32.0, Some(98.0), COLORS.dim)]);
        // The first letter in the middle of the icon, upper case: white on the blue, dark
        // on the yellow. The `~` is both the letter and the folder.
        let white = pack_color(Rgb::from_hex(0xffffff));
        let dark = pack_color(Rgb::from_hex(0x1b1b1f));
        assert_eq!(
            runs("~"),
            [(13.0, Some(68.0), white), (32.0, Some(68.0), COLORS.text)]
        );
        assert_eq!(runs("O"), [(13.0, Some(98.0), dark)]);
        assert!(runs("Window 1").is_empty());
        // The `+` where the icons are, the label where the folders are.
        let plus = scene.shapes.iter().find_map(|shape| match shape {
            Shape::Plus { rect, .. } => Some(*rect),
            _ => None,
        });
        // The slot of the icon of the button is at (8, 36), 18 square: a `+` of
        // 14 × 0.7 = 10 in its middle.
        assert_eq!(plus, Some([12.0, 40.0, 10.0, 10.0]));
        assert_eq!(runs("New Space"), [(32.0, Some(38.0), COLORS.dim)]);
        assert!(
            scene
                .shapes
                .iter()
                .any(|shape| matches!(shape, Shape::Plus { .. }))
        );
    }

    #[test]
    fn folded_the_button_shows_its_plus_alone_in_the_middle() {
        let sidebar = Sidebar::layout(
            0,
            0,
            SidebarBar {
                width: 36.0,
                height: 600.0,
                top: 36.0,
                entry: 28.0,
                scale: 1.0,
            },
            0.0,
        );
        let shapes = sidebar_shapes(
            &sidebar,
            &[],
            0,
            None,
            None,
            SidebarMetrics {
                size: (36.0, 600.0),
                ..TEST_METRICS
            },
            &mut CellMeasure::test(),
        );
        assert!(
            !shapes.iter().any(|shape| matches!(shape, Shape::Text(_))),
            "no label"
        );
        let button = sidebar.new_window.unwrap();
        let plus = shapes
            .iter()
            .find_map(|shape| match shape {
                Shape::Plus { rect, .. } => Some(*rect),
                _ => None,
            })
            .unwrap();
        let middle = |start: f32, size: f32| start + size / 2.0;
        assert_eq!(middle(plus[0], plus[2]), middle(button.x, button.width));
        assert_eq!(middle(plus[1], plus[3]), middle(button.y, button.height));
    }

    #[test]
    fn a_long_name_in_the_sidebar_is_cut() {
        let sidebar = Sidebar::layout(
            1,
            0,
            SidebarBar {
                width: 200.0,
                height: 600.0,
                top: 32.0,
                entry: 26.0,
                scale: 1.0,
            },
            0.0,
        );
        let entries = [SidebarEntry {
            label: "a".repeat(60),
            icon: SIDEBAR_ICON_COLORS[0],
            activity: false,
        }];
        let shapes = sidebar_shapes(
            &sidebar,
            &entries,
            0,
            None,
            None,
            TEST_METRICS,
            &mut CellMeasure::test(),
        );
        // The letter first, then the name: from 32 to 196 − 6 = 190, 158 / 9 = 17 cells,
        // the last one an ellipsis.
        let name = shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text(run) => Some(run.chars.clone()),
                _ => None,
            })
            .nth(1)
            .unwrap();
        assert_eq!(name.len(), 17);
        assert_eq!(name.last(), Some(&'…'));
    }

    #[test]
    fn an_entry_being_renamed_shows_its_field_with_the_cursor_or_the_selection() {
        let sidebar = Sidebar::layout(
            2,
            0,
            SidebarBar {
                width: 200.0,
                height: 600.0,
                top: 32.0,
                entry: 26.0,
                scale: 1.0,
            },
            0.0,
        );
        let entries = [
            SidebarEntry {
                label: "~".into(),
                icon: SIDEBAR_ICON_COLORS[5],
                activity: false,
            },
            SidebarEntry {
                label: "web".into(),
                icon: SIDEBAR_ICON_COLORS[2],
                activity: false,
            },
        ];
        let shapes_with = |edit| {
            sidebar_shapes(
                &sidebar,
                &entries,
                0,
                None,
                Some(edit),
                TEST_METRICS,
                &mut CellMeasure::test(),
            )
        };
        // The second entry (from 92) is edited with the cursor after `we`: the text from
        // 32, 6 after the icon, a cell of the color of the text under the cursor at
        // 32 + 2 × 9 = 50, and the `b` under it inverted.
        let shapes = shapes_with(TabEdit {
            index: 1,
            cursor: 2,
            selected: false,
            composing: None,
        });
        let y = 92.0 + (26.0_f32 - 14.0) / 2.0;
        let cursor = shapes.iter().find_map(|shape| match shape {
            Shape::Rect(rect) if rect.fill == COLORS.text => Some(rect.rect),
            _ => None,
        });
        assert_eq!(cursor, Some([50.0, y, 9.0, 14.0]));
        let runs: Vec<(String, f32, Option<f32>, u32)> = shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text(run) => Some((run.chars.iter().collect(), run.x, run.y, run.fg)),
                _ => None,
            })
            .collect();
        assert!(
            runs.contains(&("web".into(), 32.0, Some(y), COLORS.text)),
            "{runs:?}"
        );
        assert!(
            runs.contains(&("b".into(), 50.0, Some(y), COLORS.inverse)),
            "{runs:?}"
        );
        assert!(
            runs.iter().filter(|(text, ..)| text == "web").count() == 1,
            "the label is not drawn as well"
        );
        // All selected: the text on the dim color, inverted, and no cursor.
        let shapes = shapes_with(TabEdit {
            index: 1,
            cursor: 3,
            selected: true,
            composing: None,
        });
        let selection = shapes.iter().find_map(|shape| match shape {
            Shape::Rect(rect) if rect.fill == COLORS.dim => Some(rect.rect),
            _ => None,
        });
        assert_eq!(selection, Some([32.0, y, 27.0, 14.0]));
        assert!(shapes.iter().any(|shape| matches!(
            shape,
            Shape::Text(run) if run.chars == ['w', 'e', 'b'] && run.fg == COLORS.inverse
        )));
    }

    #[test]
    fn the_letter_of_the_icon_is_the_first_one_of_the_label_in_bold() {
        let sidebar = Sidebar::layout(
            2,
            0,
            SidebarBar {
                width: 200.0,
                height: 600.0,
                top: 32.0,
                entry: 26.0,
                scale: 1.0,
            },
            0.0,
        );
        let entries = [
            SidebarEntry {
                label: "servidor".into(),
                icon: SIDEBAR_ICON_COLORS[5],
                activity: false,
            },
            SidebarEntry {
                label: "notas".into(),
                icon: SIDEBAR_ICON_COLORS[2],
                activity: false,
            },
        ];
        let shapes = sidebar_shapes(
            &sidebar,
            &entries,
            0,
            None,
            None,
            TEST_METRICS,
            &mut CellMeasure::test(),
        );
        let texts: Vec<(String, bool)> = shapes
            .iter()
            .filter_map(|shape| match shape {
                Shape::Text(run) => Some((run.chars.iter().collect(), run.bold)),
                _ => None,
            })
            .collect();
        // The letters of the icons are bold, and the name of the active entry; the
        // other names and `New Space` are not. The active entry is drawn last, over the
        // rest.
        assert_eq!(
            texts,
            [
                ("N".to_string(), true),
                ("notas".to_string(), false),
                ("S".to_string(), true),
                ("servidor".to_string(), true),
                ("New Space".to_string(), false),
            ]
        );
    }

    #[test]
    fn the_entries_glide_from_where_they_were_drawn_to_their_new_places() {
        let place = |y| bamboo_ui::Rect {
            x: 4.0,
            y,
            width: 192.0,
            height: 26.0,
        };
        // Window 7 moved from the second place to the first, past window 3.
        let mut entries = [place(70.0), place(100.0), place(130.0)];
        let from = [(3, 70.0), (7, 100.0), (9, 130.0)];
        let drawn = glide_entries(&mut entries, &[7, 3, 9], Some((&from, 0.5)));
        assert_eq!(drawn, [(7, 85.0), (3, 85.0), (9, 130.0)]);
        assert_eq!(entries[0].y, 85.0);
        // At the end, and with no change going on, each one is in its place.
        let mut entries = [place(70.0), place(100.0)];
        assert_eq!(
            glide_entries(&mut entries, &[7, 3], Some((&from, 1.0))),
            [(7, 70.0), (3, 100.0)]
        );
        let mut entries = [place(70.0), place(100.0)];
        assert_eq!(
            glide_entries(&mut entries, &[7, 3], None),
            [(7, 70.0), (3, 100.0)]
        );
        // A new window, which was not drawn, starts in its place.
        let mut entries = [place(70.0), place(100.0)];
        assert_eq!(
            glide_entries(&mut entries, &[3, 5], Some((&from[..1], 0.5))),
            [(3, 70.0), (5, 100.0)]
        );
    }

    #[test]
    fn the_style_sets_the_zone_its_border_and_its_opacity() {
        let background = Rgb::from_hex(0x000000);
        let foreground = Rgb::from_hex(0xffffff);
        let style = TabBarStyle {
            background: Some(Rgb::from_hex(0xff0000)),
            border: Some(Rgb::from_hex(0x00ff00)),
            opacity: Some(0.25),
            ..TabBarStyle::default()
        };
        let translucent = BarColors::new(background, foreground, 0.5, style);
        assert_eq!(
            translucent.bar,
            pack_color_alpha(Rgb::from_hex(0xff0000), 64)
        );
        assert_eq!(translucent.active >> 24, 64, "the active tab as the zone");
        assert_eq!(translucent.border, pack_color(Rgb::from_hex(0x00ff00)));
        // An opaque window lays a quarter of the zone over the terminal.
        let opaque = BarColors::new(background, foreground, 1.0, style);
        assert_eq!(opaque.bar, pack_color(Rgb::from_hex(0x3f0000)));
        assert_eq!(opaque.active, pack_color(background));
    }

    #[test]
    fn the_pointer_over_an_inactive_tab_draws_its_border() {
        let mut bar = Bar::new(&["zsh", "vim"], 0);
        assert_eq!(rects(&bar.scene()).len(), 1, "only the active tab");
        bar.hover = Some(TabHover {
            index: 1,
            close: false,
        });
        let scene = bar.scene();
        let borders: Vec<[f32; 4]> = rects(&scene)
            .into_iter()
            .filter(|rect| rect.border == COLORS.border && rect.rect[2] > rect.rect[3])
            .map(|rect| rect.rect)
            .collect();
        assert_eq!(
            borders,
            [[486.0, 4.0, 477.0, 28.0], [7.0, 4.0, 477.0, 28.0]],
            "the hovered tab, then the active one in front"
        );
    }

    #[test]
    fn the_pointer_on_the_close_button_rings_it() {
        let ring = |close| {
            let mut bar = Bar::new(&["zsh", "vim"], 0);
            bar.hover = Some(TabHover { index: 1, close });
            rects(&bar.scene())
                .into_iter()
                .find(|rect| rect.border == COLORS.border && rect.rect[2] == rect.rect[3])
        };
        assert_eq!(ring(false), None, "only on the `×`");
        // A circle of 18 around the cross of 9 at 498, 12.
        let ring = ring(true).unwrap();
        assert_eq!(ring.rect, [493.5, 9.5, 18.0, 18.0]);
        assert_eq!(ring.radius, 9.0);
    }

    #[test]
    fn instances_and_uniforms_match_the_shader_layout() {
        let mut bytes = Vec::new();
        BarInstance {
            rect: [1.0, 2.0, 3.0, 4.0],
            clip: Range::new(5.0, 6.0),
            color: 7,
            border: 8,
            radius: 9.0,
            glyph: 10,
            rows: Range::new(11.0, 12.0),
        }
        .write(&mut bytes);
        assert_eq!(bytes.len(), BAR_INSTANCE_SIZE);
        assert_eq!(f32::from_le_bytes(bytes[44..48].try_into().unwrap()), 12.0);
        assert_eq!(f32::from_le_bytes(bytes[20..24].try_into().unwrap()), 6.0);
        assert_eq!(u32::from_le_bytes(bytes[36..40].try_into().unwrap()), 10);
        let uniforms = bar_uniform_bytes(BarUniforms {
            surface: (1.0, 2.0),
            cell: (3.0, 4.0),
            hole: [5.0, 6.0, 7.0, 8.0],
            zone: [14.0, 15.0, 16.0, 17.0],
            slots_per_row: 9,
            hole_radius: 10.0,
            border: 11.0,
            bar: 12,
            active: 13,
            zone_radius: 18.0,
            outside: 19,
        });
        // `hole` and `zone` are vec4 at 16 and 32; the scalars follow from 48.
        let float = |at: usize| f32::from_le_bytes(uniforms[at..at + 4].try_into().unwrap());
        let word = |at: usize| u32::from_le_bytes(uniforms[at..at + 4].try_into().unwrap());
        assert_eq!(float(16), 5.0);
        assert_eq!(float(32), 14.0);
        assert_eq!(word(48), 9);
        assert_eq!(word(64), 13);
        assert_eq!(float(68), 18.0);
        assert_eq!(word(72), 19);
    }

    #[test]
    fn the_zone_of_the_tabs_is_rounded_inside_the_bar_up_to_the_tabs() {
        let scene = Bar::new(&["a"], 0).scene();
        // The tabs go from 6 to the button at 964, a pixel of gap in: the zone is what
        // they cover, as tall as they are and with their corners of 6.
        assert_eq!(scene.zone, ([7.0, 4.0, 956.0, 28.0], 6.0));
    }

    // --- the borders of the bars (H8.11) ---

    /// The square of the `+` that opens a tab.
    fn plus_square(scene: &BarScene) -> RectShape {
        all_rects(scene)
            .into_iter()
            .find(|rect| rect.rect[0] >= 963.0)
            .expect("the square")
    }

    #[test]
    fn the_radius_of_the_bar_reaches_the_tabs_their_zone_and_the_plus() {
        let bar = Bar::new(&["a", "b"], 0);
        let scene = bar.scene_in(BarSize {
            radius: 10.0,
            ..SIZE
        });
        assert_eq!(scene.zone.1, 10.0);
        assert_eq!(scene.hole.unwrap().1, 10.0, "the active tab");
        assert_eq!(plus_square(&scene).radius, 10.0);
        // Never more than half the side: the tabs and the square are 28 tall.
        let scene = bar.scene_in(BarSize {
            radius: 40.0,
            ..SIZE
        });
        assert_eq!(scene.zone.1, 14.0);
        assert_eq!(plus_square(&scene).radius, 14.0);
        let square = bar.scene_in(BarSize {
            radius: 0.0,
            ..SIZE
        });
        assert_eq!(plus_square(&square).radius, 0.0);
    }

    #[test]
    fn the_plus_shows_its_border_under_the_pointer() {
        let mut bar = Bar::new(&["a"], 0);
        assert_eq!(plus_square(&bar.scene()).border, 0);
        bar.new_tab_hover = true;
        assert_eq!(plus_square(&bar.scene()).border, COLORS.border);
    }

    #[test]
    fn the_icons_of_the_sidebar_take_their_border_and_their_radius() {
        let mut sidebar = Sidebar::layout(
            1,
            0,
            SidebarBar {
                width: 200.0,
                height: 600.0,
                top: 32.0,
                entry: 26.0,
                scale: 1.0,
            },
            0.0,
        );
        let entries = [SidebarEntry {
            label: "~".into(),
            icon: SIDEBAR_ICON_COLORS[5],
            activity: false,
        }];
        let icon_of = |sidebar: &Sidebar, metrics: SidebarMetrics| {
            let shapes = sidebar_shapes(
                sidebar,
                &entries,
                0,
                None,
                None,
                metrics,
                &mut CellMeasure::test(),
            );
            all_rects(&BarScene {
                shapes,
                ..BarScene::default()
            })
            .into_iter()
            .find(|rect| rect.fill == pack_color(SIDEBAR_ICON_COLORS[5]))
            .expect("the icon")
        };
        let plain = icon_of(&sidebar, TEST_METRICS);
        assert_eq!((plain.border, plain.radius), (0, 4.0), "today's look");
        sidebar.icon_radius = 30.0;
        let bordered = icon_of(
            &sidebar,
            SidebarMetrics {
                colors: BarColors {
                    icon_border: 0xff12_3456,
                    ..COLORS
                },
                ..TEST_METRICS
            },
        );
        assert_eq!(bordered.border, 0xff12_3456);
        assert_eq!(bordered.radius, 9.0, "half the icon of 18");
    }

    #[test]
    fn the_borders_of_the_bars_are_at_least_a_pixel_unless_there_are_none() {
        assert_eq!(border_pixels(1.0, 2.0), 2.0);
        assert_eq!(border_pixels(0.3, 1.0), 1.0);
        assert_eq!(border_pixels(2.5, 2.0), 5.0);
        assert_eq!(border_pixels(0.0, 2.0), 0.0);
        let style = TabBarStyle::default();
        assert_eq!(
            (
                style.radius_pt,
                style.border_pt,
                style.icon_radius_pt,
                style.icon_border
            ),
            (6.0, 1.0, 4.0, None)
        );
    }

    #[test]
    fn the_new_tab_button_is_a_plus_in_a_rounded_square_apart() {
        let scene = Bar::new(&["a"], 0).scene();
        // The button, from 964 to 994: 2 of gap and a square as tall as the zone, with
        // the corners and the color of the button that opens a window.
        let square = all_rects(&scene)
            .into_iter()
            .find(|rect| rect.rect[0] >= 963.0)
            .expect("the square");
        assert_eq!(square.rect, [966.0, 4.0, 28.0, 28.0]);
        assert_eq!(square.radius, 6.0);
        assert_eq!((square.fill, square.border), (COLORS.bar, 0));
        let plus = scene.shapes.iter().find_map(|shape| match shape {
            Shape::Plus { rect, color, .. } => Some((*rect, *color)),
            _ => None,
        });
        assert_eq!(plus, Some(([973.0, 11.0, 14.0, 14.0], COLORS.text)));
    }
}

use bamboo_font::{CellGlyphs, CellMetrics, FaceStyle, Feature, Font, ShapeHints, Weights};
use bamboo_term::{Attrs, Cell, CursorShape, Style, Terminal, Underline};

use crate::Rgb;
use crate::atlas::{BLANK_SLOT, COLOR_BIT, ColorAtlas, GlyphAtlas};
use crate::layout::scaled_padding;
use crate::palette::{self, Palette};

mod frames;
mod tab_bar;
use frames::Frames;
pub use frames::PaneFrame;
use tab_bar::{BarFont, BarGpu, TabBar};
pub use tab_bar::{
    SIDEBAR_ICON_COLORS, SearchBox, SidebarEntry, TEXT_SCALE as BAR_TEXT_SCALE, TabBarStyle,
    TabEdit, TabHover,
};

/// Bytes of one cell instance: position, glyph slot, foreground, background and
/// underline color with the decorations.
pub(crate) const INSTANCE_SIZE: usize = 20;
/// The widest a notice gets, in cells, its two spaces included.
pub(crate) const NOTICE_MAX_CELLS: usize = 32;
/// Bytes of the uniform block, see `Uniforms` in `grid.wgsl`.
const UNIFORM_SIZE: usize = 48;
/// The `flags` of the uniform block that draws only the cursor, see `CURSOR_ONLY` in
/// `grid.wgsl`.
const CURSOR_ONLY: u32 = 1;

/// The height of the line of activity under a tab, in points.
const ACTIVITY_LINE_PT: f64 = 2.0;

/// The height of the line of activity in physical pixels at `scale_factor`: at least
/// one.
fn activity_line_height(scale_factor: f64) -> u32 {
    ((ACTIVITY_LINE_PT * scale_factor).round() as u32).max(1)
}

/// The distance between two uniform blocks: a block rounded up to what the device needs
/// between dynamic offsets.
fn uniform_stride(alignment: u32) -> u32 {
    (UNIFORM_SIZE as u32).next_multiple_of(alignment.max(1))
}

/// How the grid is drawn.
#[derive(Clone, Debug)]
pub struct GridSettings {
    pub rows: usize,
    pub cols: usize,
    pub font_size_pt: f32,
    pub scale_factor: f64,
    /// Horizontal and vertical padding, in points.
    pub padding_pt: (f32, f32),
    pub background: Rgb,
    pub foreground: Rgb,
    pub cursor: Rgb,
    /// The background of the selected cells.
    pub selection: Rgb,
    /// The 256 colors a program picks by index.
    pub palette: Palette,
    /// How much of the default background shows, from 0 to 1. Text, colored backgrounds
    /// and the cursor stay opaque.
    pub opacity: f32,
    /// The height of the tab bar above the grid, in points; it is never shorter than a
    /// cell. `0` draws no bar.
    pub tab_bar_pt: f32,
}

/// Packs a color as `0xAABBGGRR`, with full opacity.
pub(crate) fn pack_color(color: Rgb) -> u32 {
    pack_color_alpha(color, 255)
}

/// Packs a color as `0xAABBGGRR` with the given alpha.
pub(crate) fn pack_color_alpha(color: Rgb, alpha: u8) -> u32 {
    u32::from(color.r) | u32::from(color.g) << 8 | u32::from(color.b) << 16 | u32::from(alpha) << 24
}

/// The alpha byte of an opacity from 0 to 1.
pub(crate) fn alpha_byte(opacity: f32) -> u8 {
    (opacity.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The alpha of the default background drawn by the renderer: opaque with an opacity of 1,
/// the opacity itself under a reversed screen, and none otherwise (the window color is the
/// veil).
pub(crate) fn veil_alpha(opacity: f32, reversed: bool) -> u8 {
    let alpha = alpha_byte(opacity);
    if alpha == 255 || reversed { alpha } else { 0 }
}

/// One cell as the GPU reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CellInstance {
    pub col: u16,
    pub row: u16,
    pub glyph: u32,
    pub fg: u32,
    pub bg: u32,
    /// The underline color in the low 24 bits (`0xDDBBGGRR`) and the decorations in the
    /// top byte, see [`decoration_bits`].
    pub decoration: u32,
}

/// The decorations byte of an instance: the underline shape in bits 0-2 (`0` none,
/// `1` single, `2` double, `3` curly, `4` dotted, `5` dashed) and strikethrough in bit 3.
pub(crate) fn decoration_bits(underline: Underline, strikethrough: bool) -> u32 {
    let shape = match underline {
        Underline::None => 0,
        Underline::Single => 1,
        Underline::Double => 2,
        Underline::Curly => 3,
        Underline::Dotted => 4,
        Underline::Dashed => 5,
    };
    shape | u32::from(strikethrough) << 3
}

/// How the cursor blinks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlinkStyle {
    /// On and off.
    #[default]
    Blink,
    /// It shrinks to nothing from its center and grows back.
    Expand,
}

/// Steps of the expand animation. The cursor buffer holds one instance per step, so a
/// frame picks one with the instance range and nothing is uploaded. Must match
/// `CURSOR_STEPS` in the shader.
pub(crate) const CURSOR_STEPS: u32 = 16;

/// The animation step for a cursor `level` (0 hidden, 1 full size).
pub(crate) fn cursor_step(level: f32) -> u32 {
    (level.clamp(0.0, 1.0) * CURSOR_STEPS as f32).round() as u32
}

/// How the cell under the cursor shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CursorDraw {
    /// Colors swapped; done on the CPU, so the shader has nothing to draw.
    Block,
    /// A strip along the bottom of the cell.
    Underline,
    /// A strip along the left edge of the cell.
    Bar,
    /// The outline of the cell, for a window without focus.
    Hollow,
    /// The left cell of the outline around a wide character: no right edge.
    HollowLeft,
    /// The right cell of the outline around a wide character: no left edge.
    HollowRight,
}

impl CursorDraw {
    /// The cursor bits of the decorations byte: bits 4-6, `0` for no cursor.
    pub fn bits(draw: Option<Self>) -> u32 {
        match draw {
            None | Some(Self::Block) => 0,
            Some(Self::Underline) => 2 << 4,
            Some(Self::Bar) => 3 << 4,
            Some(Self::Hollow) => 4 << 4,
            Some(Self::HollowLeft) => 5 << 4,
            Some(Self::HollowRight) => 6 << 4,
        }
    }

    /// The cursor bits of an animated instance, which also set the "animated" bit 7:
    /// the shader draws every shape, the block included, inside the animated band.
    pub fn animated_bits(self) -> u32 {
        let shape = match self {
            Self::Block => 1,
            Self::Underline => 2,
            Self::Bar => 3,
            // A wide cursor does not animate; these only keep the match whole.
            Self::Hollow | Self::HollowLeft | Self::HollowRight => 4,
        };
        shape << 4 | 1 << 7
    }
}

/// What the window tells the renderer about the cursor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CursorState {
    /// The window has the keyboard focus.
    pub focused: bool,
    /// How much of the cursor shows while it blinks: 0 hidden, 1 full size.
    pub level: f32,
}

/// What a cell looks like once its style is resolved against the palette.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CellLook {
    pub fg: Rgb,
    pub bg: Rgb,
    pub underline_color: Rgb,
    pub decoration: u32,
    pub face: FaceStyle,
    /// The background is the default one, which `background-opacity` makes translucent.
    /// A color a program chose, and the swapped colors of inverse video, stay opaque.
    pub default_bg: bool,
    /// The text is hidden (SGR 8): no glyph is drawn.
    pub hidden: bool,
}

impl CellLook {
    /// Resolves `style`: inverse swaps the colors, dim fades the text towards the
    /// background and hidden draws it in the background color.
    pub fn new(style: Style, default_fg: Rgb, default_bg: Rgb, palette: &Palette) -> Self {
        let mut fg = palette::resolve(style.fg, default_fg, palette);
        let mut bg = palette::resolve(style.bg, default_bg, palette);
        if style.attrs.contains(Attrs::INVERSE) {
            std::mem::swap(&mut fg, &mut bg);
        }
        if style.attrs.contains(Attrs::DIM) {
            fg = palette::mix(fg, bg, DIM_FADE);
        }
        if style.attrs.contains(Attrs::HIDDEN) {
            fg = bg;
        }
        // The underline follows the text color unless SGR 58 chose another one.
        let underline_color = palette::resolve(style.underline_color, fg, palette);
        let inverse = style.attrs.contains(Attrs::INVERSE);
        Self {
            fg,
            bg,
            underline_color,
            decoration: decoration_bits(
                style.underline,
                style.attrs.contains(Attrs::STRIKETHROUGH),
            ),
            face: face_of(style),
            default_bg: style.bg == bamboo_term::Color::Default && !inverse,
            hidden: style.attrs.contains(Attrs::HIDDEN),
        }
    }
}

/// Share of the background mixed into dim text, out of 256.
const DIM_FADE: u32 = 96;

impl CellInstance {
    /// Writes the instance, little endian, into the first [`INSTANCE_SIZE`] bytes of `out`.
    pub fn write(&self, out: &mut [u8]) {
        let position = u32::from(self.col) | u32::from(self.row) << 16;
        out[0..4].copy_from_slice(&position.to_le_bytes());
        out[4..8].copy_from_slice(&self.glyph.to_le_bytes());
        out[8..12].copy_from_slice(&self.fg.to_le_bytes());
        out[12..16].copy_from_slice(&self.bg.to_le_bytes());
        out[16..20].copy_from_slice(&self.decoration.to_le_bytes());
    }
}

/// Serializes the uniform block: surface, cell and origin in pixels, slots per atlas row,
/// the baseline row of the cell, the packed cursor and background colors, and the flags.
fn uniform_bytes(
    surface: (u32, u32),
    cell: (u32, u32),
    origin: (f32, f32),
    slots_per_row: u32,
    baseline: u32,
    (cursor_color, background): (u32, u32),
    flags: u32,
) -> [u8; UNIFORM_SIZE] {
    let floats = [
        surface.0 as f32,
        surface.1 as f32,
        cell.0 as f32,
        cell.1 as f32,
        origin.0,
        origin.1,
    ];
    let mut bytes = [0u8; UNIFORM_SIZE];
    for (index, value) in floats.iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[24..28].copy_from_slice(&slots_per_row.to_le_bytes());
    bytes[28..32].copy_from_slice(&baseline.to_le_bytes());
    bytes[32..36].copy_from_slice(&cursor_color.to_le_bytes());
    bytes[36..40].copy_from_slice(&background.to_le_bytes());
    bytes[40..44].copy_from_slice(&flags.to_le_bytes());
    bytes
}

/// The face a style draws with.
fn face_of(style: Style) -> FaceStyle {
    FaceStyle {
        bold: style.attrs.contains(Attrs::BOLD),
        italic: style.attrs.contains(Attrs::ITALIC),
    }
}

/// Draws a [`Terminal`] as one instanced quad per cell.
pub(crate) struct GridRenderer {
    settings: GridSettings,
    font: Font,
    atlas: GlyphAtlas,
    /// The glyphs in color (emoji), which only exists once there is one.
    color_atlas: ColorAtlas,
    /// Where a color glyph is rasterized before it is uploaded.
    color_scratch: Vec<u8>,
    /// To create the color atlas when the first emoji appears.
    device: wgpu::Device,
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    /// The uniform blocks, one per pane, each at a multiple of `uniform_stride`.
    uniform_buffer: wgpu::Buffer,
    uniform_stride: u32,
    /// The blocks `uniform_buffer` holds.
    uniform_capacity: u32,
    surface_size: (u32, u32),
    padding: (u32, u32),
    /// Rows to rebuild in the current frame, reused to avoid allocating.
    dirty_rows: Vec<usize>,
    /// What each cell of the row being built shows, after shaping it.
    shaped_row: Vec<CellGlyphs>,
    /// Scratch for [`GridRenderer::shape_row`]: the chars of one run and what they shape to.
    run_chars: Vec<char>,
    run_glyphs: Vec<CellGlyphs>,
    run_breaks: Vec<usize>,
    /// The cells of the run that start a wide character.
    run_wide: Vec<usize>,
    /// The cursor breaks the ligature it is over (`font-ligatures-cursor = break`).
    break_at_cursor: bool,
    /// The backgrounds of the matches of a search and of the current one.
    search_colors: (Rgb, Rgb),
    /// Cells of the row being shaped that have a selection edge on their left.
    run_edges: Vec<usize>,
    cursor_state: CursorState,
    blink_style: BlinkStyle,
    /// The cursor of the pane with the focus is shown by a layer of its own (H12.6): the
    /// grid draws its cell without it.
    cursor_in_layer: bool,
    /// Goes up each time the cursor buffer of the pane with the focus is written, so the
    /// layer knows it no longer shows the same cursor.
    cursor_generation: u64,
    /// The uniform block and bind group that draw the cursor into its layer, made when
    /// it is first drawn.
    layer_gpu: Option<(wgpu::Buffer, wgpu::BindGroup)>,
    /// The text of the notice at the bottom right, if there is one.
    notice: Option<String>,
    /// The notice has to be built again before the next draw.
    notice_dirty: bool,
    /// The cells of the notice, drawn over the grid and the cursor. Created with the
    /// first notice.
    notice_buffer: Option<wgpu::Buffer>,
    /// Cells of `notice_buffer` to draw.
    notice_instances: u32,
    /// The tabs above the grid, and what draws them.
    tab_bar: TabBar,
    /// The font of the text of the tab bar and the sidebar, with its atlases: its size
    /// does not follow the one of the terminal. Without one the bar uses the terminal's.
    bar_font: Option<BarFont>,
    bar_gpu: BarGpu,
    /// The borders of the panes (H13.1).
    frames: Frames,
    #[cfg(test)]
    stats: PrepareStats,
    /// Times the atlas was created again, as a font or scale change does.
    #[cfg(test)]
    atlas_rebuilds: usize,
    /// The pane drawn with the focus, whose fields the code that prepares a terminal
    /// uses (H13.1). Its rows and columns are the ones of `settings`.
    pane: PaneView,
    /// The other panes of the tab shown, each with its own buffers.
    parked: Vec<PaneView>,
}

/// What the renderer keeps of one terminal drawn: its buffers and what its rows were last
/// built with (H13.1). One per pane of the tab shown.
pub(crate) struct PaneView {
    /// Which pane, as the application numbers them; [`UNASSIGNED`] until it says.
    id: u64,
    /// Where its first cell starts, in physical pixels; `None` is the place of the only
    /// grid, below the tab bar and inside the padding.
    origin: Option<(u32, u32)>,
    /// Its rows and columns while it is parked; the one with the focus has them in the
    /// settings of the renderer.
    size: (usize, usize),
    /// Its uniform block, a multiple of `uniform_stride` into the buffer.
    slot: u32,
    /// Where its cells may be drawn while panes glide to their places: x from the edge
    /// of the sidebar, y, width and height in pixels. `None` draws them all.
    clip: Option<[f32; 4]>,
    /// It has the focus of the tab: its cursor is drawn as the window's focus says, and
    /// the others' as an outline.
    active: bool,
    instance_buffer: wgpu::Buffer,
    row_bytes: Vec<u8>,
    /// Cells where a ligature breaks besides the cursor, for example the edge of a
    /// selection.
    external_breaks: Vec<(usize, usize)>,
    /// The selected columns of each row, both included, as the rows were last built.
    /// Empty when nothing is selected.
    applied_selection: Vec<Option<(usize, usize)>>,
    /// The same, as the terminal has it now; reused from frame to frame.
    wanted_selection: Vec<Option<(usize, usize)>>,
    /// The matches of a search in each row: the columns of each, both included, and
    /// whether it is the current one, as the rows were last built. Empty without a search.
    applied_search: Vec<Vec<(usize, usize, bool)>>,
    /// The same, as the terminal has it now; reused from frame to frame.
    wanted_search: Vec<Vec<(usize, usize, bool)>>,
    /// The cells of the link under the pointer, as `(row, first, last)`: underlined
    /// (H11.2). `hovered_link` is what was asked; `applied_link`, what the rows were
    /// last built with.
    hovered_link: Vec<(usize, usize, usize)>,
    applied_link: Vec<(usize, usize, usize)>,
    /// The text the input method is composing, drawn at the cursor (H11.5).
    preedit: Option<Preedit>,
    /// Where it was placed when the rows were last built.
    applied_preedit: Option<PreeditCells>,
    /// The cells `(row, col)` where a ligature is broken in the rows as they were last
    /// built, sorted.
    applied_breaks: Vec<(usize, usize)>,
    /// Rebuild every row on the next frame, for example after the atlas changed.
    force_all: bool,
    /// DECSCNM is on: the default text and background colors are drawn swapped.
    reversed: bool,
    /// The cells and the cursor keep what they show: the program is in the middle of a
    /// synchronized update (`?2026`).
    held: bool,
    /// The cell under the cursor, drawn over the grid: the full-size instance and, with
    /// the expand style, one per animation step.
    cursor_buffer: wgpu::Buffer,
    /// What `cursor_buffer` was built for, to rewrite it only when that changes.
    cursor_key: Option<CursorKey>,
    /// Instances of the full-size cursor to draw: 2 over a wide character, else 1.
    cursor_instances: u32,
    /// The terminal shows the cursor (not hidden with `?25l`) as of the last `prepare`.
    cursor_visible: bool,
    /// The terminal asked for a blinking cursor as of the last `prepare`.
    cursor_blinks: bool,
}

/// Where a pane is drawn: where its first cell starts, in physical pixels from the left
/// edge of the terminal (the right one of the sidebar) and from the top of the window,
/// and its size in cells (H13.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PaneLayout {
    pub id: u64,
    pub origin: (u32, u32),
    pub rows: usize,
    pub cols: usize,
}

/// The id of a view not given to a pane yet.
pub(crate) const UNASSIGNED: u64 = u64::MAX;

impl PaneView {
    fn new(device: &wgpu::Device, rows: usize, cols: usize) -> Self {
        Self {
            id: UNASSIGNED,
            origin: None,
            size: (rows, cols),
            slot: 0,
            clip: None,
            active: true,
            instance_buffer: instance_buffer(device, rows, cols),
            row_bytes: vec![0; cols * INSTANCE_SIZE],
            external_breaks: Vec::new(),
            applied_selection: Vec::new(),
            wanted_selection: Vec::new(),
            applied_search: Vec::new(),
            wanted_search: Vec::new(),
            hovered_link: Vec::new(),
            applied_link: Vec::new(),
            preedit: None,
            applied_preedit: None,
            applied_breaks: Vec::new(),
            force_all: true,
            reversed: false,
            held: false,
            cursor_buffer: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("cursor instance"),
                size: (CURSOR_STEPS as usize * INSTANCE_SIZE) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            cursor_key: None,
            cursor_instances: 1,
            cursor_visible: true,
            cursor_blinks: true,
        }
    }

    /// Rebuilds its rows and its cursor on the next frame.
    fn invalidate(&mut self) {
        self.force_all = true;
        self.cursor_key = None;
    }
}

/// The instances of a grid of `rows` × `cols` cells.
fn instance_buffer(device: &wgpu::Device, rows: usize, cols: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("cell instances"),
        size: (rows.max(1) * cols.max(1) * INSTANCE_SIZE) as u64,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Text the input method is composing (a dead key, a word of Japanese), not yet sent to
/// the program.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preedit {
    pub text: String,
    /// Where the cursor is in it, in characters.
    pub cursor: usize,
}

/// A text being composed laid out on the row of the cursor: its cells from `col`, a wide
/// character followed by the spacer of its right half, cut at the end of the row.
#[derive(Clone, Debug, PartialEq, Eq)]
struct PreeditCells {
    row: usize,
    col: usize,
    cells: Vec<Cell>,
    /// The cell of the cursor, from `col`.
    cursor: usize,
}

impl PreeditCells {
    /// `preedit` from the cell `(row, col)` of a grid `cols` wide. `None` when it is empty
    /// or nothing of it fits.
    fn new(preedit: &Preedit, (row, col): (usize, usize), cols: usize) -> Option<Self> {
        use unicode_width::UnicodeWidthChar;
        let room = cols.saturating_sub(col);
        let mut cells = Vec::new();
        let mut cursor = None;
        for (index, ch) in preedit.text.chars().enumerate() {
            if index == preedit.cursor {
                cursor = Some(cells.len());
            }
            let width = ch.width().unwrap_or(1).clamp(1, 2);
            if cells.len() + width > room {
                break;
            }
            if width == 2 {
                cells.push(Cell {
                    ch,
                    flags: Cell::WIDE,
                    ..Cell::BLANK
                });
                cells.push(Cell {
                    flags: Cell::SPACER,
                    ..Cell::BLANK
                });
            } else {
                cells.push(Cell { ch, ..Cell::BLANK });
            }
        }
        if cells.is_empty() {
            return None;
        }
        let cursor = cursor.unwrap_or(cells.len()).min(room - 1);
        Some(Self {
            row,
            col,
            cells,
            cursor,
        })
    }
}

/// Where the cursor of the pane with the focus can be shown by a layer of its own
/// (H12.6).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorLayer {
    /// `[x, y, width, height]` in physical pixels of the surface, from its top left.
    pub rect: [u32; 4],
    /// Changes when the cursor drawn changes (cell, shape, glyph, colors), even if the
    /// rect stays.
    pub generation: u64,
    /// The cursor is an underline: the expand style animates its width, not its height.
    pub horizontal: bool,
}

/// What the instance in the cursor buffer depends on, besides the cell's own content.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct CursorKey {
    row: usize,
    col: usize,
    shape: CursorShape,
    focused: bool,
    /// The buffer holds the animation steps too.
    animated: bool,
    /// The cursor is on a wide character: `col` is its left half and the cursor covers
    /// both halves.
    wide: bool,
}

/// What the last frames uploaded; tests use it to check that blinking is cheap.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct PrepareStats {
    pub rows_rebuilt: usize,
    /// Writes of the cursor's instance.
    pub cursor_writes: usize,
    /// Writes of the notice's cells.
    pub notice_writes: usize,
    /// Writes of the tab bar.
    pub tab_bar_writes: usize,
}

impl GridRenderer {
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        format: wgpu::TextureFormat,
        font: Font,
        settings: GridSettings,
        surface_size: (u32, u32),
    ) -> Self {
        let atlas = GlyphAtlas::new(device, font.cell_metrics());
        let color_atlas = ColorAtlas::new(device, font.cell_metrics());
        let padding = scaled_padding(settings.padding_pt, settings.scale_factor);

        let uniform_stride = uniform_stride(device.limits().min_uniform_buffer_offset_alignment);
        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grid uniforms"),
            size: u64::from(uniform_stride),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grid bindings"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(UNIFORM_SIZE as u64),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let bind_group = Self::create_bind_group(
            device,
            &bind_group_layout,
            &uniform_buffer,
            &atlas,
            &color_atlas,
        );

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("grid shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("grid.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("grid pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("grid pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: INSTANCE_SIZE as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Uint32,
                        1 => Uint32,
                        2 => Uint32,
                        3 => Uint32,
                        4 => Uint32,
                    ],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        let renderer = Self {
            shaped_row: Vec::new(),
            run_chars: Vec::new(),
            run_glyphs: Vec::new(),
            run_breaks: Vec::new(),
            run_wide: Vec::new(),
            break_at_cursor: false,
            search_colors: (Rgb::from_hex(0xe0af68), Rgb::from_hex(0xff9e64)),
            run_edges: Vec::new(),
            dirty_rows: Vec::with_capacity(settings.rows),
            pane: PaneView::new(device, settings.rows, settings.cols),
            parked: Vec::new(),
            settings,
            font,
            atlas,
            color_atlas,
            color_scratch: Vec::new(),
            device: device.clone(),
            pipeline,
            bind_group_layout,
            bind_group,
            uniform_buffer,
            uniform_stride,
            uniform_capacity: 1,
            surface_size,
            padding,
            cursor_state: CursorState {
                focused: true,
                level: 1.0,
            },
            blink_style: BlinkStyle::Blink,
            cursor_in_layer: false,
            cursor_generation: 0,
            layer_gpu: None,
            notice: None,
            notice_dirty: false,
            notice_buffer: None,
            notice_instances: 0,
            tab_bar: TabBar::default(),
            bar_font: None,
            bar_gpu: BarGpu::new(device, format),
            frames: Frames::new(device, format),
            #[cfg(test)]
            stats: PrepareStats::default(),
            #[cfg(test)]
            atlas_rebuilds: 0,
        };
        renderer.write_uniforms(queue);
        renderer
    }

    fn create_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniform_buffer: &wgpu::Buffer,
        atlas: &GlyphAtlas,
        color_atlas: &ColorAtlas,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grid bind group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: uniform_buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(UNIFORM_SIZE as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(atlas.view()),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(color_atlas.view()),
                },
            ],
        })
    }

    pub fn cell_metrics(&self) -> CellMetrics {
        self.font.cell_metrics()
    }

    pub fn padding(&self) -> (u32, u32) {
        self.padding
    }

    /// The default text and background colors as they are drawn: swapped under DECSCNM.
    fn default_colors(&self) -> (Rgb, Rgb) {
        self.colors_of(self.pane.reversed)
    }

    /// The default text and background colors of a pane, `reversed` or not.
    fn colors_of(&self, reversed: bool) -> (Rgb, Rgb) {
        if reversed {
            (self.settings.background, self.settings.foreground)
        } else {
            (self.settings.foreground, self.settings.background)
        }
    }

    /// The background of the window and of the cells with the default background.
    pub fn background(&self) -> Rgb {
        self.default_colors().1
    }

    /// The alpha of the default background of the cells, the margin and the clear color.
    /// The window's own background color already veils the whole window, title bar
    /// included, with the opacity, so a second veil here would stack on it: the content
    /// would be more opaque than the bar. Under a reversed screen the window color is not
    /// the drawn one, so the veil stays.
    fn veil_alpha(&self) -> u8 {
        veil_alpha(self.settings.opacity, self.pane.reversed)
    }

    /// The color the frame is cleared with: the default background, premultiplied by its
    /// alpha like the cells' pixels, so the margin matches the empty cells.
    pub fn clear_color(&self) -> wgpu::Color {
        let alpha = f64::from(self.veil_alpha()) / 255.0;
        let color = self.background().to_wgpu();
        wgpu::Color {
            r: color.r * alpha,
            g: color.g * alpha,
            b: color.b * alpha,
            a: alpha,
        }
    }

    /// Changes the opacity of the default background and rebuilds every row on the next
    /// frame. The atlas keeps its glyphs.
    pub fn set_opacity(&mut self, opacity: f32) {
        let unchanged = veil_alpha(opacity, self.pane.reversed) == self.veil_alpha();
        self.settings.opacity = opacity;
        if unchanged {
            return;
        }
        self.invalidate_all();
        // The cursor instance holds the background of its cell.
    }

    /// The height of the tab bar in physical pixels: the one of the settings, but never
    /// shorter than a cell. `0` when there is no bar.
    pub fn tab_bar_height(&self) -> u32 {
        crate::layout::tab_bar_height(
            self.settings.tab_bar_pt,
            self.settings.scale_factor,
            self.bar_cell_metrics(),
        )
    }

    /// Where the first cell of the grid starts, in physical pixels: below the tab bar and
    /// inside the padding.
    pub fn grid_origin(&self) -> (u32, u32) {
        self.origin_of(&self.pane)
    }

    /// Where the grid of `view` starts in the window: its origin is counted from the
    /// edge of the sidebar, so it glides with it.
    fn origin_of(&self, view: &PaneView) -> (u32, u32) {
        match view.origin {
            Some((x, y)) => (self.sidebar_width() + x, y),
            None => self.only_origin(),
        }
    }

    /// Where the grid starts when there is only one and the application did not place it.
    fn only_origin(&self) -> (u32, u32) {
        (
            self.sidebar_width() + self.padding.0,
            self.padding.1 + self.tab_bar_height(),
        )
    }

    /// Every pane drawn: the one with the focus first.
    fn views_mut(&mut self) -> impl Iterator<Item = &mut PaneView> {
        std::iter::once(&mut self.pane).chain(self.parked.iter_mut())
    }

    /// Rebuilds every row and cursor of every pane on the next frame: the font, the
    /// colors or the terminals drawn changed.
    fn invalidate_all(&mut self) {
        self.views_mut().for_each(PaneView::invalidate);
    }

    /// Writes the uniform block of each pane: where its grid starts and its background.
    fn write_uniforms(&self, queue: &wgpu::Queue) {
        let metrics = self.font.cell_metrics();
        let cell = (metrics.width, metrics.height);
        let mut bytes = vec![0u8; self.uniform_stride as usize * self.uniform_capacity as usize];
        for view in std::iter::once(&self.pane).chain(&self.parked) {
            let block = uniform_bytes(
                self.surface_size,
                cell,
                {
                    let (x, y) = self.origin_of(view);
                    (x as f32, y as f32)
                },
                self.atlas.layout().per_row,
                metrics.baseline,
                (
                    pack_color(self.settings.cursor),
                    pack_color(self.colors_of(view.reversed).1),
                ),
                0,
            );
            let offset = self.slot_offset(view) as usize;
            bytes[offset..offset + UNIFORM_SIZE].copy_from_slice(&block);
        }
        queue.write_buffer(&self.uniform_buffer, 0, &bytes);
    }

    /// The dynamic offset of the uniform block of `view`.
    fn slot_offset(&self, view: &PaneView) -> u32 {
        view.slot * self.uniform_stride
    }

    /// Makes the pane drawn with the focus the parked one at `index`, and parks the one
    /// that had it, each with its rows and columns.
    fn swap_focus(&mut self, index: usize) {
        let size = (self.settings.rows, self.settings.cols);
        std::mem::swap(&mut self.pane, &mut self.parked[index]);
        self.parked[index].size = size;
        (self.settings.rows, self.settings.cols) = self.pane.size;
    }

    /// Places the panes of the tab shown (H13.1): where each grid starts and its size.
    /// `focused` is the one typed into, which gets the link, the composed text, the
    /// notice and the cursor that follows the focus of the window. A pane not seen before
    /// gets buffers of its own; one not listed loses them. Each terminal must have its
    /// size before it is prepared.
    pub fn set_panes(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        panes: &[PaneLayout],
        focused: u64,
    ) {
        if panes.is_empty() {
            return;
        }
        let had_focus = self.pane.id;
        // The pane with the focus goes into `pane`.
        if self.pane.id != focused {
            if let Some(index) = self.parked.iter().position(|view| view.id == focused) {
                self.swap_focus(index);
            } else if self.pane.id == UNASSIGNED {
                self.pane.id = focused;
            } else {
                let spec = panes.iter().find(|pane| pane.id == focused);
                let (rows, cols) = spec.map_or((1, 1), |pane| (pane.rows, pane.cols));
                let mut view = PaneView::new(device, rows, cols);
                view.id = focused;
                self.parked.push(view);
                let index = self.parked.len() - 1;
                self.swap_focus(index);
            }
        }
        // The others: kept, made or let go.
        self.parked.retain(|view| {
            panes
                .iter()
                .any(|pane| pane.id == view.id && view.id != focused)
        });
        for pane in panes.iter().filter(|pane| pane.id != focused) {
            if !self.parked.iter().any(|view| view.id == pane.id) {
                let mut view = PaneView::new(device, pane.rows, pane.cols);
                view.id = pane.id;
                self.parked.push(view);
            }
        }
        // Each in its place and with its size, the focused one's in the settings.
        for (slot, pane) in panes.iter().enumerate() {
            let slot = slot as u32;
            if pane.id == focused {
                self.resize_grid(device, pane.rows, pane.cols);
                self.pane.origin = Some(pane.origin);
                self.pane.slot = slot;
                self.pane.active = true;
            } else if let Some(view) = self.parked.iter_mut().find(|view| view.id == pane.id) {
                if view.size != (pane.rows, pane.cols) {
                    view.size = (pane.rows, pane.cols);
                    view.instance_buffer = instance_buffer(device, pane.rows, pane.cols);
                    view.row_bytes = vec![0; pane.cols * INSTANCE_SIZE];
                    view.invalidate();
                }
                view.origin = Some(pane.origin);
                view.slot = slot;
                if view.active {
                    // It lost the focus: what only the focused one shows goes away.
                    view.active = false;
                    view.hovered_link.clear();
                    view.preedit = None;
                    view.external_breaks.clear();
                    view.cursor_key = None;
                }
            }
        }
        if had_focus != focused {
            self.pane.cursor_key = None;
            self.notice_dirty = true;
        }
        let needed = panes.len() as u32;
        if needed > self.uniform_capacity {
            self.uniform_capacity = needed.next_power_of_two();
            self.uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("grid uniforms"),
                size: u64::from(self.uniform_stride) * u64::from(self.uniform_capacity),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.bind_group = Self::create_bind_group(
                device,
                &self.bind_group_layout,
                &self.uniform_buffer,
                &self.atlas,
                &self.color_atlas,
            );
        }
        self.write_uniforms(queue);
    }

    /// Uploads what changed in the terminal of the pane `id` that has no focus: its
    /// cells and its cursor. The terminal must have the size given in
    /// [`Self::set_panes`]. The pane with the focus is prepared with [`Self::prepare`].
    pub fn prepare_pane(&mut self, queue: &wgpu::Queue, id: u64, terminal: &mut Terminal) {
        let Some(index) = self.parked.iter().position(|view| view.id == id) else {
            return;
        };
        if (terminal.rows(), terminal.cols()) != self.parked[index].size {
            return;
        }
        self.swap_focus(index);
        if terminal.reverse_screen() != self.pane.reversed {
            self.pane.reversed = terminal.reverse_screen();
            self.pane.force_all = true;
            self.write_uniforms(queue);
        }
        if !self.pane.held || self.pane.force_all {
            self.prepare_cells(queue, terminal);
        }
        self.swap_focus(index);
    }

    /// The colors of the borders of the panes: `active` for the one with the focus, or
    /// the border of the active tab; `inactive` for the others, or the first mixed with
    /// the background (40 %).
    pub fn pane_border_colors(&self, active: Option<Rgb>, inactive: Option<Rgb>) -> (Rgb, Rgb) {
        let background = self.settings.background;
        let active = active
            .or(self.tab_bar.style.border)
            .unwrap_or_else(|| palette::mix(background, self.settings.foreground, 102));
        let inactive = inactive.unwrap_or_else(|| palette::mix(background, active, 102));
        (active, inactive)
    }

    /// Draws the cells of each pane listed only inside its rectangle (x from the edge of
    /// the sidebar, y, width, height), while the panes glide; the others, and all with
    /// none listed, are drawn whole.
    pub fn set_pane_clips(&mut self, clips: &[(u64, [f32; 4])]) {
        for view in self.views_mut() {
            view.clip = clips
                .iter()
                .find(|(id, _)| *id == view.id)
                .map(|(_, rect)| *rect);
        }
    }

    /// The part of the window where the cells of `view` are drawn, as a scissor
    /// rectangle inside the surface; `None` when nothing of it shows.
    fn scissor_of(&self, view: &PaneView) -> Option<(u32, u32, u32, u32)> {
        let (width, height) = self.surface_size;
        let Some([x, y, w, h]) = view.clip else {
            return Some((0, 0, width, height));
        };
        let left = (x + self.sidebar_width() as f32)
            .round()
            .clamp(0.0, width as f32) as u32;
        let top = y.round().clamp(0.0, height as f32) as u32;
        let right = (x + self.sidebar_width() as f32 + w)
            .round()
            .clamp(left as f32, width as f32) as u32;
        let bottom = (y + h).round().clamp(top as f32, height as f32) as u32;
        (right > left && bottom > top).then_some((left, top, right - left, bottom - top))
    }

    /// The borders of the panes, drawn from the next frame on; none takes them away.
    pub fn set_pane_frames(&mut self, frames: &[PaneFrame]) {
        self.frames.set(frames);
    }

    /// Holds the cells of the pane `id` as they are, as [`Self::set_held`] does for the
    /// one with the focus.
    pub fn set_pane_held(&mut self, id: u64, held: bool) {
        if let Some(view) = self.views_mut().find(|view| view.id == id) {
            view.held = held;
        }
    }

    pub fn set_surface_size(&mut self, queue: &wgpu::Queue, width: u32, height: u32) {
        self.surface_size = (width, height);
        self.frames.set_surface_size(queue, (width, height));
        self.tab_bar.mark_dirty();
        self.write_uniforms(queue);
    }

    /// Draws every row and the cursor again on the next frame, as if the terminal were
    /// new: the application calls it when another tab, with its own terminal, becomes the
    /// one drawn.
    pub fn invalidate(&mut self) {
        self.invalidate_all();
    }

    /// Changes the grid size, recreating the instance buffer. The terminal must be
    /// resized to the same size before the next [`Self::prepare`].
    pub fn resize_grid(&mut self, device: &wgpu::Device, rows: usize, cols: usize) {
        if (rows, cols) == (self.settings.rows, self.settings.cols) {
            return;
        }
        self.settings.rows = rows;
        self.settings.cols = cols;
        self.pane.instance_buffer = instance_buffer(device, rows, cols);
        self.pane.row_bytes = vec![0; cols * INSTANCE_SIZE];
        self.dirty_rows = Vec::with_capacity(rows);
        self.pane.force_all = true;
        self.pane.cursor_key = None;
    }

    /// Rebuilds the font, atlas and padding for a new display scale factor.
    pub fn set_scale_factor(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scale_factor: f64,
    ) {
        if (scale_factor - self.settings.scale_factor).abs() < f64::EPSILON {
            return;
        }
        self.settings.scale_factor = scale_factor;
        self.rebuild_font(device, queue);
    }

    /// Rebuilds the font and the atlas for a new font size, in points. It is the only
    /// change of the configuration that touches the atlas.
    pub fn set_font_size(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, size_pt: f32) {
        if size_pt == self.settings.font_size_pt {
            return;
        }
        self.settings.font_size_pt = size_pt;
        self.rebuild_font(device, queue);
    }

    /// Changes the height and the width of the cell (`line-height` and `letter-spacing`).
    /// The glyph atlas is built again for the new cell. The caller fits the grid to the
    /// window again with the new [`GridRenderer::cell_metrics`].
    pub fn set_font_metrics(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        line_height: f32,
        letter_spacing_pt: f32,
    ) {
        self.font.set_metrics(line_height, letter_spacing_pt);
        self.rebuild_font(device, queue);
    }

    /// Changes the weight of normal and bold text. Every row is drawn again; the atlas
    /// keeps its size and starts empty, unless the cell changed with the weight, which
    /// builds it again (the caller then fits the grid to the window again).
    pub fn set_font_weights(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        weights: Weights,
    ) {
        if self.font.set_weights(weights) {
            self.rebuild_font(device, queue);
            return;
        }
        self.atlas.reset();
        self.color_atlas.reset();
        self.invalidate_all();
    }

    /// Changes the OpenType features text is shaped with. Every row is shaped again; the
    /// atlas keeps its size and starts empty.
    pub fn set_font_features(&mut self, features: &[Feature]) {
        self.font.set_features(features);
        self.atlas.reset();
        self.color_atlas.reset();
        self.invalidate_all();
    }

    /// Whether the cursor breaks the ligature it is over. Only the rows of the cursor are
    /// drawn again.
    pub fn set_break_at_cursor(&mut self, enabled: bool) {
        self.break_at_cursor = enabled;
    }

    /// Sets the cells `(row, col)` where a ligature is broken besides the cursor's: every
    /// substituted glyph that covers one of them is drawn as separate characters. Only
    /// the rows whose cells changed are drawn again.
    pub fn set_ligature_breaks(&mut self, cells: Vec<(usize, usize)>) {
        self.pane.external_breaks = cells;
    }

    /// The cells where a ligature must be broken in this frame, sorted and without
    /// repeats.
    fn wanted_breaks(&self, terminal: &Terminal) -> Vec<(usize, usize)> {
        let mut cells = self.pane.external_breaks.clone();
        if self.break_at_cursor && terminal.cursor_visible() && terminal.display_offset() == 0 {
            cells.push(terminal.cursor());
        }
        cells.sort_unstable();
        cells.dedup();
        cells
    }

    /// Replaces the font, which may have another cell size, and builds the atlas again.
    ///
    /// `font` is already at the size and scale factor of the settings, and has the
    /// features the caller wants.
    pub fn set_font(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, font: Font) {
        self.font = font;
        self.rebuild_font(device, queue);
    }

    /// Sizes the font, padding and atlas from the current settings.
    fn rebuild_font(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        self.font
            .set_size(self.settings.font_size_pt, self.settings.scale_factor);
        self.padding = scaled_padding(self.settings.padding_pt, self.settings.scale_factor);
        if let Some(bar) = &mut self.bar_font {
            // The bar keeps its size in points; only the scale of the display moves it.
            bar.resize(device, self.settings.scale_factor);
            self.tab_bar.mark_dirty();
        }
        self.atlas = GlyphAtlas::new(device, self.font.cell_metrics());
        // The color atlas goes back to the 1×1 texture until an emoji needs it again.
        self.color_atlas = ColorAtlas::new(device, self.font.cell_metrics());
        #[cfg(test)]
        {
            self.atlas_rebuilds += 1;
        }
        self.bar_gpu.bind_group = None;
        self.bind_group = Self::create_bind_group(
            device,
            &self.bind_group_layout,
            &self.uniform_buffer,
            &self.atlas,
            &self.color_atlas,
        );
        self.invalidate_all();
        self.write_uniforms(queue);
    }

    /// Changes the window padding, in points. The atlas stays as it is.
    pub fn set_padding_pt(&mut self, queue: &wgpu::Queue, padding_pt: (f32, f32)) {
        if padding_pt == self.settings.padding_pt {
            return;
        }
        self.settings.padding_pt = padding_pt;
        self.padding = scaled_padding(padding_pt, self.settings.scale_factor);
        self.invalidate_all();
        self.write_uniforms(queue);
    }

    /// Changes the default colors, the cursor color and the palette, and rebuilds every
    /// row on the next frame. The atlas keeps its glyphs: they are drawn in white and
    /// colored by the shader.
    pub fn set_colors(
        &mut self,
        queue: &wgpu::Queue,
        background: Rgb,
        foreground: Rgb,
        cursor: Rgb,
        palette: Palette,
    ) {
        self.settings.background = background;
        self.settings.foreground = foreground;
        self.settings.cursor = cursor;
        self.settings.palette = palette;
        self.invalidate_all();
        // The cursor instance holds its own colors.
        self.write_uniforms(queue);
    }

    /// Changes the background of the selected cells. Every row is rebuilt on the next
    /// frame; the glyph atlas is not touched.
    pub fn set_selection_color(&mut self, color: Rgb) {
        if self.settings.selection != color {
            self.settings.selection = color;
            self.invalidate_all();
        }
    }

    /// Tells the renderer whether the window has the keyboard focus. Without it the
    /// cursor is drawn as a hollow outline and does not blink.
    pub fn set_focused(&mut self, focused: bool) {
        self.cursor_state.focused = focused;
    }

    /// Sets the blink phase. It only decides whether the cursor is drawn: nothing is
    /// uploaded to the GPU, so blinking costs no memory beyond presenting the frame.
    pub fn set_blink_on(&mut self, blink_on: bool) {
        let _ = self.set_cursor_level(if blink_on { 1.0 } else { 0.0 });
    }

    /// Sets how much of the cursor shows while it blinks, from 0 (hidden) to 1 (full
    /// size). Like [`Self::set_blink_on`], it uploads nothing. Returns whether what is
    /// drawn changes: the cursor is drawn in [`CURSOR_STEPS`] steps, so most changes of
    /// a level that moves continuously do not need a frame.
    pub fn set_cursor_level(&mut self, level: f32) -> bool {
        let before = cursor_step(self.cursor_state.level);
        self.cursor_state.level = level;
        cursor_step(level) != before
    }

    /// Chooses how the cursor blinks. The cursor buffer is rebuilt on the next
    /// [`Self::prepare`].
    pub fn set_blink_style(&mut self, style: BlinkStyle) {
        if self.blink_style != style {
            self.blink_style = style;
            self.views_mut().for_each(|view| view.cursor_key = None);
        }
    }

    #[cfg(test)]
    pub fn stats(&self) -> PrepareStats {
        self.stats
    }

    #[cfg(test)]
    pub fn reset_stats(&mut self) {
        self.stats = PrepareStats::default();
    }

    /// Uploads the instances of the damaged rows and clears the terminal's damage.
    ///
    /// The grid is written without the cursor. The cursor's own instance is rewritten
    /// only when it changed: it moved, changed shape or focus, or its row was rebuilt.
    pub fn prepare(&mut self, queue: &wgpu::Queue, terminal: &mut Terminal) {
        debug_assert_eq!(
            (terminal.rows(), terminal.cols()),
            (self.settings.rows, self.settings.cols),
            "the terminal size must match the grid settings"
        );
        if terminal.reverse_screen() != self.pane.reversed {
            self.pane.reversed = terminal.reverse_screen();
            self.pane.force_all = true;
            self.write_uniforms(queue);
        }
        // What makes every row new (the font, the colors, the size) makes the notice and
        // the tab bar new.
        if self.pane.force_all || self.tab_bar.animating() {
            self.notice_dirty |= self.pane.force_all;
            self.tab_bar.mark_dirty();
        }
        // Held, the cells and the cursor stay as they were, unless they must all be built
        // again (a new size, font or colors): then the old ones would be wrong anyway.
        if !self.pane.held || self.pane.force_all {
            self.prepare_cells(queue, terminal);
        }
        if self.notice_dirty {
            self.write_notice(queue);
        }
        self.frames
            .upload(&self.device, queue, self.sidebar_width() as f32);
        if self.tab_bar.is_dirty() {
            self.write_tab_bar(queue);
        }
    }

    /// Keeps the cells and the cursor as they are while `held`: the program is in the
    /// middle of a synchronized update. The rest of the frame is still drawn.
    pub fn set_held(&mut self, held: bool) {
        self.pane.held = held;
    }

    /// Builds the rows that changed and the cursor.
    fn prepare_cells(&mut self, queue: &wgpu::Queue, terminal: &mut Terminal) {
        self.collect_dirty_rows(terminal);
        self.collect_selection_rows(terminal);
        self.collect_search_rows(terminal);
        self.collect_preedit_rows(terminal);
        self.collect_link_rows();
        self.collect_break_rows(terminal);
        let mut degrade = false;
        let mut index = 0;
        while index < self.dirty_rows.len() {
            let row = self.dirty_rows[index];
            if self.write_row(queue, terminal, row, degrade).is_err() {
                // The atlas is full: start over with an empty one and every row.
                tracing::debug!("glyph atlas full, resetting it");
                self.atlas.reset();
                self.color_atlas.reset();
                self.notice_dirty = true;
                self.tab_bar.mark_dirty();
                self.dirty_rows.clear();
                self.dirty_rows.extend(0..self.settings.rows);
                degrade = true;
                index = 0;
                continue;
            }
            index += 1;
        }
        if !self.dirty_rows.is_empty() {
            self.pane.force_all = false;
            terminal.clear_damage();
        }

        // The glyph under the cursor may have changed if its row was rebuilt, and an
        // atlas reset rebuilds every row and reassigns every glyph slot.
        let (cursor_row, cursor_col) = match &self.pane.applied_preedit {
            // While a text is being composed, the cursor is where it says.
            Some(preedit) => (preedit.row, preedit.col + preedit.cursor),
            None => terminal.cursor(),
        };
        let cursor_flags = self.view_cell(terminal, cursor_row, cursor_col).0.flags;
        let wide = cursor_flags & (Cell::WIDE | Cell::SPACER) != 0;
        // On the right half of a wide character the cursor is the one of its left half.
        let cursor_col = if cursor_flags & Cell::SPACER != 0 {
            cursor_col.saturating_sub(1)
        } else {
            cursor_col
        };
        let cursor_row_rebuilt = self.dirty_rows.contains(&cursor_row);
        // A view scrolled back shows no cell of the live screen, so there is no cursor.
        self.pane.cursor_visible = terminal.cursor_visible() && terminal.display_offset() == 0;
        self.pane.cursor_blinks = terminal.cursor_style().blinking;
        let key = CursorKey {
            row: cursor_row,
            col: cursor_col,
            shape: terminal.cursor_style().shape,
            focused: self.cursor_state.focused && self.pane.active,
            animated: self.blink_style == BlinkStyle::Expand
                && self.cursor_state.focused
                && self.pane.active
                && !wide,
            wide,
        };
        if cursor_row_rebuilt || self.pane.cursor_key != Some(key) {
            self.write_cursor(queue, terminal, key);
        }
    }

    /// Shows `text` at the bottom right of the grid, over it, or takes the notice away.
    /// The grid is not touched: taking it away shows the cells as they were.
    pub fn set_notice(&mut self, text: Option<&str>) {
        if self.notice.as_deref() == text {
            return;
        }
        self.notice = text.map(str::to_string);
        self.notice_dirty = true;
    }

    /// Builds the cells of the notice into their buffer: the default colors swapped and
    /// opaque, so it reads over any background, a translucent one too.
    fn write_notice(&mut self, queue: &wgpu::Queue) {
        self.notice_dirty = false;
        self.notice_instances = 0;
        let Some(text) = self.notice.as_deref() else {
            return;
        };
        let Some((chars, wide)) = notice_cells(text, self.settings.cols) else {
            return;
        };
        let mut glyphs = Vec::with_capacity(chars.len());
        let hints = ShapeHints {
            wide: &wide,
            ..ShapeHints::default()
        };
        self.font
            .shape(&chars, FaceStyle::REGULAR, hints, &mut glyphs);
        glyphs.resize(chars.len(), CellGlyphs::default());
        let row = self.settings.rows - 1;
        let first = self.settings.cols - chars.len();
        let fg = pack_color(self.settings.background);
        let bg = pack_color(self.settings.foreground);
        let mut bytes = vec![0u8; chars.len() * INSTANCE_SIZE];
        for (index, cell) in glyphs.iter().enumerate() {
            // A full atlas leaves the glyph blank: the notice never empties it.
            let glyph = self
                .glyph_slot(queue, cell, FaceStyle::REGULAR, true)
                .unwrap_or(BLANK_SLOT);
            CellInstance {
                col: (first + index) as u16,
                row: row as u16,
                glyph,
                fg,
                bg,
                decoration: 0,
            }
            .write(&mut bytes[index * INSTANCE_SIZE..(index + 1) * INSTANCE_SIZE]);
        }
        let buffer = self.notice_buffer.get_or_insert_with(|| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("notice instances"),
                size: (NOTICE_MAX_CELLS * INSTANCE_SIZE) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        queue.write_buffer(buffer, 0, &bytes);
        self.notice_instances = chars.len() as u32;
        #[cfg(test)]
        {
            self.stats.notice_writes += 1;
        }
    }

    /// Adds to the rows to rebuild the ones whose selected columns changed, and takes the
    /// new selection as the one the rows are built with.
    fn collect_selection_rows(&mut self, terminal: &Terminal) {
        terminal.fill_selection_rows(&mut self.pane.wanted_selection);
        if self.pane.wanted_selection.is_empty() && self.pane.applied_selection.is_empty() {
            return;
        }
        let at = |rows: &[Option<(usize, usize)>], row: usize| rows.get(row).copied().flatten();
        for row in 0..self.settings.rows {
            if at(&self.pane.wanted_selection, row) != at(&self.pane.applied_selection, row)
                && !self.dirty_rows.contains(&row)
            {
                self.dirty_rows.push(row);
            }
        }
        std::mem::swap(
            &mut self.pane.applied_selection,
            &mut self.pane.wanted_selection,
        );
    }

    /// Underlines the cells of the link under the pointer, `(row, first, last)` in the
    /// view; empty takes the underline away.
    pub fn set_link_hover(&mut self, cells: &[(usize, usize, usize)]) {
        if self.pane.hovered_link != cells {
            self.pane.hovered_link.clear();
            self.pane.hovered_link.extend_from_slice(cells);
        }
    }

    /// Adds to the rows to rebuild the ones the underline of a link left or reached.
    fn collect_link_rows(&mut self) {
        if self.pane.hovered_link == self.pane.applied_link {
            return;
        }
        let rows = self.settings.rows;
        for (row, _, _) in self.pane.hovered_link.iter().chain(&self.pane.applied_link) {
            if *row < rows && !self.dirty_rows.contains(row) {
                self.dirty_rows.push(*row);
            }
        }
        self.pane.applied_link.clone_from(&self.pane.hovered_link);
    }

    /// Shows `preedit` at the cursor, or takes it away with `None`. The rows it covers
    /// are rebuilt on the next frame; the terminal is not touched.
    pub fn set_preedit(&mut self, preedit: Option<Preedit>) {
        self.pane.preedit = preedit.filter(|preedit| !preedit.text.is_empty());
    }

    /// Lays the text being composed at the cursor and adds to the rows to rebuild the
    /// one it was on and the one it is on, when it changed. A view scrolled back does
    /// not show the cursor, nor the text.
    fn collect_preedit_rows(&mut self, terminal: &Terminal) {
        let wanted = self
            .pane
            .preedit
            .as_ref()
            .filter(|_| terminal.display_offset() == 0)
            .and_then(|preedit| PreeditCells::new(preedit, terminal.cursor(), self.settings.cols));
        if wanted == self.pane.applied_preedit {
            return;
        }
        let rows = [&wanted, &self.pane.applied_preedit].map(|cells| cells.as_ref().map(|c| c.row));
        for row in rows.into_iter().flatten() {
            if row < self.settings.rows && !self.dirty_rows.contains(&row) {
                self.dirty_rows.push(row);
            }
        }
        self.pane.applied_preedit = wanted;
    }

    /// The cell `(row, col)` of the view and its style, with the text being composed
    /// over the cells it covers, underlined.
    fn view_cell(&self, terminal: &Terminal, row: usize, col: usize) -> (Cell, Style) {
        if let Some(preedit) = &self.pane.applied_preedit
            && preedit.row == row
            && let Some(cell) = col
                .checked_sub(preedit.col)
                .and_then(|at| preedit.cells.get(at))
        {
            let style = Style {
                underline: Underline::Single,
                ..Style::default()
            };
            return (*cell, style);
        }
        let cell = terminal.view_cell(row, col);
        (cell, terminal.styles().get(cell.style))
    }

    /// Adds to the rows to rebuild the ones whose matches of a search changed, and takes
    /// the new matches as the ones the rows are built with.
    fn collect_search_rows(&mut self, terminal: &Terminal) {
        terminal.fill_search_rows(&mut self.pane.wanted_search);
        if self.pane.wanted_search.is_empty() && self.pane.applied_search.is_empty() {
            return;
        }
        let empty = Vec::new();
        for row in 0..self.settings.rows {
            let wanted = self.pane.wanted_search.get(row).unwrap_or(&empty);
            let applied = self.pane.applied_search.get(row).unwrap_or(&empty);
            if wanted != applied && !self.dirty_rows.contains(&row) {
                self.dirty_rows.push(row);
            }
        }
        std::mem::swap(&mut self.pane.applied_search, &mut self.pane.wanted_search);
    }

    /// Changes the backgrounds of the matches of a search and of the current one. Every
    /// row is rebuilt on the next frame; the glyph atlas is not touched.
    pub fn set_search_colors(&mut self, matches: Rgb, current: Rgb) {
        if self.search_colors != (matches, current) {
            self.search_colors = (matches, current);
            self.invalidate_all();
        }
    }

    /// Adds to the rows to rebuild the ones where a ligature was broken and is not any
    /// more, or is now. A cursor that only blinks changes nothing here.
    fn collect_break_rows(&mut self, terminal: &Terminal) {
        let wanted = self.wanted_breaks(terminal);
        if wanted == self.pane.applied_breaks {
            return;
        }
        let rows = (0..self.settings.rows).filter(|row| {
            let of_row = |cells: &[(usize, usize)]| {
                cells
                    .iter()
                    .filter(|(r, _)| r == row)
                    .copied()
                    .collect::<Vec<_>>()
            };
            of_row(&wanted) != of_row(&self.pane.applied_breaks)
        });
        for row in rows.collect::<Vec<_>>() {
            if !self.dirty_rows.contains(&row) {
                self.dirty_rows.push(row);
            }
        }
        self.pane.applied_breaks = wanted;
    }

    fn collect_dirty_rows(&mut self, terminal: &Terminal) {
        self.dirty_rows.clear();
        if self.pane.force_all {
            self.dirty_rows.extend(0..self.settings.rows);
        } else {
            self.dirty_rows.extend(terminal.damaged_rows());
        }
    }

    /// How the cursor looks when it is drawn: hollow without focus, otherwise the shape
    /// the program asked for.
    fn cursor_draw(key: CursorKey) -> CursorDraw {
        if !key.focused {
            return CursorDraw::Hollow;
        }
        match key.shape {
            CursorShape::Block => CursorDraw::Block,
            CursorShape::Underline => CursorDraw::Underline,
            CursorShape::Bar => CursorDraw::Bar,
        }
    }

    /// The instance of the cursor buffer of the pane `view` to draw in this frame, given
    /// its last `prepare` and the current focus and blink level. `None` when the cursor
    /// is not drawn.
    fn cursor_instance_of(&self, view: &PaneView) -> Option<u32> {
        if !view.cursor_visible {
            return None;
        }
        let CursorState { focused, level } = self.cursor_state;
        let focused = focused && view.active;
        // Without focus the cursor is a steady outline, and a steady cursor is full size.
        let step = if focused && view.cursor_blinks {
            cursor_step(level)
        } else {
            CURSOR_STEPS
        };
        let animated = view.cursor_key.is_some_and(|key| key.animated);
        match step {
            0 => None,
            step if step >= CURSOR_STEPS || !animated => Some(0),
            step => Some(step),
        }
    }

    /// Resolves one cell into the instance the GPU reads, with `cursor` drawn on it.
    ///
    /// With `degrade`, a glyph that does not fit in a full atlas is drawn blank instead
    /// of failing.
    fn cell_instance(
        &mut self,
        queue: &wgpu::Queue,
        terminal: &Terminal,
        (row, col): (usize, usize),
        cursor: Option<CursorDraw>,
        animated: bool,
        degrade: bool,
    ) -> Result<CellInstance, AtlasFull> {
        // The row was shaped just before: `shape_row` runs ahead of every cell of it.
        let glyphs = self.shaped_row.get(col).copied().unwrap_or_default();
        let settings = &self.settings;
        let (default_fg, default_bg) = self.default_colors();
        let (_, mut style) = self.view_cell(terminal, row, col);
        if self
            .pane
            .applied_link
            .iter()
            .any(|(r, first, last)| *r == row && (*first..=*last).contains(&col))
        {
            // The link under the pointer, underlined in the color of its text.
            style.underline = Underline::Single;
            style.underline_color = bamboo_term::Color::Default;
        }
        let mut look = CellLook::new(style, default_fg, default_bg, &settings.palette);
        let selected = self
            .pane
            .applied_selection
            .get(row)
            .copied()
            .flatten()
            .is_some_and(|(first, last)| (first..=last).contains(&col));
        if selected {
            look.bg = settings.selection;
            look.default_bg = false;
        }
        // A match of a search goes over the selection; its text takes the background
        // color, to read over the bright highlight.
        let found = self.pane.applied_search.get(row).and_then(|ranges| {
            ranges
                .iter()
                .find(|(first, last, _)| (*first..=*last).contains(&col))
        });
        if let Some((_, _, current)) = found {
            look.bg = if *current {
                self.search_colors.1
            } else {
                self.search_colors.0
            };
            look.fg = default_bg;
            look.underline_color = look.fg;
            look.default_bg = false;
        }
        if cursor == Some(CursorDraw::Block) && !animated {
            // The block swaps the colors of the cell with the cursor color. An animated
            // block does it in the shader, only inside the animated band.
            look.fg = default_bg;
            look.bg = settings.cursor;
            look.underline_color = look.fg;
            look.default_bg = false;
        }
        // Hidden text draws nothing: in the background color it would be an opaque
        // shape over a translucent background.
        let glyph = if look.hidden {
            BLANK_SLOT
        } else {
            self.glyph_slot(queue, &glyphs, look.face, degrade)?
        };
        let bg_alpha = if look.default_bg {
            veil_alpha(self.settings.opacity, self.pane.reversed)
        } else {
            255
        };
        Ok(CellInstance {
            col: col as u16,
            row: row as u16,
            glyph,
            fg: pack_color(look.fg),
            bg: pack_color_alpha(look.bg, bg_alpha),
            decoration: pack_color(look.underline_color) & 0x00ff_ffff
                | (look.decoration
                    | match cursor {
                        Some(draw) if animated => draw.animated_bits(),
                        cursor => CursorDraw::bits(cursor),
                    })
                    << 24,
        })
    }

    /// The atlas slot of what a cell shows, uploading it the first time. With `degrade`,
    /// a glyph that does not fit in a full atlas is blank instead of failing.
    fn glyph_slot(
        &mut self,
        queue: &wgpu::Queue,
        glyphs: &CellGlyphs,
        face: FaceStyle,
        degrade: bool,
    ) -> Result<u32, AtlasFull> {
        if self.font.is_color(glyphs) {
            if self.color_atlas.ensure(&self.device) {
                // The shader reads the atlas that now exists instead of the 1×1 texture.
                self.bar_gpu.bind_group = None;
                self.bind_group = Self::create_bind_group(
                    &self.device,
                    &self.bind_group_layout,
                    &self.uniform_buffer,
                    &self.atlas,
                    &self.color_atlas,
                );
            }
            match self
                .color_atlas
                .slot_for(queue, &mut self.font, glyphs, &mut self.color_scratch)
            {
                Some(slot) => Ok(slot | COLOR_BIT),
                None if degrade => Ok(BLANK_SLOT),
                None => Err(AtlasFull),
            }
        } else {
            match self.atlas.slot_for(queue, &mut self.font, glyphs, face) {
                Some(slot) => Ok(slot),
                None if degrade => Ok(BLANK_SLOT),
                None => Err(AtlasFull),
            }
        }
    }

    /// Shapes `row` into `shaped_row`: what each of its cells shows.
    ///
    /// Consecutive cells in the same face form a run that is shaped at once, so the
    /// font can join the characters of a ligature. Hidden text is shaped as spaces, and
    /// a run of only spaces is not shaped at all.
    fn shape_row(&mut self, terminal: &Terminal, row: usize) {
        let cols = self.settings.cols;
        self.shaped_row.clear();
        self.shaped_row.resize(cols, CellGlyphs::default());
        let mut start = 0;
        while start < cols {
            let face = face_of(self.view_cell(terminal, row, start).1);
            self.run_chars.clear();
            self.run_wide.clear();
            let mut end = start;
            while end < cols {
                let (cell, style) = self.view_cell(terminal, row, end);
                if face_of(style) != face {
                    break;
                }
                let hidden = style.attrs.contains(Attrs::HIDDEN);
                if cell.flags & Cell::WIDE != 0 && !hidden {
                    self.run_wide.push(end - start);
                }
                self.run_chars.push(if hidden { ' ' } else { cell.ch });
                end += 1;
            }
            if self.run_chars.iter().any(|ch| !matches!(ch, ' ' | '\0')) {
                self.run_breaks.clear();
                self.run_breaks.extend(
                    self.pane
                        .applied_breaks
                        .iter()
                        .filter(|(r, c)| *r == row && (start..end).contains(c))
                        .map(|(_, c)| c - start),
                );
                // A ligature that crosses an edge of the selection is drawn apart.
                self.run_edges.clear();
                if let Some(Some((first, last))) = self.pane.applied_selection.get(row) {
                    self.run_edges.extend(
                        [*first, *last + 1]
                            .into_iter()
                            .filter(|edge| (start + 1..end).contains(edge))
                            .map(|edge| edge - start),
                    );
                }
                // And one that crosses the edge of a match of a search.
                if let Some(ranges) = self.pane.applied_search.get(row) {
                    self.run_edges.extend(
                        ranges
                            .iter()
                            .flat_map(|(first, last, _)| [*first, *last + 1])
                            .filter(|edge| (start + 1..end).contains(edge))
                            .map(|edge| edge - start),
                    );
                    self.run_edges.sort_unstable();
                    self.run_edges.dedup();
                }
                let hints = ShapeHints {
                    breaks: &self.run_breaks,
                    edges: &self.run_edges,
                    wide: &self.run_wide,
                };
                self.font
                    .shape(&self.run_chars, face, hints, &mut self.run_glyphs);
                self.shaped_row[start..end].copy_from_slice(&self.run_glyphs);
            }
            start = end;
        }
    }

    /// Builds the instances of one row, without the cursor, and uploads them.
    fn write_row(
        &mut self,
        queue: &wgpu::Queue,
        terminal: &Terminal,
        row: usize,
        degrade: bool,
    ) -> Result<(), AtlasFull> {
        self.shape_row(terminal, row);
        for col in 0..self.settings.cols {
            let instance = self.cell_instance(queue, terminal, (row, col), None, false, degrade)?;
            instance
                .write(&mut self.pane.row_bytes[col * INSTANCE_SIZE..(col + 1) * INSTANCE_SIZE]);
        }
        let offset = (row * self.settings.cols * INSTANCE_SIZE) as u64;
        queue.write_buffer(&self.pane.instance_buffer, offset, &self.pane.row_bytes);
        #[cfg(test)]
        {
            self.stats.rows_rebuilt += 1;
        }
        Ok(())
    }

    /// Builds the cell under the cursor, with the cursor drawn on it, into its buffer.
    ///
    /// Instance 0 is the cursor at full size. With the expand style the other
    /// `CURSOR_STEPS - 1` instances are the same animated cell: they only differ in their
    /// index, which the shader turns into the size of the cursor.
    fn write_cursor(&mut self, queue: &wgpu::Queue, terminal: &Terminal, key: CursorKey) {
        let draw = Self::cursor_draw(key);
        // Over a wide character the outline is shared by the two cells.
        let left_draw = match draw {
            CursorDraw::Hollow if key.wide => CursorDraw::HollowLeft,
            draw => draw,
        };
        self.shape_row(terminal, key.row);
        // The rows were written just before, so the glyph is in the atlas; if the atlas
        // is somehow full, the cell is drawn blank rather than failing.
        let Ok(full) = self.cell_instance(
            queue,
            terminal,
            (key.row, key.col),
            Some(left_draw),
            false,
            true,
        ) else {
            return;
        };
        let mut bytes = vec![0u8; INSTANCE_SIZE];
        full.write(&mut bytes);
        if key.animated {
            let Ok(step) =
                self.cell_instance(queue, terminal, (key.row, key.col), Some(draw), true, true)
            else {
                return;
            };
            let mut step_bytes = [0u8; INSTANCE_SIZE];
            step.write(&mut step_bytes);
            for _ in 1..CURSOR_STEPS {
                bytes.extend_from_slice(&step_bytes);
            }
        }
        // A wide character is covered on both cells, except by a bar, which only marks
        // the left edge.
        self.pane.cursor_instances = 1;
        if key.wide && draw != CursorDraw::Bar {
            let right_draw = match draw {
                CursorDraw::Hollow => CursorDraw::HollowRight,
                draw => draw,
            };
            let Ok(right) = self.cell_instance(
                queue,
                terminal,
                (key.row, key.col + 1),
                Some(right_draw),
                false,
                true,
            ) else {
                return;
            };
            let mut right_bytes = [0u8; INSTANCE_SIZE];
            right.write(&mut right_bytes);
            bytes.extend_from_slice(&right_bytes);
            self.pane.cursor_instances = 2;
        }
        queue.write_buffer(&self.pane.cursor_buffer, 0, &bytes);
        self.pane.cursor_key = Some(key);
        self.cursor_generation += 1;
        #[cfg(test)]
        {
            self.stats.cursor_writes += 1;
        }
    }

    /// Where the cursor of the pane with the focus can be shown by a layer of its own
    /// (H12.6), as of the last `prepare`. `None` when it cannot: without the focus, with
    /// the cursor hidden, steady or under a composed text or the notice, or when its cell
    /// does not show whole in its pane.
    pub fn cursor_layer(&self) -> Option<CursorLayer> {
        let view = &self.pane;
        let key = view.cursor_key?;
        if !self.cursor_state.focused
            || !view.active
            || !view.cursor_visible
            || !view.cursor_blinks
            || view.applied_preedit.is_some()
            || self.notice.is_some()
            || !key.focused
        {
            return None;
        }
        let metrics = self.font.cell_metrics();
        let (x0, y0) = self.origin_of(view);
        let x = x0 + key.col as u32 * metrics.width;
        let y = y0 + key.row as u32 * metrics.height;
        let width = metrics.width * view.cursor_instances;
        let height = metrics.height;
        let (left, top, clip_width, clip_height) = self.scissor_of(view)?;
        let inside = x >= left
            && y >= top
            && x + width <= left + clip_width
            && y + height <= top + clip_height;
        inside.then_some(CursorLayer {
            rect: [x, y, width, height],
            generation: self.cursor_generation,
            horizontal: key.shape == CursorShape::Underline,
        })
    }

    /// Whether the cursor of the pane with the focus is shown by its layer, so the grid
    /// draws its cell without it. Nothing is uploaded.
    pub fn set_cursor_in_layer(&mut self, in_layer: bool) {
        self.cursor_in_layer = in_layer;
    }

    /// Writes what [`Self::draw_cursor_layer`] needs to draw the cursor at `rect` (from
    /// [`Self::cursor_layer`]) into a target of that size.
    pub fn prepare_cursor_layer(&mut self, queue: &wgpu::Queue, rect: [u32; 4]) {
        let metrics = self.font.cell_metrics();
        let (x0, y0) = self.origin_of(&self.pane);
        let block = uniform_bytes(
            (rect[2], rect[3]),
            (metrics.width, metrics.height),
            (x0 as f32 - rect[0] as f32, y0 as f32 - rect[1] as f32),
            self.atlas.layout().per_row,
            metrics.baseline,
            (
                pack_color(self.settings.cursor),
                pack_color(self.colors_of(self.pane.reversed).1),
            ),
            CURSOR_ONLY,
        );
        let buffer = match self.layer_gpu.take() {
            Some((buffer, _)) => buffer,
            None => self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("cursor layer uniforms"),
                size: u64::from(self.uniform_stride),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        };
        queue.write_buffer(&buffer, 0, &block);
        // Made again each time: the atlas may have been replaced since the last one.
        let bind_group = Self::create_bind_group(
            &self.device,
            &self.bind_group_layout,
            &buffer,
            &self.atlas,
            &self.color_atlas,
        );
        self.layer_gpu = Some((buffer, bind_group));
    }

    /// Draws only the cursor of the pane with the focus, as written by the last
    /// [`Self::prepare_cursor_layer`], into a pass over a target the size of its rect.
    pub fn draw_cursor_layer(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some((_, bind_group)) = &self.layer_gpu else {
            return;
        };
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, bind_group, &[0]);
        pass.set_vertex_buffer(0, self.pane.cursor_buffer.slice(..));
        pass.draw(0..6, 0..self.pane.cursor_instances);
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        for view in self.parked.iter().chain(std::iter::once(&self.pane)) {
            let (rows, cols) = if std::ptr::eq(view, &self.pane) {
                (self.settings.rows, self.settings.cols)
            } else {
                view.size
            };
            let Some((x, y, width, height)) = self.scissor_of(view) else {
                continue;
            };
            pass.set_scissor_rect(x, y, width, height);
            pass.set_bind_group(0, &self.bind_group, &[self.slot_offset(view)]);
            pass.set_vertex_buffer(0, view.instance_buffer.slice(..));
            pass.draw(0..6, 0..(rows * cols) as u32);
            let in_layer = self.cursor_in_layer && std::ptr::eq(view, &self.pane);
            if !in_layer && let Some(instance) = self.cursor_instance_of(view) {
                pass.set_vertex_buffer(0, view.cursor_buffer.slice(..));
                let count = if instance == 0 {
                    view.cursor_instances
                } else {
                    1
                };
                pass.draw(0..6, instance..instance + count);
            }
        }
        let (width, height) = self.surface_size;
        pass.set_scissor_rect(0, 0, width, height);
        self.frames.draw(pass);
        // The notice is over the pane with the focus, whose block is the one bound last.
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[self.slot_offset(&self.pane)]);
        if self.notice.is_some()
            && self.notice_instances > 0
            && let Some(buffer) = &self.notice_buffer
        {
            pass.set_vertex_buffer(0, buffer.slice(..));
            pass.draw(0..6, 0..self.notice_instances);
        }
        self.draw_tab_bar(pass);
    }
}

/// The cells of a notice `text` in a grid `cols` wide: a space on each side, wide
/// characters followed by the space of their right half, and `…` at the end when it does
/// not fit in [`NOTICE_MAX_CELLS`] or in the grid. Also the cells that start a wide
/// character, for shaping. `None` when the grid is too narrow for one.
pub(crate) fn notice_cells(text: &str, cols: usize) -> Option<(Vec<char>, Vec<usize>)> {
    fit_cells(text, NOTICE_MAX_CELLS.min(cols))
}

/// The cells of `text` in at most `max` cells: a space on each side, wide characters
/// followed by the space of their right half, and `…` at the end when it does not fit.
/// Also the cells that start a wide character, for shaping. `None` below 3 cells.
pub(crate) fn fit_cells(text: &str, max: usize) -> Option<(Vec<char>, Vec<usize>)> {
    use unicode_width::UnicodeWidthChar;
    if max < 3 {
        return None;
    }
    let room = max - 2;
    let visible: Vec<(char, usize)> = text
        .chars()
        .filter_map(|ch| match ch.width() {
            Some(width @ 1..=2) => Some((ch, width)),
            _ => None,
        })
        .collect();
    let total: usize = visible.iter().map(|(_, width)| width).sum();
    // Without room for all of it, the last cell left is for `…`.
    let limit = if total <= room { room } else { room - 1 };
    let mut chars = vec![' '];
    let mut wide = Vec::new();
    let mut used = 0;
    for (ch, width) in visible {
        if used + width > limit {
            break;
        }
        if width == 2 {
            wide.push(chars.len());
        }
        chars.push(ch);
        if width == 2 {
            chars.push(' ');
        }
        used += width;
    }
    if total > room {
        chars.push('…');
    }
    chars.push(' ');
    Some((chars, wide))
}

/// The glyph atlas has no free slot.
struct AtlasFull;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_pack_as_abgr_with_full_opacity() {
        assert_eq!(pack_color(Rgb::from_hex(0x1a1b26)), 0xff26_1b1a);
        assert_eq!(pack_color(Rgb::from_hex(0x000000)), 0xff00_0000);
    }

    #[test]
    fn instances_serialize_little_endian() {
        let mut bytes = [0u8; INSTANCE_SIZE];
        CellInstance {
            col: 5,
            row: 3,
            glyph: 7,
            fg: 0x1122_3344,
            bg: 0x5566_7788,
            decoration: 0x0899_aabb,
        }
        .write(&mut bytes);
        assert_eq!(&bytes[0..4], &0x0003_0005u32.to_le_bytes());
        assert_eq!(&bytes[4..8], &7u32.to_le_bytes());
        assert_eq!(&bytes[8..12], &0x1122_3344u32.to_le_bytes());
        assert_eq!(&bytes[12..16], &0x5566_7788u32.to_le_bytes());
        assert_eq!(&bytes[16..20], &0x0899_aabbu32.to_le_bytes());
    }

    const FG: Rgb = Rgb::from_hex(0xc0caf5);
    const BG: Rgb = Rgb::from_hex(0x1a1b26);

    fn look(style: Style) -> CellLook {
        CellLook::new(style, FG, BG, &Palette::standard())
    }

    #[test]
    fn the_default_style_uses_the_default_colors() {
        let look = look(Style::default());
        assert_eq!((look.fg, look.bg), (FG, BG));
        assert_eq!(look.underline_color, FG);
        assert_eq!(look.decoration, 0);
        assert_eq!(look.face, FaceStyle::REGULAR);
    }

    #[test]
    fn inverse_swaps_the_colors_and_the_underline_follows_the_text() {
        let mut style = Style {
            fg: bamboo_term::Color::Indexed(1),
            underline: Underline::Single,
            ..Style::default()
        };
        style.attrs.set(Attrs::INVERSE, true);
        let look = look(style);
        assert_eq!(look.bg, palette::indexed(1));
        assert_eq!(look.fg, BG);
        assert_eq!(look.underline_color, BG);
    }

    #[test]
    fn dim_fades_and_hidden_matches_the_background() {
        let mut dim = Style::default();
        dim.attrs.set(Attrs::DIM, true);
        let faded = look(dim).fg;
        assert_ne!(faded, FG);
        assert!(faded.r < FG.r && faded.r > BG.r);

        let mut hidden = Style::default();
        hidden.attrs.set(Attrs::HIDDEN, true);
        assert_eq!(look(hidden).fg, BG);
    }

    #[test]
    fn bold_and_italic_choose_the_face() {
        let mut style = Style::default();
        style.attrs.set(Attrs::BOLD, true);
        style.attrs.set(Attrs::ITALIC, true);
        assert_eq!(
            look(style).face,
            FaceStyle {
                bold: true,
                italic: true
            }
        );
    }

    #[test]
    fn decorations_pack_the_shape_and_the_strikethrough() {
        assert_eq!(decoration_bits(Underline::None, false), 0);
        assert_eq!(decoration_bits(Underline::Curly, false), 3);
        assert_eq!(decoration_bits(Underline::Dashed, true), 5 | 8);
        assert_eq!(decoration_bits(Underline::None, true), 8);
    }

    #[test]
    fn an_explicit_underline_color_wins_over_the_text_color() {
        let style = Style {
            underline: Underline::Curly,
            underline_color: bamboo_term::Color::Rgb(1, 2, 3),
            ..Style::default()
        };
        assert_eq!(look(style).underline_color, Rgb::from_hex(0x010203));
    }

    #[test]
    fn uniform_block_matches_the_shader_layout() {
        let bytes = uniform_bytes(
            (1392, 816),
            (17, 33),
            (16.0, 12.0),
            30,
            26,
            (0xff12_3456, 0xff65_4321),
            CURSOR_ONLY,
        );
        let float =
            |index: usize| f32::from_le_bytes(bytes[index * 4..index * 4 + 4].try_into().unwrap());
        assert_eq!(
            [float(0), float(1), float(2), float(3), float(4), float(5)],
            [1392.0, 816.0, 17.0, 33.0, 16.0, 12.0]
        );
        assert_eq!(&bytes[24..28], &30u32.to_le_bytes());
        assert_eq!(&bytes[28..32], &26u32.to_le_bytes());
        assert_eq!(&bytes[32..36], &0xff12_3456u32.to_le_bytes());
        assert_eq!(&bytes[36..40], &0xff65_4321u32.to_le_bytes());
        assert_eq!(&bytes[40..44], &CURSOR_ONLY.to_le_bytes());
        assert_eq!(bytes.len(), 48);
    }
}

/// Tests that render to an offscreen texture and inspect the pixels. They are skipped
/// when no GPU adapter is available. Set `BAMBOO_SNAPSHOT_DIR` to also write PNG files.
#[cfg(test)]
mod gpu_tests {
    use bamboo_term::Processor;

    use super::*;
    use crate::layout::grid_pixel_size;
    use crate::palette::{self, Palette};

    const BACKGROUND: Rgb = Rgb::from_hex(0x1a1b26);
    const FOREGROUND: Rgb = Rgb::from_hex(0xc0caf5);
    const CURSOR: Rgb = Rgb::from_hex(0xff9e64);
    const SELECTION: Rgb = Rgb::from_hex(0x33467c);
    const SCALE: f64 = 2.0;

    type Pixel = [u8; 4];

    fn pixel(color: Rgb) -> Pixel {
        [color.r, color.g, color.b, 255]
    }

    struct Harness {
        device: wgpu::Device,
        queue: wgpu::Queue,
        grid: GridRenderer,
        terminal: Terminal,
        processor: Processor,
        size: (u32, u32),
        metrics: CellMetrics,
        padding: (u32, u32),
        /// The height of the tab bar, `0` without one.
        bar: u32,
    }

    struct Frame {
        pixels: Vec<u8>,
        width: u32,
        metrics: CellMetrics,
        padding: (u32, u32),
    }

    impl Frame {
        fn at(&self, x: u32, y: u32) -> Pixel {
            let index = ((y * self.width + x) * 4) as usize;
            self.pixels[index..index + 4].try_into().unwrap()
        }

        /// Every pixel of the cell at `(row, col)`.
        fn cell(&self, row: usize, col: usize) -> Vec<Pixel> {
            let x0 = self.padding.0 + col as u32 * self.metrics.width;
            let y0 = self.padding.1 + row as u32 * self.metrics.height;
            (y0..y0 + self.metrics.height)
                .flat_map(|y| (x0..x0 + self.metrics.width).map(move |x| (x, y)))
                .map(|(x, y)| self.at(x, y))
                .collect()
        }
    }

    impl Harness {
        fn new(rows: usize, cols: usize) -> Option<Self> {
            Self::with_font(rows, cols, Font::load(14.0, SCALE).ok()?)
        }

        fn with_font(rows: usize, cols: usize, font: Font) -> Option<Self> {
            Self::build(rows, cols, font, 0.0)
        }

        /// A harness whose window has a tab bar of `tab_bar_pt` above the grid.
        fn with_tab_bar(rows: usize, cols: usize, tab_bar_pt: f32) -> Option<Self> {
            Self::build(rows, cols, Font::load(14.0, SCALE).ok()?, tab_bar_pt)
        }

        fn build(rows: usize, cols: usize, font: Font, tab_bar_pt: f32) -> Option<Self> {
            let instance = wgpu::Instance::default();
            let adapter = pollster::block_on(
                instance.request_adapter(&wgpu::RequestAdapterOptions::default()),
            )
            .ok()?;
            let (device, queue) =
                pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                    .ok()?;
            let metrics = font.cell_metrics();
            let settings = GridSettings {
                rows,
                cols,
                font_size_pt: 14.0,
                scale_factor: SCALE,
                padding_pt: (8.0, 6.0),
                background: BACKGROUND,
                foreground: FOREGROUND,
                cursor: CURSOR,
                selection: SELECTION,
                palette: Palette::standard(),
                opacity: 1.0,
                tab_bar_pt,
            };
            let padding = scaled_padding(settings.padding_pt, SCALE);
            let (width, height) = grid_pixel_size(metrics, rows, cols, padding);
            let mut grid = GridRenderer::new(
                &device,
                &queue,
                wgpu::TextureFormat::Rgba8Unorm,
                font,
                settings,
                (width, height),
            );
            let bar = grid.tab_bar_height();
            let size = (width, height + bar);
            grid.set_surface_size(&queue, size.0, size.1);
            Some(Self {
                device,
                queue,
                grid,
                terminal: Terminal::new(rows, cols),
                processor: Processor::new(),
                size,
                metrics,
                padding,
                bar,
            })
        }

        /// Resizes the terminal and the grid and fits the target to the new grid.
        fn resize_grid(&mut self, rows: usize, cols: usize) {
            self.terminal.resize(rows, cols);
            self.grid.resize_grid(&self.device, rows, cols);
            let (width, height) = grid_pixel_size(self.metrics, rows, cols, self.padding);
            self.size = (width, height + self.bar);
            self.grid
                .set_surface_size(&self.queue, self.size.0, self.size.1);
        }

        fn feed(&mut self, text: &str) {
            self.processor.advance(&mut self.terminal, text.as_bytes());
        }

        fn frame_after(&mut self, text: &str) -> Frame {
            self.feed(text);
            self.frame()
        }

        /// Draws the terminal the way the app does and reads the pixels back.
        fn frame(&mut self) -> Frame {
            self.grid.prepare(&self.queue, &mut self.terminal);
            let pixels = self.render(self.size, self.grid.clear_color(), |grid, pass| {
                grid.draw(pass);
            });
            Frame {
                pixels,
                width: self.size.0,
                metrics: self.metrics,
                // The cells of the grid start below the bar.
                padding: (self.padding.0, self.padding.1 + self.bar),
            }
        }

        /// Draws the cursor into a target the size of its layer, as the app does on
        /// macOS (H12.6); `None` when the cursor cannot go to a layer.
        fn layer_frame(&mut self) -> Option<(CursorLayer, Frame)> {
            self.grid.prepare(&self.queue, &mut self.terminal);
            let layer = self.grid.cursor_layer()?;
            self.grid.prepare_cursor_layer(&self.queue, layer.rect);
            let size = (layer.rect[2], layer.rect[3]);
            let pixels = self.render(size, wgpu::Color::TRANSPARENT, |grid, pass| {
                grid.draw_cursor_layer(pass);
            });
            Some((
                layer,
                Frame {
                    pixels,
                    width: size.0,
                    metrics: self.metrics,
                    padding: (0, 0),
                },
            ))
        }

        fn render(
            &self,
            (width, height): (u32, u32),
            clear: wgpu::Color,
            draw: impl FnOnce(&GridRenderer, &mut wgpu::RenderPass<'_>),
        ) -> Vec<u8> {
            let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("test target"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let unpadded = width * 4;
            let padded = unpadded.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
            let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("test readback"),
                size: u64::from(padded * height),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });

            let mut encoder = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("test pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: &view,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Clear(clear),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                draw(&self.grid, &mut pass);
            }
            encoder.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded),
                        rows_per_image: Some(height),
                    },
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
            self.queue.submit([encoder.finish()]);

            let slice = buffer.slice(..);
            let (sender, receiver) = std::sync::mpsc::channel();
            slice.map_async(wgpu::MapMode::Read, move |result| {
                sender.send(result).unwrap();
            });
            self.device
                .poll(wgpu::PollType::wait_indefinitely())
                .expect("poll the device");
            receiver.recv().unwrap().expect("map the readback buffer");
            let mapped = slice.get_mapped_range().expect("read the mapped range");
            let mut pixels = Vec::with_capacity((unpadded * height) as usize);
            for row in mapped.chunks(padded as usize).take(height as usize) {
                pixels.extend_from_slice(&row[..unpadded as usize]);
            }
            drop(mapped);
            buffer.unmap();
            pixels
        }
    }

    /// Writes the frame as a PNG when `BAMBOO_SNAPSHOT_DIR` is set.
    fn snapshot(name: &str, frame: &Frame) {
        let Some(dir) = std::env::var_os("BAMBOO_SNAPSHOT_DIR").filter(|dir| !dir.is_empty())
        else {
            return;
        };
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        let height = frame.pixels.len() as u32 / 4 / frame.width;
        let file = std::fs::File::create(path).expect("create snapshot");
        let mut encoder = png::Encoder::new(file, frame.width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .and_then(|mut writer| writer.write_image_data(&frame.pixels))
            .expect("write snapshot");
    }

    macro_rules! harness {
        ($rows:expr, $cols:expr) => {
            match Harness::new($rows, $cols) {
                Some(harness) => harness,
                None => {
                    eprintln!("skipping: no GPU adapter or system font");
                    return;
                }
            }
        };
    }

    /// JetBrains Mono Regular (SIL OFL 1.1), kept with the font crate's tests.
    const LIGATURE_FONT: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../bamboo-font/tests/fonts/JetBrainsMono-Regular.ttf"
    );

    /// A harness with a font that has ligatures, or `None` (the test is skipped) when
    /// there is no GPU.
    fn ligature_harness(rows: usize, cols: usize) -> Option<Harness> {
        let font = Font::load_file(std::path::Path::new(LIGATURE_FONT), 14.0, SCALE)
            .expect("the test font loads");
        let harness = Harness::with_font(rows, cols, font);
        if harness.is_none() {
            eprintln!("skipping: no GPU adapter");
        }
        harness
    }

    const LIGATURES_OFF: [Feature; 2] = [
        Feature {
            tag: *b"liga",
            enabled: false,
        },
        Feature {
            tag: *b"calt",
            enabled: false,
        },
    ];

    fn drawn(frame: &Frame, row: usize, cols: std::ops::Range<usize>) -> Vec<Vec<Pixel>> {
        cols.map(|col| frame.cell(row, col)).collect()
    }

    #[test]
    fn held_cells_keep_what_they_showed_until_released() {
        let Some(mut harness) = Harness::new(3, 10) else {
            return;
        };
        let before = harness.frame_after("a");
        harness.grid.set_held(true);
        let held = harness.frame_after("\rb");
        assert_eq!(held.cell(0, 0), before.cell(0, 0));
        // The damage is kept, so releasing draws the change.
        harness.grid.set_held(false);
        let released = harness.frame();
        assert_ne!(released.cell(0, 0), before.cell(0, 0));
        assert!(count(&released.cell(0, 0), FOREGROUND) > 0);
    }

    #[test]
    fn a_ligature_changes_how_its_cells_look() {
        let Some(mut on) = ligature_harness(4, 20) else {
            return;
        };
        let Some(mut off) = ligature_harness(4, 20) else {
            return;
        };
        off.grid.set_font_features(&LIGATURES_OFF);
        let with = on.frame_after("a -> b");
        let without = off.frame_after("a -> b");
        assert_ne!(drawn(&with, 0, 2..4), drawn(&without, 0, 2..4));
        // The cells around it are the same.
        assert_eq!(drawn(&with, 0, 0..2), drawn(&without, 0, 0..2));
        assert_eq!(drawn(&with, 0, 4..8), drawn(&without, 0, 4..8));
        // Both cells of the ligature have ink, in the foreground color.
        for col in [2, 3] {
            assert!(count(&with.cell(0, col), FOREGROUND) > 0, "column {col}");
        }
    }

    #[test]
    fn a_ligature_is_rasterized_once_and_reused() {
        let Some(mut harness) = ligature_harness(4, 30) else {
            return;
        };
        let _ = harness.frame_after("-> ");
        let once = harness.grid.atlas.slot_count();
        // The same ligature in other places, in the same row and in another one.
        let _ = harness.frame_after("-> ->\r\n-> ");
        assert_eq!(harness.grid.atlas.slot_count(), once);
    }

    #[test]
    fn each_cell_of_a_ligature_keeps_its_own_colors() {
        let Some(mut harness) = ligature_harness(4, 20) else {
            return;
        };
        let frame = harness.frame_after("\x1b[31m-\x1b[42m>\x1b[0m");
        let red = palette::resolve(
            bamboo_term::Color::Indexed(1),
            FOREGROUND,
            &Palette::standard(),
        );
        let green = palette::resolve(
            bamboo_term::Color::Indexed(2),
            BACKGROUND,
            &Palette::standard(),
        );
        assert!(count(&frame.cell(0, 0), red) > 0);
        assert!(count(&frame.cell(0, 1), red) > 0);
        assert!(count(&frame.cell(0, 1), green) > 0);
        assert_eq!(count(&frame.cell(0, 0), green), 0);
    }

    #[test]
    fn turning_the_features_off_and_on_matches_a_fresh_grid() {
        let Some(mut harness) = ligature_harness(4, 24) else {
            return;
        };
        let text = "x -> => != === <!-- y";
        let Some(mut fresh_on) = ligature_harness(4, 24) else {
            return;
        };
        let Some(mut fresh_off) = ligature_harness(4, 24) else {
            return;
        };
        fresh_off.grid.set_font_features(&LIGATURES_OFF);
        let on = fresh_on.frame_after(text).pixels;
        let off = fresh_off.frame_after(text).pixels;
        assert_ne!(on, off);

        assert_eq!(harness.frame_after(text).pixels, on);
        harness.grid.set_font_features(&LIGATURES_OFF);
        assert_eq!(harness.frame().pixels, off);
        harness
            .grid
            .set_font_features(&bamboo_font::DEFAULT_FEATURES);
        assert_eq!(harness.frame().pixels, on);
    }

    #[test]
    fn changing_the_features_keeps_the_atlas_and_redraws_every_row() {
        let Some(mut harness) = ligature_harness(4, 20) else {
            return;
        };
        let _ = harness.frame_after("a -> b");
        let rebuilds = harness.grid.atlas_rebuilds;
        harness.grid.set_font_features(&LIGATURES_OFF);
        harness.grid.reset_stats();
        let _ = harness.frame();
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds);
        assert_eq!(harness.grid.stats().rows_rebuilt, 4);
    }

    #[test]
    fn a_new_font_changes_the_cell_and_redraws_everything() {
        let Some(mut harness) = ligature_harness(4, 20) else {
            return;
        };
        let _ = harness.frame_after("hello");
        let before = harness.grid.cell_metrics();
        let rebuilds = harness.grid.atlas_rebuilds;
        let menlo = Font::load(14.0, SCALE).unwrap();
        harness
            .grid
            .set_font(&harness.device, &harness.queue, menlo);
        assert_ne!(harness.grid.cell_metrics(), before);
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds + 1);
        harness.grid.reset_stats();
        harness.metrics = harness.grid.cell_metrics();
        harness.size = grid_pixel_size(harness.metrics, 4, 20, harness.padding);
        harness
            .grid
            .set_surface_size(&harness.queue, harness.size.0, harness.size.1);
        let frame = harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 4);
        assert!(!all_equal(&frame.cell(0, 0), BACKGROUND));
    }

    #[test]
    fn a_ligature_under_the_cursor_still_draws() {
        let Some(mut harness) = ligature_harness(4, 20) else {
            return;
        };
        harness.feed("->\x1b[1;2H");
        let frame = harness.frame();
        // The block cursor is on the `>` cell: it is filled, and the ligature's ink is cut
        // out of it in the cell's own colors.
        assert!(count(&frame.cell(0, 1), CURSOR) > 0);
        assert!(count(&frame.cell(0, 1), BACKGROUND) > 0);
        assert!(count(&frame.cell(0, 0), FOREGROUND) > 0);
    }

    // --- breaking ligatures (H5.2) ---

    /// The cursor on the `>` of `-> =>` after the text.
    const CURSOR_ON_ARROW: &str = "a -> b =>\x1b[1;4H";

    #[test]
    fn the_cursor_breaks_the_ligature_under_it_and_only_that_one() {
        let Some(mut broken) = ligature_harness(4, 24) else {
            return;
        };
        let Some(mut apart) = ligature_harness(4, 24) else {
            return;
        };
        let Some(mut whole) = ligature_harness(4, 24) else {
            return;
        };
        broken.grid.set_break_at_cursor(true);
        apart.grid.set_font_features(&LIGATURES_OFF);
        let broken = broken.frame_after(CURSOR_ON_ARROW);
        let apart = apart.frame_after(CURSOR_ON_ARROW);
        let whole = whole.frame_after(CURSOR_ON_ARROW);
        // The ligature under the cursor is drawn as separate characters...
        assert_eq!(drawn(&broken, 0, 0..6), drawn(&apart, 0, 0..6));
        assert_ne!(drawn(&broken, 0, 2..4), drawn(&whole, 0, 2..4));
        // ...and the other one stays whole.
        assert_eq!(drawn(&broken, 0, 7..9), drawn(&whole, 0, 7..9));
        assert_ne!(drawn(&broken, 0, 7..9), drawn(&apart, 0, 7..9));
    }

    #[test]
    fn keep_is_the_same_wherever_the_cursor_is() {
        let Some(mut on) = ligature_harness(4, 24) else {
            return;
        };
        let Some(mut away) = ligature_harness(4, 24) else {
            return;
        };
        let on = on.frame_after(CURSOR_ON_ARROW);
        let away = away.frame_after("a -> b =>\x1b[1;1H");
        assert_eq!(drawn(&on, 0, 2..3), drawn(&away, 0, 2..3));
        assert_eq!(drawn(&on, 0, 4..9), drawn(&away, 0, 4..9));
    }

    #[test]
    fn the_ligature_comes_back_when_the_cursor_leaves() {
        let Some(mut harness) = ligature_harness(4, 24) else {
            return;
        };
        harness.grid.set_break_at_cursor(true);
        let _ = harness.frame_after("a -> b");
        let on_it = harness.frame_after("\x1b[1;3H");
        harness.feed("\x1b[1;6H");
        let away = harness.frame();
        assert_ne!(drawn(&on_it, 0, 2..4), drawn(&away, 0, 2..4));
        let Some(mut keep) = ligature_harness(4, 24) else {
            return;
        };
        assert_eq!(away.pixels, keep.frame_after("a -> b\x1b[1;6H").pixels);
    }

    #[test]
    fn a_hidden_cursor_breaks_nothing() {
        let Some(mut harness) = ligature_harness(4, 24) else {
            return;
        };
        let Some(mut keep) = ligature_harness(4, 24) else {
            return;
        };
        harness.grid.set_break_at_cursor(true);
        let hidden = harness.frame_after("a -> b\x1b[1;4H\x1b[?25l");
        assert_eq!(
            hidden.pixels,
            keep.frame_after("a -> b\x1b[1;4H\x1b[?25l").pixels
        );
    }

    #[test]
    fn the_blink_and_the_focus_do_not_move_the_ligature() {
        let Some(mut harness) = ligature_harness(4, 24) else {
            return;
        };
        harness.grid.set_break_at_cursor(true);
        let _ = harness.frame_after(CURSOR_ON_ARROW);
        harness.grid.reset_stats();
        for blink_on in [false, true, false] {
            harness.grid.set_blink_on(blink_on);
            let _ = harness.frame();
        }
        harness.grid.set_focused(false);
        let _ = harness.frame();
        harness.grid.set_focused(true);
        let _ = harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
    }

    #[test]
    fn moving_the_cursor_draws_again_only_the_rows_it_left_and_reached() {
        let Some(mut harness) = ligature_harness(6, 24) else {
            return;
        };
        harness.grid.set_break_at_cursor(true);
        let _ = harness.frame_after("-> a\r\n\r\n\r\nb\x1b[1;1H");
        let rebuilds = harness.grid.atlas_rebuilds;
        harness.grid.reset_stats();
        harness.feed("\x1b[3;1H");
        let _ = harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 2);
        harness.grid.reset_stats();
        harness.feed("\x1b[3;5H");
        let _ = harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 1);
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds);
    }

    #[test]
    fn turning_the_break_on_or_off_draws_again_only_the_cursor_row() {
        let Some(mut harness) = ligature_harness(6, 24) else {
            return;
        };
        let _ = harness.frame_after("-> a\r\n-> b\x1b[1;1H");
        let rebuilds = harness.grid.atlas_rebuilds;
        for enabled in [true, false] {
            harness.grid.reset_stats();
            harness.grid.set_break_at_cursor(enabled);
            let _ = harness.frame();
            assert_eq!(harness.grid.stats().rows_rebuilt, 1, "{enabled}");
        }
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds);
    }

    #[test]
    fn a_cell_asked_to_break_breaks_its_ligature_like_the_cursor() {
        let Some(mut asked) = ligature_harness(4, 24) else {
            return;
        };
        let Some(mut apart) = ligature_harness(4, 24) else {
            return;
        };
        let Some(mut whole) = ligature_harness(4, 24) else {
            return;
        };
        apart.grid.set_font_features(&LIGATURES_OFF);
        asked.grid.set_ligature_breaks(vec![(0, 3), (0, 3)]);
        let text = "a -> b =>";
        let asked_frame = asked.frame_after(text);
        let apart_frame = apart.frame_after(text);
        let whole_frame = whole.frame_after(text);
        assert_eq!(drawn(&asked_frame, 0, 0..6), drawn(&apart_frame, 0, 0..6));
        assert_eq!(drawn(&asked_frame, 0, 7..9), drawn(&whole_frame, 0, 7..9));
        // With no cells, everything is whole again, and only that row was drawn.
        asked.grid.reset_stats();
        asked.grid.set_ligature_breaks(Vec::new());
        let again = asked.frame();
        assert_eq!(again.pixels, whole_frame.pixels);
        assert_eq!(asked.grid.stats().rows_rebuilt, 1);
    }

    #[test]
    fn without_ligatures_breaking_changes_nothing() {
        let mut plain = harness!(4, 24);
        let mut breaking = harness!(4, 24);
        breaking.grid.set_break_at_cursor(true);
        breaking.grid.set_ligature_breaks(vec![(0, 3)]);
        assert_eq!(
            plain.frame_after("a -> b =>\x1b[1;4H").pixels,
            breaking.frame_after("a -> b =>\x1b[1;4H").pixels
        );
    }

    // --- links (H11.2) ---

    #[test]
    fn the_link_under_the_pointer_is_underlined_and_only_its_rows_are_rebuilt() {
        let mut harness = harness!(4, 20);
        harness.feed("x\r\nsee https://a.io\r\ny");
        let plain = harness.frame();
        let mut written = harness!(4, 20);
        let underlined = written.frame_after("x\r\nsee \x1b[4mhttps://a.io\x1b[0m\r\ny");
        harness.grid.set_link_hover(&[(1, 4, 15)]);
        harness.grid.reset_stats();
        let hovered = harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 1);
        for col in 4..=15 {
            assert_eq!(hovered.cell(1, col), underlined.cell(1, col), "col {col}");
        }
        harness.grid.set_link_hover(&[]);
        assert_eq!(harness.frame().pixels, plain.pixels);
    }

    // --- text being composed (H11.5) ---

    fn preedit(text: &str, cursor: usize) -> Option<Preedit> {
        Some(Preedit {
            text: text.to_owned(),
            cursor,
        })
    }

    #[test]
    fn the_text_being_composed_shows_underlined_at_the_cursor_and_goes_away() {
        let mut harness = harness!(4, 12);
        let plain = harness.frame_after("Hi");
        // The same text written underlined, for what the composition looks like.
        let mut written = harness!(4, 12);
        let underlined = written.frame_after("Hi\x1b[4m´\x1b[0m");
        harness.grid.set_preedit(preedit("´", 1));
        harness.grid.reset_stats();
        let composing = harness.frame();
        assert_eq!(composing.cell(0, 2), underlined.cell(0, 2));
        assert!(
            all_equal(&composing.cell(0, 3), CURSOR),
            "the cursor after it"
        );
        assert_eq!(
            harness.grid.stats().rows_rebuilt,
            1,
            "only the row of the cursor"
        );
        assert_eq!(
            harness.terminal.cursor(),
            (0, 2),
            "the terminal is not touched"
        );
        harness.grid.set_preedit(None);
        assert_eq!(harness.frame().pixels, plain.pixels);
    }

    #[test]
    fn the_cursor_goes_where_the_input_method_puts_it() {
        let mut harness = harness!(4, 12);
        harness.feed("ab");
        harness.grid.set_preedit(preedit("xyz", 1));
        let frame = harness.frame();
        // On `y`, which the block shows inverted.
        assert!(count(&frame.cell(0, 3), CURSOR) > 0);
        assert!(count(&frame.cell(0, 2), CURSOR) == 0);
        assert!(count(&frame.cell(0, 5), CURSOR) == 0);
    }

    #[test]
    fn a_composition_is_laid_out_in_cells_and_cut_at_the_end_of_the_row() {
        let cells = |text: &str, cursor: usize, col: usize| {
            PreeditCells::new(
                &Preedit {
                    text: text.to_owned(),
                    cursor,
                },
                (1, col),
                12,
            )
        };
        let wide = cells("日本", 2, 0).unwrap();
        assert_eq!(wide.cells.len(), 4);
        assert_eq!(wide.cells[0].flags, Cell::WIDE);
        assert_eq!(wide.cells[1].flags, Cell::SPACER);
        assert_eq!(wide.cursor, 4);
        // At column 9 only `日` fits; the cursor stays in the row.
        let cut = cells("日本", 2, 9).unwrap();
        assert_eq!(cut.cells.len(), 2);
        assert_eq!(cut.cursor, 2);
        assert_eq!(cells("日", 1, 11), None, "nothing fits");
        assert_eq!(cells("", 0, 0), None);
        assert_eq!(cells("ab", 0, 0).unwrap().cursor, 0);
    }

    // --- search (H11.1) ---

    const MATCH: Rgb = Rgb::from_hex(0xe0af68);
    const CURRENT: Rgb = Rgb::from_hex(0xff9e64);

    #[test]
    fn matches_take_their_background_and_the_text_the_terminal_background() {
        let mut harness = harness!(4, 20);
        let plain = harness.frame_after("ab cd ab");
        harness.terminal.search("ab");
        let found = harness.frame();
        // The last one is the current.
        for col in [6, 7] {
            assert!(count(&found.cell(0, col), CURRENT) > 0, "col {col}");
        }
        for col in [0, 1] {
            let cell = found.cell(0, col);
            assert!(count(&cell, MATCH) > cell.len() / 2, "col {col}");
            assert!(
                count(&cell, FOREGROUND) == 0,
                "the text is not in its color"
            );
        }
        assert_eq!(found.cell(0, 3), plain.cell(0, 3));
        harness.terminal.search_end(false);
        assert_eq!(harness.frame().pixels, plain.pixels);
    }

    #[test]
    fn a_match_goes_over_the_selection() {
        let mut harness = harness!(4, 20);
        harness.feed("ab cd");
        harness.select(SelectionKind::Line, (0, 0), (0, 0));
        harness.terminal.search("ab");
        let frame = harness.frame();
        assert!(count(&frame.cell(0, 0), CURRENT) > 0);
        assert!(all_equal(&frame.cell(0, 10), SELECTION));
    }

    #[test]
    fn moving_to_another_match_draws_again_only_their_rows() {
        let mut harness = harness!(6, 20);
        harness.feed("ab\r\nx\r\nab\r\ny");
        harness.terminal.search("ab");
        harness.frame();
        harness.grid.reset_stats();
        harness.terminal.search_step(true);
        harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 2, "rows 0 and 2");
        harness.grid.reset_stats();
        harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
    }

    // --- selection (H6.2) ---

    use bamboo_term::SelectionKind;

    impl Harness {
        /// Selects from `(row, col)` to `(row, col)` of the view.
        fn select(&mut self, kind: SelectionKind, from: (usize, usize), to: (usize, usize)) {
            self.terminal.select_start(kind, from.0, from.1);
            self.terminal.select_update(to.0, to.1);
        }
    }

    #[test]
    fn selected_cells_take_the_selection_background_and_keep_their_text_color() {
        let mut harness = harness!(4, 20);
        let plain = harness.frame_after("hello world");
        harness.select(SelectionKind::Simple, (0, 2), (0, 6));
        let marked = harness.frame();
        for col in 2..=6 {
            let cell = marked.cell(0, col);
            assert!(count(&cell, SELECTION) > cell.len() / 2, "col {col}");
            // A letter still has the text color, over the other background; col 5 is
            // a space.
            if col != 5 {
                assert!(count(&cell, FOREGROUND) > 0, "col {col}");
            }
        }
        for col in [0, 1, 7, 8] {
            assert_eq!(marked.cell(0, col), plain.cell(0, col), "col {col}");
        }
        assert_eq!(marked.cell(1, 3), plain.cell(1, 3));
    }

    #[test]
    fn an_empty_cell_inside_the_selection_is_painted_too() {
        let mut harness = harness!(4, 20);
        harness.feed("ab");
        harness.select(SelectionKind::Line, (0, 0), (1, 0));
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(0, 15), SELECTION));
        assert!(all_equal(&frame.cell(1, 0), SELECTION));
        assert!(all_equal(&frame.cell(2, 0), BACKGROUND));
    }

    #[test]
    fn clearing_the_selection_draws_the_screen_as_it_was() {
        let mut harness = harness!(4, 20);
        let plain = harness.frame_after("hello world\r\nsecond");
        harness.select(SelectionKind::Line, (0, 0), (1, 0));
        assert_ne!(harness.frame().pixels, plain.pixels);
        harness.terminal.select_clear();
        assert_eq!(harness.frame().pixels, plain.pixels);
    }

    #[test]
    fn changing_the_selection_draws_again_only_the_rows_whose_range_changed() {
        let mut harness = harness!(6, 20);
        harness.feed("a\r\nb\r\nc\r\nd");
        harness.frame();
        harness.grid.reset_stats();
        harness.select(SelectionKind::Simple, (1, 0), (2, 3));
        harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 2, "rows 1 and 2");
        // Growing it to row 3 draws row 2 (its end moved) and row 3.
        harness.grid.reset_stats();
        harness.terminal.select_update(3, 3);
        harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 2);
        // Nothing changed: nothing is drawn.
        harness.grid.reset_stats();
        harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
        harness.grid.reset_stats();
        harness.terminal.select_clear();
        harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 3, "rows 1 to 3");
    }

    #[test]
    fn a_selection_does_not_rebuild_the_atlas_or_add_a_draw() {
        let mut harness = harness!(4, 20);
        harness.feed("hello");
        harness.frame();
        let before = harness.grid.atlas_rebuilds;
        harness.select(SelectionKind::Line, (0, 0), (0, 0));
        harness.frame();
        assert_eq!(harness.grid.atlas_rebuilds, before);
    }

    #[test]
    fn a_new_selection_color_repaints_the_selected_cells() {
        let mut harness = harness!(4, 20);
        harness.feed("hello");
        harness.select(SelectionKind::Line, (0, 0), (0, 0));
        let first = harness.frame();
        assert!(all_equal(&first.cell(0, 10), SELECTION));
        let other = Rgb::from_hex(0x884400);
        harness.grid.set_selection_color(other);
        let second = harness.frame();
        assert!(all_equal(&second.cell(0, 10), other));
        assert!(all_equal(&second.cell(1, 10), BACKGROUND));
    }

    #[test]
    fn the_selection_follows_the_view_into_the_history_and_the_cursor_stays_hidden() {
        let mut harness = harness!(4, 20);
        for n in 0..10 {
            harness.feed(&format!("line {n}\r\n"));
        }
        harness.terminal.scroll_up(3);
        harness.select(SelectionKind::Line, (1, 0), (1, 0));
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(1, 15), SELECTION));
        assert!(all_equal(&frame.cell(0, 15), BACKGROUND));
        // Back at the bottom the selected row is not on the screen.
        harness.terminal.scroll_to_bottom();
        let live = harness.frame();
        for row in 0..4 {
            assert!(all_equal(&live.cell(row, 15), BACKGROUND), "row {row}");
        }
    }

    /// The cells of the frame between `cols` of `row`, for comparing two frames.
    fn span(frame: &Frame, row: usize, cols: std::ops::Range<usize>) -> Vec<Vec<Pixel>> {
        cols.map(|col| frame.cell(row, col)).collect()
    }

    #[test]
    fn an_edge_inside_a_ligature_draws_it_apart_and_other_edges_leave_it_whole() {
        let text = "a -> b";
        let (Some(mut crossing), Some(mut apart)) =
            (ligature_harness(4, 24), ligature_harness(4, 24))
        else {
            return;
        };
        let (Some(mut before), Some(mut whole), Some(mut inside)) = (
            ligature_harness(4, 24),
            ligature_harness(4, 24),
            ligature_harness(4, 24),
        ) else {
            return;
        };
        apart.grid.set_font_features(&LIGATURES_OFF);
        let whole_frame = whole.frame_after(text);

        // Cells 0 to 2 are selected: the edge falls between `-` and `>`.
        crossing.feed(text);
        crossing.select(SelectionKind::Simple, (0, 0), (0, 2));
        apart.feed(text);
        apart.select(SelectionKind::Simple, (0, 0), (0, 2));
        assert_eq!(crossing.frame().pixels, apart.frame().pixels);

        // Cells 0 and 1 are selected: the edge is before the ligature, which is whole.
        before.feed(text);
        before.select(SelectionKind::Simple, (0, 0), (0, 1));
        let before_frame = before.frame();
        assert_eq!(span(&before_frame, 0, 2..4), span(&whole_frame, 0, 2..4));

        // The whole ligature is selected: it stays one glyph, over the new background.
        inside.feed(text);
        inside.select(SelectionKind::Simple, (0, 2), (0, 3));
        let inside_frame = inside.frame();
        let mut other = ligature_harness(4, 24).unwrap();
        other.grid.set_font_features(&LIGATURES_OFF);
        other.feed(text);
        other.select(SelectionKind::Simple, (0, 2), (0, 3));
        assert_ne!(
            span(&inside_frame, 0, 2..4),
            span(&other.frame(), 0, 2..4),
            "still a ligature"
        );
    }

    #[test]
    fn the_ligature_comes_back_when_the_selection_goes() {
        let Some(mut harness) = ligature_harness(4, 24) else {
            return;
        };
        let whole = harness.frame_after("a -> b");
        harness.select(SelectionKind::Simple, (0, 0), (0, 2));
        assert_ne!(harness.frame().pixels, whole.pixels);
        harness.terminal.select_clear();
        assert_eq!(harness.frame().pixels, whole.pixels);
    }

    // --- wide characters (H5.3) ---

    /// A harness whose font has CJK glyphs (Arial Unicode, from the system), or `None`
    /// (the test is skipped) when it is missing or there is no GPU.
    fn cjk_harness(rows: usize, cols: usize) -> Option<Harness> {
        let font = Font::load_file(
            std::path::Path::new("/Library/Fonts/Arial Unicode.ttf"),
            14.0,
            SCALE,
        )?;
        let harness = Harness::with_font(rows, cols, font);
        if harness.is_none() {
            eprintln!("skipping: no GPU adapter");
        }
        harness
    }

    /// A pixel of a cell, `(x, y)` from its top-left corner.
    fn at_cell(frame: &Frame, row: usize, col: usize, (x, y): (u32, u32)) -> Pixel {
        frame.at(
            frame.padding.0 + col as u32 * frame.metrics.width + x,
            frame.padding.1 + row as u32 * frame.metrics.height + y,
        )
    }

    #[test]
    fn a_wide_character_is_drawn_across_its_two_cells() {
        let Some(mut harness) = cjk_harness(4, 20) else {
            return;
        };
        let frame = harness.frame_after("\x1b[?25l漢");
        for col in [0, 1] {
            assert!(count(&frame.cell(0, col), FOREGROUND) > 0, "column {col}");
        }
        assert!(all_equal(&frame.cell(0, 2), BACKGROUND));
    }

    #[test]
    fn menlo_draws_what_it_lacks_with_the_font_the_system_gives() {
        let mut harness = harness!(4, 20);
        let frame = harness.frame_after("\x1b[?25l漢한x");
        for col in 0..4 {
            assert!(count(&frame.cell(0, col), FOREGROUND) > 0, "column {col}");
        }
        assert!(count(&frame.cell(0, 4), FOREGROUND) > 0, "x");
        assert!(all_equal(&frame.cell(0, 5), BACKGROUND));
    }

    #[test]
    fn a_character_of_the_system_font_keeps_its_cell_when_the_rows_around_change() {
        let mut harness = harness!(4, 20);
        let first = harness.frame_after("\x1b[?25l漢");
        let _ = harness.frame_after("\x1b[2;1Hxyz");
        let again = harness.frame_after("\x1b[1;1H漢");
        assert_eq!(first.cell(0, 0), again.cell(0, 0));
        assert_eq!(first.cell(0, 1), again.cell(0, 1));
    }

    // Emoji in color (H5.3, phase C).

    /// How many different tones, coarsely, the pixels that are not the background have.
    fn tones(pixels: &[Pixel]) -> usize {
        pixels
            .iter()
            .filter(|px| **px != pixel(BACKGROUND))
            .map(|px| [px[0] / 32, px[1] / 32, px[2] / 32])
            .collect::<std::collections::HashSet<_>>()
            .len()
    }

    fn pair(frame: &Frame, row: usize, col: usize) -> Vec<Pixel> {
        let mut pixels = frame.cell(row, col);
        pixels.extend(frame.cell(row, col + 1));
        pixels
    }

    #[test]
    fn an_emoji_is_drawn_in_color_across_its_two_cells() {
        let mut harness = harness!(4, 20);
        let frame = harness.frame_after("\x1b[?25l\u{1F600}");
        for col in [0, 1] {
            let pixels = frame.cell(0, col);
            assert!(
                pixels.iter().any(|px| *px != pixel(BACKGROUND)),
                "column {col}"
            );
        }
        assert!(all_equal(&frame.cell(0, 2), BACKGROUND));
        let both = pair(&frame, 0, 0);
        assert!(tones(&both) > 3, "{} tones", tones(&both));
        assert_eq!(count(&both, FOREGROUND), 0, "not the color of the text");
    }

    #[test]
    fn the_color_of_the_text_does_not_change_an_emoji() {
        let mut plain = harness!(4, 20);
        let mut red = harness!(4, 20);
        let plain = plain.frame_after("\x1b[?25l\u{1F600}");
        let red = red.frame_after("\x1b[?25l\x1b[31m\u{1F600}");
        assert!(pair(&plain, 0, 0) == pair(&red, 0, 0));
    }

    #[test]
    fn an_emoji_goes_over_the_background_of_its_cells() {
        let mut with = harness!(4, 20);
        let mut without = harness!(4, 20);
        let with = with.frame_after("\x1b[?25l\x1b[44m\u{1F600}");
        let without = without.frame_after("\x1b[?25l\x1b[44m  ");
        // The corners of the pair are not covered by the picture.
        assert!(with.cell(0, 0)[0] == without.cell(0, 0)[0]);
        assert_ne!(with.cell(0, 0)[0], pixel(BACKGROUND));
        assert!(pair(&with, 0, 0) != pair(&without, 0, 0));
    }

    #[test]
    fn hidden_text_draws_no_emoji() {
        let mut harness = harness!(4, 20);
        let frame = harness.frame_after("\x1b[?25l\x1b[8m\u{1F600}");
        assert!(all_equal(&frame.cell(0, 0), BACKGROUND));
        assert!(all_equal(&frame.cell(0, 1), BACKGROUND));
    }

    #[test]
    fn the_color_atlas_exists_only_once_an_emoji_needs_it() {
        let mut harness = harness!(4, 20);
        let _ = harness.frame_after("\x1b[?25lhello \u{6f22}\u{5b57}");
        assert!(!harness.grid.color_atlas.is_created(), "no emoji, no atlas");
        assert_eq!(harness.grid.color_atlas.uploads(), 0);
        let _ = harness.frame_after("\x1b[2;1H\u{1F600}");
        assert!(harness.grid.color_atlas.is_created());
        assert_eq!(harness.grid.color_atlas.uploads(), 2, "one slot per half");
        // The same emoji again reuses the slots.
        let _ = harness.frame_after("\x1b[3;1H\u{1F600}\u{1F600}");
        assert_eq!(harness.grid.color_atlas.uploads(), 2);
        assert_eq!(harness.grid.color_atlas.slot_count(), 2);
    }

    #[test]
    fn an_emoji_next_to_text_leaves_the_text_alone() {
        let mut harness = harness!(4, 20);
        let mut alone = harness!(4, 20);
        let frame = harness.frame_after("\x1b[?25lab\u{1F600}cd");
        let alone = alone.frame_after("\x1b[?25lab    cd");
        for (col, reference) in [(0, 0), (1, 1), (4, 6), (5, 7)] {
            assert!(
                frame.cell(0, col) == alone.cell(0, reference),
                "column {col}"
            );
        }
    }

    #[test]
    fn changing_the_features_draws_the_emoji_again_the_same() {
        let mut harness = harness!(4, 20);
        let before = harness.frame_after("\x1b[?25l\u{1F600}");
        harness.grid.set_font_features(&[]);
        assert_eq!(harness.grid.color_atlas.slot_count(), 0, "forgotten");
        let after = harness.frame();
        assert!(pair(&before, 0, 0) == pair(&after, 0, 0));
        assert_eq!(harness.grid.color_atlas.slot_count(), 2);
    }

    #[test]
    fn a_new_font_goes_back_to_the_small_texture_until_an_emoji_comes() {
        let mut harness = harness!(4, 20);
        let _ = harness.frame_after("\x1b[?25l\u{1F600}");
        assert!(harness.grid.color_atlas.is_created());
        let font = Font::load(14.0, SCALE).unwrap();
        harness.grid.set_font(&harness.device, &harness.queue, font);
        assert!(!harness.grid.color_atlas.is_created());
        let frame = harness.frame();
        assert!(
            harness.grid.color_atlas.is_created(),
            "the emoji is still there"
        );
        assert!(tones(&pair(&frame, 0, 0)) > 3);
    }

    #[test]
    fn a_full_color_atlas_starts_over_without_losing_the_screen() {
        let mut harness = harness!(4, 40);
        let capacity = harness.grid.atlas.layout().capacity() as usize;
        let mut last = None;
        // More different emoji than the atlas has slots, over several screens.
        let emoji: Vec<char> = ('\u{1F900}'..='\u{1F9FF}').collect();
        for screen in emoji.chunks(80) {
            let text: String = screen.iter().collect();
            last = Some(harness.frame_after(&format!("\x1b[?25l\x1b[H{text}")));
        }
        assert!(emoji.len() * 2 > capacity, "the test must fill the atlas");
        let last = last.unwrap();
        assert!(tones(&pair(&last, 0, 0)) > 1 || tones(&pair(&last, 0, 2)) > 1);
    }

    #[test]
    fn what_follows_a_wide_character_is_drawn_two_cells_later() {
        let Some(mut alone) = cjk_harness(4, 20) else {
            return;
        };
        let Some(mut after) = cjk_harness(4, 20) else {
            return;
        };
        let alone = alone.frame_after("x");
        let after = after.frame_after("漢x");
        assert_eq!(alone.cell(0, 0), after.cell(0, 2));
    }

    #[test]
    fn both_halves_keep_the_background_of_the_character() {
        let Some(mut harness) = cjk_harness(4, 20) else {
            return;
        };
        let red = palette::resolve(
            bamboo_term::Color::Indexed(1),
            BACKGROUND,
            &Palette::standard(),
        );
        let frame = harness.frame_after("\x1b[41m漢\x1b[0m");
        for col in [0, 1] {
            assert!(count(&frame.cell(0, col), red) > 0, "column {col}");
        }
    }

    #[test]
    fn a_wide_character_updated_in_pieces_matches_a_fresh_screen() {
        let Some(mut pieces) = cjk_harness(4, 20) else {
            return;
        };
        let Some(mut fresh) = cjk_harness(4, 20) else {
            return;
        };
        let _ = pieces.frame_after("漢字");
        let _ = pieces.frame_after("\x1b[1;2Hx");
        let _ = pieces.frame_after("\x1b[1;3H本");
        let _ = pieces.frame_after("\x1b[1;5H");
        let expected = fresh
            .frame_after("\x1b[1;3H本\x1b[1;1H  \x1b[1;2Hx\x1b[1;5H")
            .pixels;
        assert_eq!(pieces.frame().pixels, expected);
    }

    #[test]
    fn the_cursor_covers_both_halves_whichever_one_it_is_on() {
        let Some(mut on_left) = cjk_harness(4, 20) else {
            return;
        };
        let Some(mut on_right) = cjk_harness(4, 20) else {
            return;
        };
        let left = on_left.frame_after("\x1b[2 q漢字\x1b[1;1H");
        let right = on_right.frame_after("\x1b[2 q漢字\x1b[1;2H");
        for col in [0, 1] {
            assert!(count(&left.cell(0, col), CURSOR) > 0, "column {col}");
        }
        // The two cells after it are not under the cursor.
        assert_eq!(count(&left.cell(0, 2), CURSOR), 0);
        assert_eq!(left.pixels, right.pixels);
    }

    #[test]
    fn a_wide_underline_cursor_runs_under_both_cells_and_a_bar_marks_the_left_edge() {
        let Some(mut underline) = cjk_harness(4, 20) else {
            return;
        };
        let Some(mut bar) = cjk_harness(4, 20) else {
            return;
        };
        let underline = underline.frame_after("\x1b[4 q漢\x1b[1;1H");
        let height = underline.metrics.height;
        for col in [0, 1] {
            let bottom = at_cell(
                &underline,
                0,
                col,
                (underline.metrics.width / 2, height - 1),
            );
            assert_eq!(bottom, pixel(CURSOR), "column {col}");
        }
        let bar = bar.frame_after("\x1b[6 q漢\x1b[1;1H");
        assert_eq!(at_cell(&bar, 0, 0, (0, height / 2)), pixel(CURSOR));
        assert_eq!(
            count(&bar.cell(0, 1), CURSOR),
            0,
            "the bar is not on the right half"
        );
    }

    #[test]
    fn a_hollow_cursor_is_one_outline_around_the_pair() {
        let Some(mut harness) = cjk_harness(4, 20) else {
            return;
        };
        harness.grid.set_focused(false);
        let frame = harness.frame_after("\x1b[2 q漢\x1b[1;1H");
        let (width, height) = (frame.metrics.width, frame.metrics.height);
        let middle = height / 2;
        let outline = pixel(CURSOR);
        // The outer edges are there...
        assert_eq!(at_cell(&frame, 0, 0, (0, middle)), outline);
        assert_eq!(at_cell(&frame, 0, 1, (width - 1, middle)), outline);
        // ...and the edges between the halves are not.
        assert_ne!(at_cell(&frame, 0, 0, (width - 1, middle)), outline);
        assert_ne!(at_cell(&frame, 0, 1, (0, middle)), outline);
        // The top and the bottom run across both.
        for col in [0, 1] {
            assert_eq!(at_cell(&frame, 0, col, (width / 2, 0)), outline);
            assert_eq!(at_cell(&frame, 0, col, (width / 2, height - 1)), outline);
        }
    }

    #[test]
    fn a_level_asks_for_a_frame_only_when_the_drawn_step_changes() {
        let mut harness = harness!(4, 20);
        // Starts at full size: 16 of 16 steps.
        assert!(!harness.grid.set_cursor_level(0.99), "still step 16");
        assert!(harness.grid.set_cursor_level(0.5), "step 8");
        assert!(!harness.grid.set_cursor_level(0.51), "still step 8");
        assert!(harness.grid.set_cursor_level(0.0), "hidden");
        assert!(harness.grid.set_cursor_level(1.0), "full again");
    }

    #[test]
    fn a_wide_cursor_blinks_without_shrinking() {
        let Some(mut harness) = cjk_harness(4, 20) else {
            return;
        };
        harness.grid.set_blink_style(BlinkStyle::Expand);
        let full = harness.frame_after("\x1b[1 q漢\x1b[1;1H");
        assert!(!harness.grid.pane.cursor_key.unwrap().animated);
        // Halfway through a transition it is still full size; only off is off.
        harness.grid.set_cursor_level(0.5);
        assert_eq!(harness.frame().pixels, full.pixels);
        harness.grid.set_cursor_level(0.0);
        assert_eq!(count(&harness.frame().cell(0, 0), CURSOR), 0);
    }

    #[test]
    fn a_narrow_cursor_still_animates_and_moving_onto_a_wide_one_stops_it() {
        let Some(mut harness) = cjk_harness(4, 20) else {
            return;
        };
        harness.grid.set_blink_style(BlinkStyle::Expand);
        let _ = harness.frame_after("a漢\x1b[1;1H");
        assert!(harness.grid.pane.cursor_key.unwrap().animated);
        let _ = harness.frame_after("\x1b[1;2H");
        assert!(!harness.grid.pane.cursor_key.unwrap().animated);
        assert!(harness.grid.pane.cursor_key.unwrap().wide);
    }

    #[test]
    fn without_wide_characters_the_cursor_is_as_before() {
        let mut harness = harness!(4, 20);
        let _ = harness.frame_after("abc\x1b[1;2H");
        let key = harness.grid.pane.cursor_key.unwrap();
        assert!(!key.wide);
        assert_eq!(harness.grid.pane.cursor_instances, 1);
    }

    fn all_equal(cell: &[Pixel], color: Rgb) -> bool {
        cell.iter().all(|&candidate| candidate == pixel(color))
    }

    #[test]
    fn empty_cells_show_the_background() {
        let mut harness = harness!(4, 12);
        let frame = harness.frame();
        assert_eq!(frame.at(0, 0), pixel(BACKGROUND), "padding");
        assert!(all_equal(&frame.cell(2, 5), BACKGROUND));
    }

    #[test]
    fn text_is_drawn_with_the_foreground_color() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        let frame = harness.frame();
        snapshot("text", &frame);

        let glyph = frame.cell(0, 0);
        assert!(!all_equal(&glyph, BACKGROUND), "the H has ink");
        // A stem is wide enough to be fully covered somewhere.
        assert!(
            glyph.contains(&pixel(FOREGROUND)),
            "some pixel has full coverage"
        );
        // Everything else on the row stays untouched.
        assert!(all_equal(&frame.cell(0, 5), BACKGROUND));
        assert!(all_equal(&frame.cell(1, 0), BACKGROUND));
    }

    #[test]
    fn the_cursor_is_a_solid_block_after_the_text() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(0, 2), CURSOR), "block at (0, 2)");
        assert!(all_equal(&frame.cell(0, 3), BACKGROUND));
        assert!(all_equal(&frame.cell(1, 2), BACKGROUND));
    }

    #[test]
    fn the_cursor_over_a_glyph_swaps_the_colors() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\x1b[D");
        let frame = harness.frame();
        snapshot("cursor-over-glyph", &frame);
        let cell = frame.cell(0, 1);
        assert!(cell.contains(&pixel(CURSOR)), "block background");
        assert!(
            cell.contains(&pixel(BACKGROUND)),
            "glyph drawn in the background color"
        );
        assert!(!cell.contains(&pixel(FOREGROUND)));
    }

    #[test]
    fn a_hidden_cursor_draws_nothing() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\x1b[?25l");
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(0, 2), BACKGROUND));
    }

    #[test]
    fn the_cursor_follows_the_text_to_the_next_line() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\r\nyo");
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(1, 2), CURSOR));
        assert!(
            all_equal(&frame.cell(0, 2), BACKGROUND),
            "old position cleared"
        );
    }

    #[test]
    fn partial_updates_match_a_full_redraw() {
        let mut incremental = harness!(4, 12);
        incremental.feed("ab");
        let _ = incremental.frame();
        incremental.feed("cd\r\nef\x1b[1;2H\x08x");
        let updated = incremental.frame();

        let mut fresh = harness!(4, 12);
        fresh.feed("ab");
        fresh.feed("cd\r\nef\x1b[1;2H\x08x");
        let full = fresh.frame();
        assert_eq!(updated.pixels, full.pixels);
    }

    #[test]
    fn growing_the_grid_matches_a_fresh_grid_of_that_size() {
        let mut resized = harness!(4, 12);
        resized.feed("ab\r\ncd");
        let _ = resized.frame();
        resized.resize_grid(6, 20);
        let after = resized.frame();

        let mut fresh = harness!(6, 20);
        fresh.feed("ab\r\ncd");
        let reference = fresh.frame();
        assert_eq!(after.width, reference.width);
        assert_eq!(after.pixels, reference.pixels);
    }

    #[test]
    fn shrinking_the_grid_matches_a_fresh_grid_of_that_size() {
        let mut resized = harness!(6, 20);
        resized.feed("one\r\ntwo\r\nthree");
        let _ = resized.frame();
        resized.resize_grid(3, 8);
        let after = resized.frame();
        snapshot("shrunk", &after);

        let mut fresh = harness!(3, 8);
        fresh.feed("one\r\ntwo\r\nthree");
        let reference = fresh.frame();
        assert_eq!(after.pixels, reference.pixels);
    }

    #[test]
    fn drawing_keeps_working_after_a_resize() {
        let mut harness = harness!(4, 12);
        harness.feed("x");
        let _ = harness.frame();
        harness.resize_grid(2, 5);
        let _ = harness.frame();
        harness.feed("\r\nHi");
        let frame = harness.frame();
        assert!(!all_equal(&frame.cell(1, 0), BACKGROUND), "H is drawn");
        assert!(
            all_equal(&frame.cell(1, 2), CURSOR),
            "cursor after the text"
        );
        assert!(all_equal(&frame.cell(0, 4), BACKGROUND));
    }

    #[test]
    fn erasing_text_clears_its_pixels() {
        let mut harness = harness!(4, 12);
        harness.feed("Hello");
        let _ = harness.frame();
        harness.feed("\x1b[2K\r");
        let frame = harness.frame();
        assert!(
            all_equal(&frame.cell(0, 0), CURSOR),
            "cursor back at the start"
        );
        assert!((1..5).all(|col| all_equal(&frame.cell(0, col), BACKGROUND)));
    }

    #[test]
    fn a_prompt_like_screen_renders() {
        let mut harness = harness!(24, 80);
        harness.feed(
            "~/dev/Bamboo main* % ls\r\nCargo.toml  README.md  crates  docs\r\n~/dev/Bamboo main* % ",
        );
        snapshot("prompt", &harness.frame());
    }

    #[test]
    fn an_atlas_overflow_resets_it_and_keeps_drawing_correct_glyphs() {
        let mut harness = harness!(24, 80);
        // Characters with a glyph of their own each (the atlas is keyed by glyph, and the
        // ones the font lacks share `.notdef`), against an atlas with 450 slots.
        let mut font = Font::load(14.0, SCALE).unwrap();
        let mut seen = std::collections::HashSet::new();
        let text: String = ('\u{0100}'..'\u{3000}')
            .filter(|ch| {
                let mut cells = Vec::new();
                font.shape(
                    &[*ch],
                    FaceStyle::REGULAR,
                    ShapeHints::default(),
                    &mut cells,
                );
                !cells[0].is_blank() && seen.insert(cells[0])
            })
            .take(24 * 80 - 1)
            .collect();
        assert!(text.chars().count() > 600, "{}", text.chars().count());
        harness.feed(&text);
        let frame = harness.frame();
        snapshot("atlas-overflow", &frame);

        // After the reset, the first glyphs are the right ones: same pixels as a screen
        // that never overflowed.
        let mut reference = harness!(24, 80);
        reference.feed("\u{0100}\u{0101}\u{0102}");
        let expected = reference.frame();
        for col in 0..3 {
            assert_eq!(frame.cell(0, col), expected.cell(0, col), "column {col}");
            assert!(!all_equal(&frame.cell(0, col), BACKGROUND));
        }
        // The glyphs that no longer fit degrade to blank cells instead of failing.
        assert!(all_equal(&frame.cell(23, 78), BACKGROUND));
    }

    // --- panes (H13.1: R11, R14, R16) ---

    /// Splits the harness grid of `rows` × `2 * half` into two panes side by side, 1 on
    /// the left and 2 on the right, with `focused` typed into. The harness terminal is
    /// the focused one; the other is returned.
    fn two_panes(harness: &mut Harness, rows: usize, half: usize, focused: u64) -> Terminal {
        let (x, y) = harness.grid.grid_origin();
        let x = x - harness.grid.sidebar_width();
        let left = PaneLayout {
            id: 1,
            origin: (x, y),
            rows,
            cols: half,
        };
        let right = PaneLayout {
            id: 2,
            origin: (x + half as u32 * harness.metrics.width, y),
            rows,
            cols: half,
        };
        harness.terminal.resize(rows, half);
        harness
            .grid
            .set_panes(&harness.device, &harness.queue, &[left, right], focused);
        Terminal::new(rows, half)
    }

    #[test]
    fn each_pane_draws_its_own_terminal_in_its_place() {
        let mut harness = harness!(4, 20);
        let mut other = two_panes(&mut harness, 4, 10, 1);
        harness.feed("left");
        Processor::new().advance(&mut other, b"right");
        harness.grid.prepare_pane(&harness.queue, 2, &mut other);
        let frame = harness.frame();
        // `l` of the left pane at its first column, `r` of the right one at column 10.
        assert!(ink(&frame.cell(0, 0)) > 0);
        assert!(ink(&frame.cell(0, 10)) > 0);
        // Past the text of each, nothing.
        assert_eq!(ink(&frame.cell(1, 5)), 0);
        assert_eq!(ink(&frame.cell(0, 16)), 0);
        assert_eq!(harness.grid.pane.id, 1);
        assert_eq!(harness.grid.parked.len(), 1);
    }

    #[test]
    fn only_the_pane_with_the_focus_has_the_cursor_of_the_window() {
        let mut harness = harness!(4, 20);
        let mut other = two_panes(&mut harness, 4, 10, 2);
        harness.grid.prepare_pane(&harness.queue, 1, &mut other);
        harness.frame();
        assert_eq!(harness.grid.pane.id, 2);
        assert!(harness.grid.pane.cursor_key.unwrap().focused);
        let parked = &harness.grid.parked[0];
        assert_eq!(parked.id, 1);
        assert!(!parked.cursor_key.unwrap().focused);
    }

    #[test]
    fn moving_the_focus_keeps_each_pane_with_its_buffers() {
        let mut harness = harness!(4, 20);
        two_panes(&mut harness, 4, 10, 1);
        let (x, y) = harness.grid.grid_origin();
        let x = x - harness.grid.sidebar_width();
        let panes = [
            PaneLayout {
                id: 1,
                origin: (x, y),
                rows: 4,
                cols: 10,
            },
            PaneLayout {
                id: 2,
                origin: (x + 10 * harness.metrics.width, y),
                rows: 4,
                cols: 10,
            },
        ];
        harness
            .grid
            .set_panes(&harness.device, &harness.queue, &panes, 2);
        assert_eq!(harness.grid.pane.id, 2);
        assert!(harness.grid.pane.active);
        assert_eq!(harness.grid.parked[0].id, 1);
        assert!(!harness.grid.parked[0].active);
        let (x, y) = panes[1].origin;
        assert_eq!(
            harness.grid.grid_origin(),
            (x + harness.grid.sidebar_width(), y)
        );
        // Closing pane 1 lets its buffers go.
        harness
            .grid
            .set_panes(&harness.device, &harness.queue, &panes[1..], 2);
        assert!(harness.grid.parked.is_empty());
    }

    #[test]
    fn the_panes_of_a_tab_that_stops_showing_let_their_buffers_go() {
        let mut harness = harness!(4, 20);
        two_panes(&mut harness, 4, 10, 1);
        assert_eq!(harness.grid.parked.len(), 1);
        // Another tab, of three panes 3, 4 and 5: the views of 1 and 2 go (H13.3 R5).
        let (x, y) = harness.grid.grid_origin();
        let x = x - harness.grid.sidebar_width();
        let width = harness.metrics.width;
        let other: Vec<PaneLayout> = (0..3u32)
            .map(|n| PaneLayout {
                id: u64::from(n) + 3,
                origin: (x + n * 6 * width, y),
                rows: 4,
                cols: 6,
            })
            .collect();
        harness
            .grid
            .set_panes(&harness.device, &harness.queue, &other, 4);
        let mut ids: Vec<u64> = harness.grid.views_mut().map(|view| view.id).collect();
        ids.sort_unstable();
        assert_eq!(ids, [3, 4, 5]);
        // Back to a tab of one pane: only its view is left.
        let one = PaneLayout {
            id: 9,
            origin: (x, y),
            rows: 4,
            cols: 20,
        };
        harness
            .grid
            .set_panes(&harness.device, &harness.queue, &[one], 9);
        assert_eq!(harness.grid.pane.id, 9);
        assert!(harness.grid.parked.is_empty());
    }

    #[test]
    fn a_gliding_pane_draws_only_the_part_it_has_reached() {
        let mut harness = harness!(4, 20);
        let mut other = two_panes(&mut harness, 4, 10, 1);
        Processor::new().advance(&mut other, b"right");
        harness.grid.prepare_pane(&harness.queue, 2, &mut other);
        assert!(ink(&harness.frame().cell(0, 10)) > 0);
        // Pane 2 still has no width: nothing of it is drawn, pane 1 is drawn whole.
        let (x, y) = harness.grid.parked[0].origin.unwrap();
        harness
            .grid
            .set_pane_clips(&[(2, [x as f32, y as f32, 0.0, 100.0])]);
        harness.feed("left");
        let frame = harness.frame();
        assert_eq!(ink(&frame.cell(0, 10)), 0);
        assert!(ink(&frame.cell(0, 0)) > 0);
        // Without clips, all of it again.
        harness.grid.set_pane_clips(&[]);
        assert!(ink(&harness.frame().cell(0, 10)) > 0);
    }

    #[test]
    fn the_border_of_a_pane_is_drawn_around_it() {
        let mut harness = harness!(4, 20);
        let (width, height) = harness.size;
        let red = Rgb::from_hex(0xff0000);
        harness.grid.set_pane_frames(&[PaneFrame {
            rect: [0.0, 0.0, width as f32, height as f32],
            color: red,
            width: 2.0,
            radius: 8.0,
        }]);
        let frame = harness.frame();
        // On the line at the middle of the left edge; inside, the background.
        assert_eq!(frame.at(0, height / 2), pixel(red));
        assert_eq!(frame.at(width / 2, height / 2), pixel(BACKGROUND));
        // The rounded corner leaves its very corner out.
        assert_eq!(frame.at(0, 0), pixel(BACKGROUND));
    }

    // --- colors and styles ---

    fn count(cell: &[Pixel], color: Rgb) -> usize {
        cell.iter().filter(|&&p| p == pixel(color)).count()
    }

    fn ink(cell: &[Pixel]) -> usize {
        cell.iter().filter(|&&p| p != pixel(BACKGROUND)).count()
    }

    #[test]
    fn foreground_colors_come_from_the_palette() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[31mH\x1b[38;5;208mH\x1b[38;2;10;200;30mH");
        let frame = harness.frame();
        for (col, color) in [
            (0, palette::indexed(1)),
            (1, palette::indexed(208)),
            (2, Rgb::from_hex(0x0ac81e)),
        ] {
            let cell = frame.cell(0, col);
            assert!(cell.contains(&pixel(color)), "column {col}");
            assert!(!cell.contains(&pixel(FOREGROUND)), "column {col}");
        }
    }

    #[test]
    fn the_configured_palette_replaces_the_default_one() {
        let mut harness = harness!(4, 12);
        let mut colors = Palette::standard();
        let custom = Rgb::from_hex(0x123456);
        let mut table = [Rgb::from_hex(0); 256];
        for (index, entry) in table.iter_mut().enumerate() {
            *entry = colors.get(index as u8);
        }
        table[1] = custom;
        table[196] = Rgb::from_hex(0x654321);
        colors = Palette::new(table);
        harness.grid.settings.palette = colors;
        harness.feed("\x1b[41m \x1b[48;5;196m \x1b[44m \x1b[0m\x1b[31mH");
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(0, 0), custom), "SGR 41 uses entry 1");
        assert!(all_equal(&frame.cell(0, 1), Rgb::from_hex(0x654321)));
        assert!(
            all_equal(&frame.cell(0, 2), palette::indexed(4)),
            "an entry that was not changed keeps its color"
        );
        assert!(frame.cell(0, 3).contains(&pixel(custom)), "text in color 1");
        assert!(!frame.cell(0, 3).contains(&pixel(palette::indexed(1))));
    }

    fn other_palette(index: u8, color: Rgb) -> Palette {
        let standard = Palette::standard();
        let mut table = [Rgb::from_hex(0); 256];
        for (slot, entry) in table.iter_mut().enumerate() {
            *entry = standard.get(slot as u8);
        }
        table[usize::from(index)] = color;
        Palette::new(table)
    }

    #[test]
    fn new_colors_repaint_every_row_without_touching_the_atlas() {
        let mut harness = harness!(4, 12);
        harness.feed("H\x1b[41m \x1b[0m\x1b[31mH");
        let before = harness.frame();
        assert!(all_equal(&before.cell(2, 5), BACKGROUND));
        let rebuilds = harness.grid.atlas_rebuilds;
        let (background, foreground, cursor) = (
            Rgb::from_hex(0x102030),
            Rgb::from_hex(0xe0e0d0),
            Rgb::from_hex(0x00ff00),
        );
        let custom = Rgb::from_hex(0x123456);
        harness.grid.set_colors(
            &harness.queue,
            background,
            foreground,
            cursor,
            other_palette(1, custom),
        );
        harness.grid.reset_stats();
        let after = harness.frame();
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds, "the atlas stays");
        assert_eq!(harness.grid.stats().rows_rebuilt, 4, "every row is rebuilt");
        assert_eq!(harness.grid.background(), background);
        assert_eq!(after.at(0, 0), pixel(background), "the padding");
        assert!(all_equal(&after.cell(2, 5), background));
        assert!(after.cell(0, 0).contains(&pixel(foreground)), "text");
        assert!(
            all_equal(&after.cell(0, 1), custom),
            "SGR 41 uses the new entry"
        );
        assert!(after.cell(0, 2).contains(&pixel(custom)), "text in color 1");
    }

    #[test]
    fn a_new_cursor_color_reaches_the_cursor() {
        let mut harness = harness!(4, 12);
        let _ = harness.frame();
        let cursor = Rgb::from_hex(0x00ff00);
        harness.grid.set_colors(
            &harness.queue,
            BACKGROUND,
            FOREGROUND,
            cursor,
            Palette::standard(),
        );
        let frame = harness.frame();
        assert!(frame.cell(0, 0).contains(&pixel(cursor)));
        assert!(!frame.cell(0, 0).contains(&pixel(CURSOR)));
    }

    #[test]
    fn new_colors_keep_working_under_a_reversed_screen() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[?5h");
        let _ = harness.frame();
        let background = Rgb::from_hex(0x102030);
        harness.grid.set_colors(
            &harness.queue,
            background,
            FOREGROUND,
            CURSOR,
            Palette::standard(),
        );
        let frame = harness.frame();
        assert_eq!(harness.grid.background(), FOREGROUND);
        assert!(all_equal(&frame.cell(2, 5), FOREGROUND));
        harness.feed("\x1b[?5l");
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(2, 5), background));
    }

    #[test]
    fn new_padding_moves_the_grid_without_touching_the_atlas() {
        let mut harness = harness!(4, 12);
        let _ = harness.frame();
        let rebuilds = harness.grid.atlas_rebuilds;
        let before = harness.grid.padding();
        harness.grid.set_padding_pt(&harness.queue, (16.0, 12.0));
        let after = harness.grid.padding();
        assert_eq!(after, scaled_padding((16.0, 12.0), SCALE));
        assert!(after.0 > before.0 && after.1 > before.1);
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds);
        harness.grid.reset_stats();
        harness.padding = after;
        harness.size = grid_pixel_size(harness.metrics, 4, 12, after);
        harness
            .grid
            .set_surface_size(&harness.queue, harness.size.0, harness.size.1);
        harness.feed("H");
        let frame = harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 4);
        assert_eq!(frame.at(0, 0), pixel(BACKGROUND), "the padding");
        assert!(frame.cell(0, 0).contains(&pixel(FOREGROUND)), "text moved");
    }

    #[test]
    fn the_same_padding_or_font_size_does_nothing() {
        let mut harness = harness!(4, 12);
        let _ = harness.frame();
        let rebuilds = harness.grid.atlas_rebuilds;
        harness.grid.set_padding_pt(&harness.queue, (8.0, 6.0));
        harness
            .grid
            .set_font_size(&harness.device, &harness.queue, 14.0);
        harness.grid.reset_stats();
        let _ = harness.frame();
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds);
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
    }

    #[test]
    fn a_new_font_size_rebuilds_the_atlas_and_changes_the_cell() {
        let mut harness = harness!(4, 12);
        harness.feed("H");
        let _ = harness.frame();
        let rebuilds = harness.grid.atlas_rebuilds;
        let before = harness.grid.cell_metrics();
        harness
            .grid
            .set_font_size(&harness.device, &harness.queue, 20.0);
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds + 1);
        let after = harness.grid.cell_metrics();
        assert!(after.width > before.width && after.height > before.height);
        harness.metrics = after;
        harness.size = grid_pixel_size(after, 4, 12, harness.padding);
        harness
            .grid
            .set_surface_size(&harness.queue, harness.size.0, harness.size.1);
        harness.grid.reset_stats();
        let frame = harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 4);
        assert!(
            frame.cell(0, 0).contains(&pixel(FOREGROUND)),
            "the glyph is drawn again with the new font"
        );
    }

    #[test]
    fn a_new_scale_factor_still_rebuilds_the_atlas() {
        let mut harness = harness!(4, 12);
        let rebuilds = harness.grid.atlas_rebuilds;
        harness
            .grid
            .set_scale_factor(&harness.device, &harness.queue, SCALE + 1.0);
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds + 1);
        harness
            .grid
            .set_scale_factor(&harness.device, &harness.queue, SCALE + 1.0);
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds + 1, "same factor");
    }

    #[test]
    fn a_reversed_screen_swaps_the_default_colors_only() {
        let mut harness = harness!(4, 12);
        harness.feed("H\x1b[41m \x1b[0m\x1b[31mH\x1b[0m\x1b[7m \x1b[0m");
        let normal = harness.frame();
        assert!(normal.cell(0, 0).contains(&pixel(FOREGROUND)));
        harness.feed("\x1b[?5h");
        let frame = harness.frame();
        assert_eq!(harness.grid.background(), FOREGROUND);
        assert!(
            all_equal(&frame.cell(2, 0), FOREGROUND),
            "an empty cell takes the old text color as its background"
        );
        let text = frame.cell(0, 0);
        assert!(
            text.contains(&pixel(BACKGROUND)),
            "text in the old background color"
        );
        assert!(
            all_equal(&frame.cell(0, 1), palette::indexed(1)),
            "an explicit background is not swapped"
        );
        assert!(frame.cell(0, 2).contains(&pixel(palette::indexed(1))));
        assert!(
            all_equal(&frame.cell(0, 3), BACKGROUND),
            "inverse video on top of the reversed screen shows the old background"
        );
    }

    #[test]
    fn leaving_the_reversed_screen_brings_the_colors_back() {
        let mut harness = harness!(4, 12);
        harness.feed("H\x1b[?5h");
        let _ = harness.frame();
        harness.feed("\x1b[?5l");
        let frame = harness.frame();
        assert_eq!(harness.grid.background(), BACKGROUND);
        assert!(all_equal(&frame.cell(2, 0), BACKGROUND));
        assert!(frame.cell(0, 0).contains(&pixel(FOREGROUND)));
    }

    #[test]
    fn background_colors_fill_the_whole_cell() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[44m \x1b[48;5;196m \x1b[48;2;10;20;30m \x1b[0m ");
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(0, 0), palette::indexed(4)));
        assert!(all_equal(&frame.cell(0, 1), palette::indexed(196)));
        assert!(all_equal(&frame.cell(0, 2), Rgb::from_hex(0x0a141e)));
        assert!(all_equal(&frame.cell(0, 3), BACKGROUND));
    }

    #[test]
    fn inverse_swaps_the_cell_colors() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[7m \x1b[27mH");
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(0, 0), FOREGROUND));
        assert!(
            frame.cell(0, 1).contains(&pixel(FOREGROUND)),
            "H after 27 is normal"
        );
        assert!(!all_equal(&frame.cell(0, 1), FOREGROUND));
    }

    #[test]
    fn hidden_text_draws_nothing() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[8mHHH");
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(0, 0), BACKGROUND));
    }

    #[test]
    fn dim_text_is_fainter_than_normal_text() {
        let mut harness = harness!(4, 12);
        harness.feed("H\x1b[2mH");
        let frame = harness.frame();
        assert!(frame.cell(0, 0).contains(&pixel(FOREGROUND)));
        assert!(!frame.cell(0, 1).contains(&pixel(FOREGROUND)));
        assert!(ink(&frame.cell(0, 1)) > 0);
    }

    #[test]
    fn bold_and_italic_use_their_own_faces() {
        let mut harness = harness!(4, 12);
        if !harness.grid.font.has_face(FaceStyle {
            bold: true,
            italic: false,
        }) {
            return;
        }
        harness.feed("l\x1b[1ml\x1b[0;3ml\x1b[0;1;3ml");
        let frame = harness.frame();
        let regular = frame.cell(0, 0);
        assert!(ink(&frame.cell(0, 1)) > ink(&regular), "bold has more ink");
        assert_ne!(frame.cell(0, 2), regular, "italic differs");
        assert_ne!(
            frame.cell(0, 3),
            frame.cell(0, 1),
            "bold italic differs from bold"
        );
        assert_ne!(
            frame.cell(0, 3),
            frame.cell(0, 2),
            "bold italic differs from italic"
        );
    }

    #[test]
    fn a_single_underline_is_a_line_below_the_baseline() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[4m \x1b[0m ");
        let frame = harness.frame();
        let cell = frame.cell(0, 0);
        let width = harness.metrics.width as usize;
        let baseline = harness.metrics.baseline as usize;
        let rows: Vec<usize> = cell
            .chunks(width)
            .enumerate()
            .filter(|(_, row)| row.iter().any(|&p| p == pixel(FOREGROUND)))
            .map(|(index, _)| index)
            .collect();
        assert!(!rows.is_empty(), "the underline is drawn");
        assert!(rows.iter().all(|&row| row >= baseline), "rows {rows:?}");
        let first = rows[0];
        assert!(
            cell[first * width..(first + 1) * width]
                .iter()
                .all(|&p| p == pixel(FOREGROUND)),
            "the line spans the whole cell, so adjacent cells join"
        );
        assert!(all_equal(&frame.cell(0, 1), BACKGROUND));
    }

    #[test]
    fn the_underline_takes_its_own_color() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[4;58;2;255;0;0m \x1b[0;4;58:5:2m ");
        let frame = harness.frame();
        let red = Rgb::from_hex(0xff0000);
        assert!(count(&frame.cell(0, 0), red) > 0);
        assert_eq!(count(&frame.cell(0, 0), FOREGROUND), 0);
        assert!(count(&frame.cell(0, 1), palette::indexed(2)) > 0);
    }

    #[test]
    fn every_underline_shape_draws_something_different() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[4m \x1b[4:2m \x1b[4:3m \x1b[4:4m \x1b[4:5m ");
        let frame = harness.frame();
        snapshot("underlines", &frame);
        let cells: Vec<_> = (0..5).map(|col| frame.cell(0, col)).collect();
        for (index, cell) in cells.iter().enumerate() {
            assert!(ink(cell) > 0, "shape {index} is drawn");
            assert!(!all_equal(cell, FOREGROUND));
        }
        for a in 0..cells.len() {
            for b in a + 1..cells.len() {
                assert_ne!(cells[a], cells[b], "shapes {a} and {b} differ");
            }
        }
        // A double underline has more ink than a single one; dotted and dashed, less.
        assert!(ink(&cells[1]) > ink(&cells[0]));
        assert!(ink(&cells[3]) < ink(&cells[0]));
        assert!(ink(&cells[4]) < ink(&cells[0]));
    }

    #[test]
    fn strikethrough_crosses_the_middle_of_the_text() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[9m \x1b[0m ");
        let frame = harness.frame();
        let cell = frame.cell(0, 0);
        let width = harness.metrics.width as usize;
        let height = harness.metrics.height as usize;
        let baseline = harness.metrics.baseline as usize;
        let rows: Vec<usize> = cell
            .chunks(width)
            .enumerate()
            .filter(|(_, row)| row.iter().any(|&p| p == pixel(FOREGROUND)))
            .map(|(index, _)| index)
            .collect();
        assert!(!rows.is_empty());
        assert!(
            rows.iter().all(|&row| row > height / 4 && row < baseline),
            "rows {rows:?}"
        );
        assert!(all_equal(&frame.cell(0, 1), BACKGROUND));
    }

    #[test]
    fn erasing_paints_the_background_color_over_the_line() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[41m\x1b[K");
        let frame = harness.frame();
        for col in [0, 6, 11] {
            let expected = if col == 0 {
                CURSOR
            } else {
                palette::indexed(1)
            };
            assert!(all_equal(&frame.cell(0, col), expected), "column {col}");
        }
        assert!(all_equal(&frame.cell(1, 5), BACKGROUND));
    }

    #[test]
    fn styled_partial_updates_match_a_full_redraw() {
        let first = "\x1b[1;31mab\x1b[0m";
        let second = "\x1b[4:3;58;2;1;2;3mcd\x1b[0m\r\n\x1b[44;9mef\x1b[1;2H\x1b[7mx";
        let mut incremental = harness!(4, 12);
        incremental.feed(first);
        let _ = incremental.frame();
        incremental.feed(second);
        let updated = incremental.frame();

        let mut fresh = harness!(4, 12);
        fresh.feed(first);
        fresh.feed(second);
        assert_eq!(updated.pixels, fresh.frame().pixels);
    }

    #[test]
    fn a_color_test_screen_renders() {
        let mut harness = harness!(24, 80);
        let mut text = String::new();
        for color in 0..16 {
            text.push_str(&format!("\x1b[48;5;{color}m  "));
        }
        text.push_str("\x1b[0m\r\n");
        for color in 16..232 {
            text.push_str(&format!("\x1b[48;5;{color}m "));
        }
        text.push_str("\x1b[0m\r\n");
        for step in 0..76 {
            let value = step * 255 / 75;
            text.push_str(&format!(
                "\x1b[48;2;{value};{};{}m ",
                255 - value,
                value / 2
            ));
        }
        text.push_str(
            "\x1b[0m\r\n\x1b[1mbold\x1b[0m \x1b[3mitalic\x1b[0m \x1b[4munderline\x1b[0m \
             \x1b[4:3;58;2;255;80;80mcurly\x1b[0m \x1b[9mstrike\x1b[0m \x1b[7minverse\x1b[0m \
             \x1b[2mdim\x1b[0m \x1b[1;3;4;31mall\x1b[0m",
        );
        snapshot("colors", &harness.frame_after(&text));
    }

    #[test]
    fn the_cursor_glyph_survives_an_atlas_reset() {
        let mut harness = harness!(24, 80);
        // More distinct characters than the atlas holds; the cursor ends on the first.
        let text: String = ('\u{0100}'..).take(24 * 80 - 1).collect();
        harness.feed(&text);
        harness.feed("\x1b[1;1H");
        let frame = harness.frame();

        let mut reference = harness!(24, 80);
        reference.feed("\u{0100}\u{0101}\x1b[1;1H");
        let expected = reference.frame();
        assert_eq!(frame.cell(0, 0), expected.cell(0, 0));
        assert!(
            !all_equal(&frame.cell(0, 0), CURSOR),
            "the glyph is drawn on the block"
        );
    }

    // --- cursor shapes, focus and blinking ---

    /// The thickness of the strips and the outline: the same as an underline's.
    fn thickness(harness: &Harness) -> usize {
        ((harness.metrics.height as f32 / 16.0).round() as usize).max(1)
    }

    /// The cells whose pixels differ between two frames of a `rows × cols` grid.
    fn changed_cells(a: &Frame, b: &Frame, rows: usize, cols: usize) -> Vec<(usize, usize)> {
        let mut changed = Vec::new();
        for row in 0..rows {
            for col in 0..cols {
                if a.cell(row, col) != b.cell(row, col) {
                    changed.push((row, col));
                }
            }
        }
        changed
    }

    /// The pixel at `(x, y)` inside a cell bitmap.
    fn at(cell: &[Pixel], harness: &Harness, x: usize, y: usize) -> Pixel {
        cell[y * harness.metrics.width as usize + x]
    }

    fn cursor_pixels(cell: &[Pixel]) -> usize {
        count(cell, CURSOR)
    }

    // --- the cursor in a layer of its own (H12.6) ---

    /// The pixels of the cells `(row, first..=last)` of `frame`, row by row, as the layer
    /// over them would hold them.
    fn cells_pixels(
        frame: &Frame,
        row: usize,
        cols: std::ops::RangeInclusive<usize>,
    ) -> Vec<Pixel> {
        let x0 = frame.padding.0 + *cols.start() as u32 * frame.metrics.width;
        let x1 = frame.padding.0 + (*cols.end() as u32 + 1) * frame.metrics.width;
        let y0 = frame.padding.1 + row as u32 * frame.metrics.height;
        (y0..y0 + frame.metrics.height)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .map(|(x, y)| frame.at(x, y))
            .collect()
    }

    #[test]
    fn the_grid_leaves_the_cursor_to_its_layer() {
        for shape in ["1", "3", "5"] {
            let mut harness = harness!(4, 12);
            harness.feed(&format!("Hi\x1b[D\x1b[{shape} q"));
            harness.grid.set_cursor_in_layer(true);
            let in_layer = harness.frame();
            let mut hidden = harness!(4, 12);
            hidden.feed(&format!("Hi\x1b[D\x1b[{shape} q\x1b[?25l"));
            assert_eq!(in_layer.pixels, hidden.frame().pixels, "shape {shape}");
            harness.grid.set_cursor_in_layer(false);
            assert_eq!(
                changed_cells(&in_layer, &harness.frame(), 4, 12),
                [(0, 1)],
                "shape {shape}: back in the grid"
            );
        }
    }

    #[test]
    fn the_layer_draws_only_what_the_cursor_paints() {
        // Blinking block, underline and bar, over a letter and over a wide character.
        for (text, shape, cols) in [
            ("Hi\x1b[D", "1", 1..=1),
            ("Hi\x1b[D", "3", 1..=1),
            ("Hi\x1b[D", "5", 1..=1),
            ("\u{6f22}\x1b[1;1H", "1", 0..=1),
            ("\u{6f22}\x1b[1;1H", "3", 0..=1),
            ("\u{6f22}\x1b[1;1H", "5", 0..=0),
        ] {
            let mut harness = harness!(4, 12);
            harness.feed(&format!("{text}\x1b[{shape} q"));
            let grid = harness.frame();
            let (layer, frame) = harness.layer_frame().expect("the cursor can go to a layer");
            let (width, height) = (harness.metrics.width, harness.metrics.height);
            let cells = cols.end() - cols.start() + 1;
            assert_eq!(
                layer.rect,
                [
                    grid.padding.0 + *cols.start() as u32 * width,
                    grid.padding.1,
                    width * cells as u32,
                    height
                ],
                "{text:?} shape {shape}"
            );
            assert_eq!(layer.horizontal, shape == "3");
            let under = cells_pixels(&grid, 0, cols);
            assert_eq!(frame.pixels.len(), under.len() * 4);
            for (index, (drawn, wanted)) in frame.pixels.chunks(4).zip(&under).enumerate() {
                if shape == "1" {
                    // The block is the whole cell: the same as in the grid.
                    assert_eq!(drawn, wanted, "{text:?} block at {index}");
                } else if *wanted == pixel(CURSOR) {
                    assert_eq!(drawn, pixel(CURSOR), "{text:?} shape {shape} at {index}");
                } else {
                    assert_eq!(drawn, [0; 4], "{text:?} shape {shape} at {index}");
                }
            }
            if shape != "1" {
                assert!(frame.pixels.chunks(4).any(|p| p == pixel(CURSOR)));
            }
        }
    }

    #[test]
    fn the_cursor_stays_in_the_grid_when_a_layer_cannot_show_it() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\x1b[1 q");
        assert!(harness.layer_frame().is_some(), "a blinking block can");

        harness.feed("\x1b[2 q");
        assert!(harness.layer_frame().is_none(), "a steady cursor");
        harness.feed("\x1b[1 q\x1b[?25l");
        assert!(harness.layer_frame().is_none(), "a hidden cursor");
        harness.feed("\x1b[?25h");
        assert!(harness.layer_frame().is_some());

        harness.grid.set_focused(false);
        assert!(harness.layer_frame().is_none(), "without the focus");
        harness.grid.set_focused(true);

        harness.grid.set_notice(Some("80x24"));
        assert!(harness.layer_frame().is_none(), "under the notice");
        harness.grid.set_notice(None);

        harness.grid.set_preedit(preedit("ka", 2));
        assert!(harness.layer_frame().is_none(), "with a composed text");
        harness.grid.set_preedit(None);
        assert!(harness.layer_frame().is_some());
    }

    #[test]
    fn the_generation_of_the_cursor_changes_only_with_the_cursor() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\x1b[1 q");
        let (first, _) = harness.layer_frame().unwrap();
        let (again, _) = harness.layer_frame().unwrap();
        assert_eq!(first, again, "nothing changed");
        harness.feed("!");
        let (moved, _) = harness.layer_frame().unwrap();
        assert_ne!(moved.generation, first.generation);
        assert_ne!(moved.rect, first.rect);
        harness.feed("\x1b[D");
        let (back, _) = harness.layer_frame().unwrap();
        assert_eq!(back.rect, first.rect);
        assert_ne!(back.generation, moved.generation, "a new glyph under it");
    }

    #[test]
    fn a_bar_cursor_is_a_strip_on_the_left_edge_and_keeps_the_glyph() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\x1b[D\x1b[6 q");
        let frame = harness.frame();
        snapshot("cursor-bar", &frame);
        let cell = frame.cell(0, 1);
        let (width, height) = (
            harness.metrics.width as usize,
            harness.metrics.height as usize,
        );
        let t = thickness(&harness);

        for y in 0..height {
            for x in 0..t {
                assert_eq!(
                    at(&cell, &harness, x, y),
                    pixel(CURSOR),
                    "strip at ({x}, {y})"
                );
            }
        }
        let rest: Vec<Pixel> = (0..height)
            .flat_map(|y| (t..width).map(move |x| (x, y)))
            .map(|(x, y)| at(&cell, &harness, x, y))
            .collect();
        assert_eq!(cursor_pixels(&rest), 0, "nothing else is cursor colored");
        assert!(
            cell.contains(&pixel(FOREGROUND)),
            "the glyph keeps its colors"
        );

        // Only the cursor's cell differs from the same screen without a cursor.
        let mut hidden = harness!(4, 12);
        hidden.feed("Hi\x1b[D\x1b[6 q\x1b[?25l");
        assert_eq!(changed_cells(&frame, &hidden.frame(), 4, 12), [(0, 1)]);
    }

    #[test]
    fn an_underline_cursor_is_a_strip_on_the_bottom_edge() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\x1b[D\x1b[4 q");
        let frame = harness.frame();
        snapshot("cursor-underline", &frame);
        let cell = frame.cell(0, 1);
        let (width, height) = (
            harness.metrics.width as usize,
            harness.metrics.height as usize,
        );
        let t = thickness(&harness);

        for y in height - t..height {
            for x in 0..width {
                assert_eq!(
                    at(&cell, &harness, x, y),
                    pixel(CURSOR),
                    "strip at ({x}, {y})"
                );
            }
        }
        assert_eq!(cursor_pixels(&cell[..(height - t) * width]), 0);
        assert!(
            cell.contains(&pixel(FOREGROUND)),
            "the glyph keeps its colors"
        );
    }

    #[test]
    fn the_strips_are_as_thick_as_a_text_underline() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[4m \x1b[0m\x1b[6 q");
        let frame = harness.frame();
        let underline_rows = frame
            .cell(0, 0)
            .chunks(harness.metrics.width as usize)
            .filter(|row| row.contains(&pixel(FOREGROUND)))
            .count();
        let bar_columns = (0..harness.metrics.width as usize)
            .filter(|&x| {
                (0..harness.metrics.height as usize)
                    .any(|y| at(&frame.cell(0, 1), &harness, x, y) == pixel(CURSOR))
            })
            .count();
        assert_eq!(underline_rows, thickness(&harness));
        assert_eq!(bar_columns, thickness(&harness));
    }

    #[test]
    fn an_unfocused_window_shows_a_hollow_outline_for_every_shape() {
        for (code, name) in [(2, "block"), (4, "underline"), (6, "bar")] {
            let mut harness = harness!(4, 12);
            harness.feed(&format!("Hi\x1b[D\x1b[{code} q"));
            harness.grid.set_focused(false);
            let frame = harness.frame();
            snapshot(&format!("cursor-hollow-{name}"), &frame);
            let cell = frame.cell(0, 1);
            let (width, height) = (
                harness.metrics.width as usize,
                harness.metrics.height as usize,
            );
            let t = thickness(&harness);

            for y in 0..height {
                for x in 0..width {
                    let border = x < t || y < t || x >= width - t || y >= height - t;
                    let on_cursor = at(&cell, &harness, x, y) == pixel(CURSOR);
                    assert_eq!(on_cursor, border, "{name}: pixel ({x}, {y})");
                }
            }
            assert!(
                cell.contains(&pixel(FOREGROUND)),
                "{name}: the glyph keeps its colors"
            );
        }
    }

    #[test]
    fn an_unfocused_cursor_does_not_blink_and_regaining_focus_restores_the_shape() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        harness.grid.set_focused(false);
        harness.grid.set_blink_on(false);
        let frame = harness.frame();
        assert!(
            cursor_pixels(&frame.cell(0, 2)) > 0,
            "hollow even in the off phase"
        );
        assert!(!all_equal(&frame.cell(0, 2), CURSOR));

        harness.grid.set_focused(true);
        harness.grid.set_blink_on(true);
        assert!(
            all_equal(&harness.frame().cell(0, 2), CURSOR),
            "solid block again"
        );
    }

    #[test]
    fn blinking_off_hides_the_cursor_and_on_shows_it_without_uploading_anything() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        let on = harness.frame();
        assert!(all_equal(&on.cell(0, 2), CURSOR));

        harness.grid.reset_stats();
        harness.grid.set_blink_on(false);
        let off = harness.frame();
        assert_eq!(harness.grid.stats(), PrepareStats::default());
        assert!(all_equal(&off.cell(0, 2), BACKGROUND));
        assert_eq!(changed_cells(&on, &off, 4, 12), [(0, 2)]);

        harness.grid.set_blink_on(true);
        let back = harness.frame();
        assert_eq!(harness.grid.stats(), PrepareStats::default());
        assert_eq!(back.pixels, on.pixels);
    }

    #[test]
    fn many_blink_cycles_never_write_a_buffer() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        let _ = harness.frame();
        harness.grid.reset_stats();
        for cycle in 0..20 {
            harness.grid.set_blink_on(cycle % 2 == 1);
            let _ = harness.frame();
        }
        assert_eq!(harness.grid.stats(), PrepareStats::default());
    }

    #[test]
    fn moving_the_cursor_rewrites_its_instance_once() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        let _ = harness.frame();
        harness.grid.reset_stats();
        harness.feed("\x1b[3;5H");
        let frame = harness.frame();
        assert_eq!(
            harness.grid.stats(),
            PrepareStats {
                rows_rebuilt: 2,
                cursor_writes: 1,
                notice_writes: 0,
                tab_bar_writes: 0,
            },
            "the rows the cursor left and entered, and one cursor write"
        );
        assert!(all_equal(&frame.cell(2, 4), CURSOR));
        assert!(
            all_equal(&frame.cell(0, 2), BACKGROUND),
            "the old position is clear"
        );
    }

    #[test]
    fn a_focus_change_rewrites_only_the_cursor_instance() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        let _ = harness.frame();
        harness.grid.reset_stats();
        harness.grid.set_focused(false);
        let _ = harness.frame();
        assert_eq!(
            harness.grid.stats(),
            PrepareStats {
                rows_rebuilt: 0,
                cursor_writes: 1,
                notice_writes: 0,
                tab_bar_writes: 0,
            }
        );
        harness.grid.reset_stats();
        harness.grid.set_focused(false);
        let _ = harness.frame();
        assert_eq!(
            harness.grid.stats(),
            PrepareStats::default(),
            "no change, no write"
        );
    }

    #[test]
    fn a_blink_toggle_over_a_glyph_redraws_the_glyph_normally() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\x1b[D");
        let _ = harness.frame();
        harness.grid.set_blink_on(false);
        let off = harness.frame();
        let cell = off.cell(0, 1);
        assert!(
            cell.contains(&pixel(FOREGROUND)),
            "the i is drawn in its own colors"
        );
        assert_eq!(cursor_pixels(&cell), 0);
    }

    #[test]
    fn a_steady_cursor_ignores_the_blink_phase() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\x1b[2 q");
        harness.grid.set_blink_on(false);
        assert!(all_equal(&harness.frame().cell(0, 2), CURSOR));
    }

    #[test]
    fn typing_while_the_phase_is_off_rebuilds_the_row_and_writes_the_cursor_once() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        let _ = harness.frame();
        harness.grid.reset_stats();
        harness.grid.set_blink_on(false);
        harness.feed("x");
        let frame = harness.frame();
        assert_eq!(
            harness.grid.stats(),
            PrepareStats {
                rows_rebuilt: 1,
                cursor_writes: 1,
                notice_writes: 0,
                tab_bar_writes: 0,
            },
            "the row and the cursor that moved with the text"
        );
        assert_eq!(count(&frame.cell(0, 3), CURSOR), 0, "the phase is off");
    }

    #[test]
    fn nothing_is_uploaded_when_nothing_changed() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        let _ = harness.frame();
        harness.grid.reset_stats();
        harness.grid.set_blink_on(true);
        harness.grid.set_focused(true);
        let _ = harness.frame();
        assert_eq!(harness.grid.stats(), PrepareStats::default());
    }

    #[test]
    fn a_hidden_cursor_draws_no_shape_in_any_state() {
        for code in [2, 4, 6] {
            for focused in [true, false] {
                let mut harness = harness!(4, 12);
                harness.feed(&format!("Hi\x1b[?25l\x1b[{code} q"));
                harness.grid.set_focused(focused);
                let frame = harness.frame();
                for row in 0..4 {
                    for col in 0..12 {
                        assert_eq!(cursor_pixels(&frame.cell(row, col)), 0);
                    }
                }
            }
        }
    }

    #[test]
    fn changing_the_shape_with_decscusr_redraws_the_cursor() {
        let mut incremental = harness!(4, 12);
        incremental.feed("Hi");
        let _ = incremental.frame();
        incremental.feed("\x1b[D\x1b[6 q");
        let updated = incremental.frame();

        let mut fresh = harness!(4, 12);
        fresh.feed("Hi\x1b[D\x1b[6 q");
        assert_eq!(updated.pixels, fresh.frame().pixels);
        assert!(!all_equal(&updated.cell(0, 1), CURSOR), "no longer a block");
    }

    #[test]
    fn focus_and_blink_updates_match_a_full_redraw() {
        let mut incremental = harness!(4, 12);
        incremental.feed("Hi\x1b[D\x1b[5 q");
        let _ = incremental.frame();
        incremental.grid.set_blink_on(false);
        let _ = incremental.frame();
        incremental.grid.set_blink_on(true);
        incremental.grid.set_focused(false);
        let updated = incremental.frame();

        let mut fresh = harness!(4, 12);
        fresh.feed("Hi\x1b[D\x1b[5 q");
        fresh.grid.set_focused(false);
        assert_eq!(updated.pixels, fresh.frame().pixels);
    }

    // --- expand animation of the cursor ---

    /// A frame with the expand style and the cursor at `level`.
    fn expand_frame(harness: &mut Harness, level: f32) -> Frame {
        harness.grid.set_blink_style(BlinkStyle::Expand);
        harness.grid.set_cursor_level(level);
        harness.frame()
    }

    fn cell_pixel(frame: &Frame, cell: (usize, usize), x: u32, y: u32) -> Pixel {
        frame.cell(cell.0, cell.1)[(y * frame.metrics.width + x) as usize]
    }

    #[test]
    fn expand_at_full_size_looks_like_blink_for_every_shape() {
        // DECSCUSR: blinking block, underline and bar, over a glyph.
        for shape in ["\x1b[1 q", "\x1b[3 q", "\x1b[5 q"] {
            let mut harness = harness!(4, 12);
            harness.feed(&format!("Hi\x1b[1;1H{shape}"));
            let blink = harness.frame();
            let expand = expand_frame(&mut harness, 1.0);
            assert_eq!(blink.pixels, expand.pixels, "{shape:?}");
        }
    }

    #[test]
    fn expand_without_focus_is_the_same_hollow_outline() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\x1b[1;1H");
        harness.grid.set_focused(false);
        let blink = harness.frame();
        let expand = expand_frame(&mut harness, 0.3);
        assert_eq!(blink.pixels, expand.pixels);
    }

    #[test]
    fn a_half_size_block_is_a_band_centered_vertically() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[3;5H");
        let frame = expand_frame(&mut harness, 0.5);
        let cell = (2, 4);
        let (width, height) = (frame.metrics.width, frame.metrics.height);
        assert_eq!(cell_pixel(&frame, cell, 3, 0), pixel(BACKGROUND), "top");
        assert_eq!(
            cell_pixel(&frame, cell, 3, height - 1),
            pixel(BACKGROUND),
            "bottom"
        );
        assert_eq!(
            cell_pixel(&frame, cell, 0, height / 2),
            pixel(CURSOR),
            "middle, left"
        );
        assert_eq!(
            cell_pixel(&frame, cell, width - 1, height / 2),
            pixel(CURSOR),
            "middle, right"
        );
        // The band is about half the height.
        let rows = (0..height)
            .filter(|&y| cell_pixel(&frame, cell, 0, y) == pixel(CURSOR))
            .count() as u32;
        assert!(rows.abs_diff(height / 2) <= 1, "{rows} of {height} rows");
    }

    #[test]
    fn a_half_size_bar_is_a_strip_centered_vertically() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[5 q\x1b[3;5H");
        let frame = expand_frame(&mut harness, 0.5);
        let cell = (2, 4);
        let height = frame.metrics.height;
        assert_eq!(
            cell_pixel(&frame, cell, 0, 0),
            pixel(BACKGROUND),
            "above the strip"
        );
        assert_eq!(
            cell_pixel(&frame, cell, 0, height / 2),
            pixel(CURSOR),
            "the strip"
        );
        assert_eq!(
            cell_pixel(&frame, cell, frame.metrics.width / 2, height / 2),
            pixel(BACKGROUND),
            "a bar is thin"
        );
    }

    #[test]
    fn a_half_size_underline_is_centered_horizontally() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[3 q\x1b[3;5H");
        let frame = expand_frame(&mut harness, 0.5);
        let cell = (2, 4);
        let (width, height) = (frame.metrics.width, frame.metrics.height);
        assert_eq!(
            cell_pixel(&frame, cell, 0, height - 1),
            pixel(BACKGROUND),
            "left end"
        );
        assert_eq!(
            cell_pixel(&frame, cell, width - 1, height - 1),
            pixel(BACKGROUND),
            "right end"
        );
        assert_eq!(
            cell_pixel(&frame, cell, width / 2, height - 1),
            pixel(CURSOR),
            "center"
        );
    }

    #[test]
    fn a_hidden_step_draws_no_cursor_and_only_the_cursor_cell_changes() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\x1b[1;3H");
        let full = expand_frame(&mut harness, 1.0);
        let hidden = expand_frame(&mut harness, 0.0);
        assert!(all_equal(&hidden.cell(0, 2), BACKGROUND));
        assert_eq!(changed_cells(&full, &hidden, 4, 12), [(0, 2)]);
    }

    #[test]
    fn the_cursor_grows_with_every_step() {
        let mut harness = harness!(4, 12);
        harness.feed("\x1b[3;5H");
        let mut previous = 0;
        for step in 0..=CURSOR_STEPS {
            let frame = expand_frame(&mut harness, step as f32 / CURSOR_STEPS as f32);
            let size = count(&frame.cell(2, 4), CURSOR);
            assert!(size >= previous, "step {step}: {size} < {previous}");
            previous = size;
        }
        let full = (harness.frame().metrics.width * harness.frame().metrics.height) as usize;
        assert_eq!(previous, full, "the last step is the full block");
    }

    #[test]
    fn animating_the_cursor_writes_nothing() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        let _ = expand_frame(&mut harness, 1.0);
        harness.grid.reset_stats();
        for step in (0..=CURSOR_STEPS).chain((0..CURSOR_STEPS).rev()) {
            let _ = expand_frame(&mut harness, step as f32 / CURSOR_STEPS as f32);
        }
        assert_eq!(harness.grid.stats(), PrepareStats::default());
    }

    #[test]
    fn switching_the_style_rewrites_the_cursor_once() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        let _ = harness.frame();
        harness.grid.reset_stats();
        let _ = expand_frame(&mut harness, 1.0);
        assert_eq!(
            harness.grid.stats(),
            PrepareStats {
                rows_rebuilt: 0,
                cursor_writes: 1,
                notice_writes: 0,
                tab_bar_writes: 0,
            }
        );
    }

    #[test]
    fn the_animated_text_under_a_block_keeps_its_glyph() {
        let mut harness = harness!(4, 12);
        harness.feed("H\x1b[1;1H");
        let frame = expand_frame(&mut harness, 0.5);
        let cell = frame.cell(0, 0);
        // Inside the band the glyph is drawn in the background color on the cursor color.
        assert!(count(&cell, CURSOR) > 0);
        assert!(count(&cell, BACKGROUND) > 0);
        assert!(
            ink(&cell) > count(&cell, CURSOR),
            "the outside keeps the glyph's ink"
        );
    }

    #[test]
    fn a_steady_cursor_ignores_the_expand_animation() {
        // DECSCUSR: steady block, underline and bar.
        for shape in ["\x1b[2 q", "\x1b[4 q", "\x1b[6 q"] {
            let mut harness = harness!(4, 12);
            harness.feed(&format!("Hi\x1b[1;1H{shape}"));
            let full = expand_frame(&mut harness, 1.0);
            for level in [0.0, 0.25, 0.5] {
                let frame = expand_frame(&mut harness, level);
                assert_eq!(frame.pixels, full.pixels, "{shape:?} at level {level}");
            }
        }
    }

    // --- background-opacity (H4.5) ---

    /// The alpha byte of an opacity of 0.8.
    const ALPHA_80: u8 = 204;

    /// What an opaque `color` looks like in the premultiplied pixels the shader writes
    /// over a background of `alpha`.
    fn premultiplied(color: Rgb, alpha: u8) -> Pixel {
        let scale = |channel: u8| (f32::from(channel) * f32::from(alpha) / 255.0).round() as u8;
        [scale(color.r), scale(color.g), scale(color.b), alpha]
    }

    fn near(a: Pixel, b: Pixel) -> bool {
        a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 1)
    }

    fn all_near(cell: &[Pixel], expected: Pixel) -> bool {
        cell.iter().all(|&candidate| near(candidate, expected))
    }

    fn translucent(harness: &mut Harness, opacity: f32) {
        harness.grid.set_opacity(opacity);
    }

    #[test]
    fn the_default_background_and_the_padding_leave_the_veil_to_the_window() {
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.8);
        let frame = harness.frame();
        assert_eq!(frame.at(0, 0), [0, 0, 0, 0], "padding");
        assert!(
            frame.cell(2, 5).iter().all(|&p| p == [0, 0, 0, 0]),
            "an empty cell"
        );
    }

    #[test]
    fn the_content_and_the_title_bar_end_up_with_the_same_opacity() {
        // The window color is the background with the opacity: it is what the title bar
        // shows and what the surface is composited over (H4.7).
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.8);
        let frame = harness.frame();
        let window = premultiplied(BACKGROUND, ALPHA_80);
        let over = |p: Pixel| -> Pixel {
            let rest = 255 - u32::from(p[3]);
            let mix = |top: u8, below: u8| {
                (u32::from(top) + (u32::from(below) * rest + 127) / 255).min(255) as u8
            };
            [
                mix(p[0], window[0]),
                mix(p[1], window[1]),
                mix(p[2], window[2]),
                mix(p[3], window[3]),
            ]
        };
        for (what, p) in [("padding", frame.at(0, 0)), ("cell", frame.cell(2, 5)[0])] {
            assert!(near(over(p), window), "{what}: {:?}", over(p));
        }
    }

    #[test]
    fn an_opacity_of_zero_is_fully_transparent() {
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.0);
        let frame = harness.frame();
        assert_eq!(frame.at(0, 0), [0, 0, 0, 0]);
        assert!(frame.cell(2, 5).iter().all(|&p| p == [0, 0, 0, 0]));
    }

    #[test]
    fn text_stays_opaque_and_its_edges_leave_no_halo() {
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.8);
        let frame = harness.frame_after("Hi");
        let cell = frame.cell(0, 0);
        assert!(cell.contains(&pixel(FOREGROUND)), "full coverage is opaque");
        assert!(
            cell.iter().any(|p| p[3] > 0 && p[3] < 255),
            "the edges are partial"
        );
        for p in cell {
            assert!(
                p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3],
                "premultiplied: {p:?}"
            );
            if p[3] == 0 {
                assert_eq!(p, [0, 0, 0, 0]);
                continue;
            }
            // Un-premultiplied, the edge is the text color: the window under it does the
            // mixing, so there is no dark halo.
            for (channel, fg) in [FOREGROUND.r, FOREGROUND.g, FOREGROUND.b]
                .into_iter()
                .enumerate()
            {
                let straight = f32::from(p[channel]) * 255.0 / f32::from(p[3]);
                assert!(
                    (straight - f32::from(fg)).abs() <= 255.0 / f32::from(p[3]) + 2.0,
                    "channel {channel} of {p:?}: {straight}"
                );
            }
        }
    }

    #[test]
    fn colored_and_inverse_backgrounds_stay_opaque() {
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.5);
        let frame = harness.frame_after(
            "\x1b[41m \x1b[0m\x1b[48;5;21m \x1b[0m\x1b[48;2;1;2;3m \x1b[0m\x1b[7m \x1b[0m",
        );
        for col in 0..2 {
            let cell = frame.cell(0, col);
            assert!(cell.iter().all(|p| p[3] == 255), "column {col}");
            assert!(cell.iter().all(|&p| p == cell[0]), "column {col}");
        }
        assert!(all_equal(&frame.cell(0, 2), Rgb { r: 1, g: 2, b: 3 }));
        assert!(all_equal(&frame.cell(0, 3), FOREGROUND), "inverse video");
        assert_eq!(frame.cell(0, 5)[0], [0, 0, 0, 0], "the cells around");
    }

    #[test]
    fn the_cursor_stays_opaque() {
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.5);
        let frame = harness.frame_after("Hi");
        assert!(all_equal(&frame.cell(0, 2), CURSOR));
    }

    #[test]
    fn a_reversed_screen_makes_its_new_background_translucent() {
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.8);
        let frame = harness.frame_after("\x1b[?5h");
        assert!(near(frame.at(0, 0), premultiplied(FOREGROUND, ALPHA_80)));
        assert!(all_near(
            &frame.cell(2, 5),
            premultiplied(FOREGROUND, ALPHA_80)
        ));
    }

    #[test]
    fn leaving_the_reversed_screen_makes_the_background_transparent_again() {
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.8);
        harness.frame_after("\x1b[?5h");
        let frame = harness.frame_after("\x1b[?5l");
        assert_eq!(frame.at(0, 0), [0, 0, 0, 0]);
        assert!(frame.cell(2, 5).iter().all(|&p| p == [0, 0, 0, 0]));
    }

    #[test]
    fn a_new_opacity_below_one_changes_no_pixel_so_it_rebuilds_nothing() {
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.8);
        harness.frame();
        translucent(&mut harness, 0.5);
        harness.grid.reset_stats();
        let frame = harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
        assert_eq!(frame.at(0, 0), [0, 0, 0, 0]);
    }

    #[test]
    fn hidden_text_draws_nothing_over_a_translucent_background() {
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.8);
        let frame = harness.frame_after("\x1b[8mHi");
        assert!(frame.cell(0, 0).iter().all(|&p| p == [0, 0, 0, 0]));
    }

    #[test]
    fn an_opacity_of_one_leaves_every_pixel_opaque() {
        let mut harness = harness!(4, 12);
        let frame = harness.frame_after("Hi\x1b[41m x\x1b[0m\x1b[4mu\x1b[9ms");
        assert!(frame.pixels.chunks(4).all(|p| p[3] == 255));
    }

    #[test]
    fn a_new_opacity_rebuilds_every_row_without_touching_the_atlas() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi\x1b[41m x");
        harness.frame();
        let rebuilds = harness.grid.atlas_rebuilds;
        translucent(&mut harness, 0.8);
        harness.grid.reset_stats();
        let frame = harness.frame();
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds, "the atlas stays");
        assert_eq!(harness.grid.stats().rows_rebuilt, 4, "every row is rebuilt");
        assert!(frame.cell(0, 0).contains(&pixel(FOREGROUND)), "text");
        assert!(frame.cell(2, 5).iter().all(|&p| p == [0, 0, 0, 0]));
        // Back to opaque restores the pixels of before.
        translucent(&mut harness, 1.0);
        let back = harness.frame();
        assert!(all_equal(&back.cell(2, 5), BACKGROUND));
        assert_eq!(back.at(0, 0), pixel(BACKGROUND));
    }

    #[test]
    fn the_same_opacity_rebuilds_nothing() {
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.8);
        harness.frame();
        translucent(&mut harness, 0.8);
        harness.grid.reset_stats();
        harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
        // A change below one step of the alpha byte is the same frame too.
        translucent(&mut harness, 0.8 + 0.0001);
        harness.grid.reset_stats();
        harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
    }

    #[test]
    fn a_translucent_frame_still_matches_a_full_redraw_after_partial_updates() {
        let mut harness = harness!(4, 12);
        translucent(&mut harness, 0.8);
        harness.frame();
        harness.feed("one\r\n\x1b[41mtwo\x1b[0m");
        let partial = harness.frame();
        harness.grid.pane.force_all = true;
        let full = harness.frame();
        assert_eq!(partial.pixels, full.pixels);
    }

    // --- lines, blocks and separators drawn by code (H5.4) ---

    /// The rows of a cell, each a row of pixels.
    fn rows_of(cell: &[Pixel], width: u32) -> Vec<&[Pixel]> {
        cell.chunks(width as usize).collect()
    }

    #[test]
    fn a_line_is_drawn_in_the_text_color_without_a_blurred_edge() {
        let mut harness = harness!(4, 12);
        let frame = harness.frame_after("─┼");
        for col in 0..2 {
            let cell = frame.cell(0, col);
            assert!(cell.contains(&pixel(FOREGROUND)), "column {col}");
            assert!(
                cell.iter()
                    .all(|&p| p == pixel(FOREGROUND) || p == pixel(BACKGROUND)),
                "column {col}"
            );
        }
    }

    #[test]
    fn bold_and_italic_do_not_change_what_is_drawn_by_code() {
        let text = "┌─┘╬▄\u{e0b0}╭";
        let plain = harness!(4, 12).frame_after(text);
        let styled = harness!(4, 12).frame_after(&format!("\x1b[1;3m{text}"));
        for col in 0..8 {
            assert!(plain.cell(0, col) == styled.cell(0, col), "column {col}");
        }
    }

    /// A harness whose cell is adjusted like `line-height` and `letter-spacing` do.
    fn adjusted_harness(rows: usize, cols: usize, height: f32, spacing: f32) -> Option<Harness> {
        let mut font = Font::load(14.0, SCALE).ok()?;
        let natural = font.cell_metrics();
        font.set_metrics(height, spacing);
        let harness = Harness::with_font(rows, cols, font);
        if harness.is_none() {
            eprintln!("skipping: no GPU adapter");
        }
        let harness = harness?;
        assert_ne!(harness.metrics, natural, "the cell is adjusted");
        Some(harness)
    }

    #[test]
    fn lines_have_no_seam_with_another_line_height_and_letter_spacing() {
        for (height, spacing) in [(1.4, 3.0), (0.8, -1.0), (2.0, 0.0)] {
            let Some(mut harness) = adjusted_harness(6, 12, height, spacing) else {
                return;
            };
            let frame = harness.frame_after("\x1b[?25l┌───┐\r\n│   │\r\n│   │\r\n└───┘");
            let width = frame.metrics.width;
            let line = frame.cell(0, 2);
            let band: Vec<usize> = rows_of(&line, width)
                .iter()
                .enumerate()
                .filter(|(_, row)| row[0] == pixel(FOREGROUND))
                .map(|(y, _)| y)
                .collect();
            assert!(!band.is_empty(), "{height} {spacing}");
            for col in 1..4 {
                for (y, row) in rows_of(&frame.cell(0, col), width).iter().enumerate() {
                    let expected = if band.contains(&y) {
                        FOREGROUND
                    } else {
                        BACKGROUND
                    };
                    assert!(
                        row.iter().all(|&p| p == pixel(expected)),
                        "{height} {spacing}: column {col}, row {y}"
                    );
                }
            }
            // The side bars continue from one row to the next.
            let top = frame.cell(1, 0);
            let bar: Vec<usize> = (0..width as usize)
                .filter(|&x| top[x] == pixel(FOREGROUND))
                .collect();
            assert!(!bar.is_empty(), "{height} {spacing}");
            for row in 1..3 {
                let cell = frame.cell(row, 0);
                for (y, pixels) in rows_of(&cell, width).iter().enumerate() {
                    for (x, &p) in pixels.iter().enumerate() {
                        let expected = if bar.contains(&x) {
                            FOREGROUND
                        } else {
                            BACKGROUND
                        };
                        assert!(
                            p == pixel(expected),
                            "{height} {spacing}: row {row}, y {y}, x {x}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn text_and_the_cursor_use_the_adjusted_cell() {
        let Some(mut harness) = adjusted_harness(4, 12, 1.5, 4.0) else {
            return;
        };
        let frame = harness.frame_after("H");
        let (width, height) = (frame.metrics.width, frame.metrics.height);
        assert_eq!(frame.cell(0, 0).len(), (width * height) as usize);
        assert!(frame.cell(0, 0).contains(&pixel(FOREGROUND)), "the glyph");
        // The cursor, a block, fills its whole cell.
        let cursor = frame.cell(0, 1);
        assert!(cursor.iter().all(|&p| p == cursor[0]));
        assert_ne!(cursor[0], pixel(BACKGROUND));
    }

    #[test]
    fn a_new_cell_adjustment_rebuilds_the_atlas_and_changes_the_cell() {
        let mut harness = harness!(4, 12);
        harness.feed("H");
        let _ = harness.frame();
        let before = harness.grid.cell_metrics();
        let rebuilds = harness.grid.atlas_rebuilds;
        harness
            .grid
            .set_font_metrics(&harness.device, &harness.queue, 1.5, 2.0);
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds + 1);
        let after = harness.grid.cell_metrics();
        assert!(after.height > before.height && after.width > before.width);
        harness.metrics = after;
        harness.size = grid_pixel_size(after, 4, 12, harness.padding);
        harness
            .grid
            .set_surface_size(&harness.queue, harness.size.0, harness.size.1);
        let frame = harness.frame();
        assert!(frame.cell(0, 0).contains(&pixel(FOREGROUND)));
    }

    #[test]
    fn a_new_weight_draws_the_rows_again_without_rebuilding_the_atlas() {
        let mut harness = harness!(4, 12);
        let regular = harness.frame_after("\x1b[?25l\x1b[1mg");
        let before = regular.cell(0, 0);
        let rebuilds = harness.grid.atlas_rebuilds;
        harness.grid.set_font_weights(
            &harness.device,
            &harness.queue,
            Weights {
                normal: 400,
                bold: 400,
            },
        );
        harness.grid.reset_stats();
        let frame = harness.frame();
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds, "the atlas stays");
        assert_eq!(harness.grid.stats().rows_rebuilt, 4);
        assert!(
            frame.cell(0, 0) != before,
            "bold drawn as regular looks different"
        );
        // Back to the defaults brings the bold glyph back.
        harness
            .grid
            .set_font_weights(&harness.device, &harness.queue, Weights::DEFAULT);
        assert!(harness.frame().cell(0, 0) == before);
    }

    // --- the scrolled view (H6.1) ---

    /// The lines `l0` to `l9` of a screen of 3 rows, with the cursor hidden: seven are in
    /// the history and three on the screen.
    const LINES: &str = "\x1b[?25ll0\r\nl1\r\nl2\r\nl3\r\nl4\r\nl5\r\nl6\r\nl7\r\nl8\r\nl9";

    #[test]
    fn a_scrolled_view_draws_the_history_like_the_live_screen_would() {
        let mut harness = harness!(3, 12);
        harness.feed(LINES);
        let live = harness.frame();
        assert!(harness.terminal.scroll_to_top());
        let top = harness.frame();
        let mut reference = harness!(3, 12);
        let expected = reference.frame_after("\x1b[?25ll0\r\nl1\r\nl2");
        for row in 0..3 {
            for col in 0..12 {
                assert!(
                    top.cell(row, col) == expected.cell(row, col),
                    "history row {row}, column {col}"
                );
            }
        }
        assert!(
            (0..3).any(|row| top.cell(row, 1) != live.cell(row, 1)),
            "it is not the live screen"
        );
        // Back at the bottom the live screen is drawn again, as it was.
        assert!(harness.terminal.scroll_to_bottom());
        let again = harness.frame();
        for row in 0..3 {
            for col in 0..12 {
                assert!(
                    again.cell(row, col) == live.cell(row, col),
                    "live row {row}, column {col}"
                );
            }
        }
    }

    #[test]
    fn a_view_in_the_middle_mixes_history_and_screen() {
        let mut harness = harness!(3, 12);
        harness.feed(LINES);
        harness.terminal.scroll_up(1);
        let frame = harness.frame();
        let mut reference = harness!(3, 12);
        let expected = reference.frame_after("\x1b[?25ll6\r\nl7\r\nl8");
        for row in 0..3 {
            assert!(frame.cell(row, 1) == expected.cell(row, 1), "row {row}");
        }
    }

    #[test]
    fn the_cursor_is_not_drawn_while_the_view_is_scrolled_back() {
        let mut harness = harness!(3, 12);
        harness.feed("l0\r\nl1\r\nl2\r\nl3\r\nl4");
        let live = harness.frame();
        let drawn: usize = (0..3)
            .flat_map(|row| (0..12).map(move |col| (row, col)))
            .map(|(row, col)| cursor_pixels(&live.cell(row, col)))
            .sum();
        assert!(drawn > 0, "the cursor is on the live screen");
        assert!(harness.terminal.scroll_up(1));
        let back = harness.frame();
        for row in 0..3 {
            for col in 0..12 {
                assert_eq!(cursor_pixels(&back.cell(row, col)), 0, "({row}, {col})");
            }
        }
        harness.terminal.scroll_to_bottom();
        let bottom = harness.frame();
        let drawn: usize = (0..3)
            .flat_map(|row| (0..12).map(move |col| (row, col)))
            .map(|(row, col)| cursor_pixels(&bottom.cell(row, col)))
            .sum();
        assert!(drawn > 0, "the cursor is back");
    }

    #[test]
    fn output_while_reading_the_history_leaves_the_view_alone() {
        let mut harness = harness!(3, 12);
        harness.feed(LINES);
        harness.terminal.scroll_up(3);
        let before = harness.frame();
        harness.feed("\r\nl10\r\nl11");
        let after = harness.frame();
        for row in 0..3 {
            for col in 0..12 {
                assert!(
                    after.cell(row, col) == before.cell(row, col),
                    "row {row}, column {col}"
                );
            }
        }
        // Following it again shows the new lines.
        harness.terminal.scroll_to_bottom();
        let live = harness.frame();
        let mut reference = harness!(3, 12);
        let expected = reference.frame_after("\x1b[?25ll9\r\nl10\r\nl11");
        assert!(live.cell(2, 1) == expected.cell(2, 1));
    }

    #[test]
    fn a_stored_row_keeps_its_colors_in_the_view() {
        let mut harness = harness!(3, 12);
        harness.feed("\x1b[?25l\x1b[31mred\x1b[0m\r\n\r\n\r\n\r\n");
        harness.terminal.scroll_to_top();
        let frame = harness.frame();
        let mut reference = harness!(3, 12);
        let expected = reference.frame_after("\x1b[?25l\x1b[31mred\x1b[0m\r\n\r\n");
        assert!(frame.cell(0, 0) == expected.cell(0, 0));
        assert!(!all_equal(&frame.cell(0, 0), BACKGROUND), "it has ink");
    }

    #[test]
    fn scrolling_the_view_redraws_every_row_and_nothing_else_is_rebuilt() {
        let mut harness = harness!(3, 12);
        harness.feed(LINES);
        let _ = harness.frame();
        let rebuilds = harness.grid.atlas_rebuilds;
        harness.terminal.scroll_up(1);
        harness.grid.reset_stats();
        let _ = harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 3);
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds, "the atlas stays");
        // Drawing the same view again rebuilds nothing.
        harness.grid.reset_stats();
        let _ = harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
    }

    #[test]
    fn a_row_of_lines_has_no_seam_between_its_cells() {
        let mut harness = harness!(3, 12);
        let frame = harness.frame_after("──────");
        let width = frame.metrics.width;
        let first = frame.cell(0, 0);
        let band: Vec<usize> = rows_of(&first, width)
            .iter()
            .enumerate()
            .filter(|(_, row)| row[0] == pixel(FOREGROUND))
            .map(|(y, _)| y)
            .collect();
        assert!(!band.is_empty());
        for col in 0..6 {
            let cell = frame.cell(0, col);
            let rows = rows_of(&cell, width);
            for (y, row) in rows.iter().enumerate() {
                let expected = if band.contains(&y) {
                    FOREGROUND
                } else {
                    BACKGROUND
                };
                assert!(
                    row.iter().all(|&p| p == pixel(expected)),
                    "column {col}, row {y}"
                );
            }
        }
    }

    #[test]
    fn a_column_of_lines_has_no_seam_between_its_rows() {
        let mut harness = harness!(5, 12);
        let frame = harness.frame_after("│\r\n│\r\n│");
        let width = frame.metrics.width;
        let first = frame.cell(0, 0);
        let band: Vec<usize> = (0..width as usize)
            .filter(|&x| first[x] == pixel(FOREGROUND))
            .collect();
        assert!(!band.is_empty());
        for row in 0..3 {
            let cell = frame.cell(row, 0);
            for (y, pixels) in rows_of(&cell, width).iter().enumerate() {
                for (x, &p) in pixels.iter().enumerate() {
                    let expected = if band.contains(&x) {
                        FOREGROUND
                    } else {
                        BACKGROUND
                    };
                    assert!(p == pixel(expected), "row {row}, y {y}, x {x}");
                }
            }
        }
    }

    #[test]
    fn a_box_is_one_closed_line_at_its_corners() {
        let mut harness = harness!(5, 12);
        let frame = harness.frame_after("┌──┐\r\n│  │\r\n└──┘");
        let width = frame.metrics.width;
        let height = frame.metrics.height;
        let (x0, y0) = frame.padding;
        // The horizontal band is where the line `─` has ink, found in a cell of it.
        let line = frame.cell(0, 1);
        let band_row = rows_of(&line, width)
            .iter()
            .position(|row| row[0] == pixel(FOREGROUND))
            .expect("the line has ink") as u32;
        let band_column = frame
            .cell(1, 0)
            .iter()
            .take(width as usize)
            .position(|&p| p == pixel(FOREGROUND))
            .expect("the bar has ink") as u32;
        // Along the top and the bottom: from the bar of the left corner to the bar of the
        // right one, every pixel has ink.
        let bar_right = band_column + 3 * width;
        for (row, y) in [(0, band_row), (2, band_row)] {
            for x in band_column..=bar_right {
                let p = frame.at(x0 + x, y0 + row * height + y);
                assert!(p == pixel(FOREGROUND), "row {row}, x {x}");
            }
        }
        // And down the left and right sides, from the top line to the bottom one.
        for x in [band_column, bar_right] {
            for y in band_row..=(2 * height + band_row) {
                let p = frame.at(x0 + x, y0 + y);
                assert!(p == pixel(FOREGROUND), "x {x}, y {y}");
            }
        }
    }

    #[test]
    fn blocks_fill_their_cell_and_the_shades_blend_with_the_background() {
        let mut harness = harness!(4, 12);
        let frame = harness.frame_after("█▀▒");
        assert!(frame.cell(0, 0).iter().all(|&p| p == pixel(FOREGROUND)));
        let half = frame.cell(0, 1);
        let height = frame.metrics.height as usize;
        let width = frame.metrics.width as usize;
        // An odd height rounds the half up.
        let split = width * height.div_ceil(2);
        assert!(half[..split].iter().all(|&p| p == pixel(FOREGROUND)));
        assert!(half[split..].iter().all(|&p| p == pixel(BACKGROUND)));
        let shade = frame.cell(0, 2);
        assert!(shade.iter().all(|&p| p == shade[0]));
        assert!(shade[0][0] > BACKGROUND.r && shade[0][0] < FOREGROUND.r);
    }

    #[test]
    fn a_powerline_separator_is_drawn_without_a_font_that_has_it() {
        let mut harness = harness!(4, 12);
        let frame = harness.frame_after("\u{e0b0}\u{e0b4}");
        for col in 0..2 {
            assert!(
                frame.cell(0, col).contains(&pixel(FOREGROUND)),
                "column {col}"
            );
        }
    }

    #[test]
    fn the_same_drawn_char_shares_one_glyph_and_a_redraw_makes_no_new_ones() {
        let mut harness = harness!(4, 12);
        harness.frame_after("┌─┐\r\n┌─┐\r\n┌─┐");
        let slots = harness.grid.atlas.slot_count();
        assert!(slots >= 3);
        harness.grid.pane.force_all = true;
        harness.frame();
        assert_eq!(harness.grid.atlas.slot_count(), slots);
        harness.feed("\x1b[H\x1b[2J┌─┐┌─┐");
        harness.frame();
        assert_eq!(harness.grid.atlas.slot_count(), slots);
    }

    // --- the blink style from the configuration (H4.6) ---

    #[test]
    fn a_new_blink_style_rewrites_only_the_cursor_buffer() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        harness.frame();
        let rebuilds = harness.grid.atlas_rebuilds;
        harness.grid.set_blink_style(BlinkStyle::Expand);
        harness.grid.reset_stats();
        harness.frame();
        assert_eq!(harness.grid.atlas_rebuilds, rebuilds, "the atlas stays");
        assert_eq!(harness.grid.stats().rows_rebuilt, 0, "no row is rebuilt");
        assert_eq!(harness.grid.stats().cursor_writes, 1, "the cursor is");
        // The same style again changes nothing, and going back is cheap too.
        harness.grid.set_blink_style(BlinkStyle::Expand);
        harness.grid.reset_stats();
        harness.frame();
        assert_eq!(harness.grid.stats().cursor_writes, 0);
        harness.grid.set_blink_style(BlinkStyle::Blink);
        harness.grid.reset_stats();
        harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
        assert_eq!(harness.grid.stats().cursor_writes, 1);
    }

    #[test]
    fn the_blink_style_does_not_change_a_cursor_at_full_size() {
        let mut harness = harness!(4, 12);
        harness.feed("Hi");
        let blink = harness.frame();
        harness.grid.set_blink_style(BlinkStyle::Expand);
        let expand = harness.frame();
        assert_eq!(blink.pixels, expand.pixels);
    }

    // --- notices (H7.8: R1 to R5, R11) ---

    fn cells_text(cells: &[char]) -> String {
        cells.iter().collect()
    }

    #[test]
    fn a_notice_has_a_space_on_each_side() {
        let (cells, wide) = notice_cells("Copied", 80).unwrap();
        assert_eq!(cells_text(&cells), " Copied ");
        assert!(wide.is_empty());
        assert_eq!(
            cells_text(&notice_cells("ctrl+a …", 80).unwrap().0),
            " ctrl+a … "
        );
    }

    #[test]
    fn a_long_notice_is_cut_with_an_ellipsis() {
        let long = "x".repeat(50);
        let (cells, _) = notice_cells(&long, 80).unwrap();
        assert_eq!(cells.len(), NOTICE_MAX_CELLS);
        assert_eq!(cells_text(&cells), format!(" {}… ", "x".repeat(29)));
        let (cells, _) = notice_cells(&long, 10).unwrap();
        assert_eq!(cells_text(&cells), format!(" {}… ", "x".repeat(7)));
        // What fits exactly is not cut.
        let (cells, _) = notice_cells(&"y".repeat(30), 80).unwrap();
        assert_eq!(cells_text(&cells), format!(" {} ", "y".repeat(30)));
        assert_eq!(notice_cells("Copied", 2), None);
        assert_eq!(cells_text(&notice_cells("Copied", 3).unwrap().0), " … ");
    }

    #[test]
    fn a_wide_character_of_a_notice_takes_two_cells() {
        let (cells, wide) = notice_cells("日本", 80).unwrap();
        assert_eq!(cells, [' ', '日', ' ', '本', ' ', ' ']);
        assert_eq!(wide, [1, 3]);
        // A wide character that does not fit before the ellipsis is left out whole.
        let (cells, wide) = notice_cells("ab日本", 6).unwrap();
        assert_eq!(cells_text(&cells), " ab… ");
        assert!(wide.is_empty());
        // Controls take no cell.
        assert_eq!(cells_text(&notice_cells("a\tb", 80).unwrap().0), " ab ");
    }

    #[test]
    fn a_notice_is_drawn_at_the_bottom_right_with_the_colors_swapped() {
        let mut harness = harness!(4, 20);
        harness.feed("hello");
        let before = harness.frame();
        harness.grid.set_notice(Some("Hi"));
        let frame = harness.frame();
        // ` Hi ` takes the last four cells of the last row.
        assert!(
            all_equal(&frame.cell(3, 16), FOREGROUND),
            "the space before"
        );
        assert!(all_equal(&frame.cell(3, 19), FOREGROUND), "the space after");
        for col in [17, 18] {
            let cell = frame.cell(3, col);
            assert!(cell.contains(&pixel(BACKGROUND)), "the ink of col {col}");
            assert!(cell.contains(&pixel(FOREGROUND)), "the back of col {col}");
        }
        // The rest of the window is as it was.
        for (row, col) in [(3, 15), (0, 0), (0, 1), (2, 19)] {
            assert_eq!(
                frame.cell(row, col),
                before.cell(row, col),
                "({row}, {col})"
            );
        }
    }

    #[test]
    fn taking_the_notice_away_shows_the_grid_without_rebuilding_rows() {
        let mut harness = harness!(4, 20);
        harness.feed("hello\r\n\r\n\r\nworld at the bottom");
        let before = harness.frame();
        harness.grid.reset_stats();
        harness.grid.set_notice(Some("Copied"));
        let shown = harness.frame();
        assert_ne!(shown.pixels, before.pixels);
        harness.grid.set_notice(None);
        let after = harness.frame();
        assert_eq!(after.pixels, before.pixels);
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
        assert_eq!(harness.terminal.rows(), 4, "the grid keeps its size");
    }

    #[test]
    fn a_notice_is_opaque_over_a_translucent_background() {
        let mut harness = harness!(4, 20);
        translucent(&mut harness, 0.5);
        harness.grid.set_notice(Some("Hi"));
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(3, 16), FOREGROUND));
        assert!(frame.cell(3, 17).iter().all(|p| p[3] == 255), "opaque");
        assert!(
            frame.cell(3, 10).iter().all(|p| p[3] < 255),
            "the rest is not"
        );
    }

    #[test]
    fn without_a_notice_there_is_no_buffer_and_nothing_is_written() {
        let mut harness = harness!(4, 20);
        harness.feed("hello");
        harness.frame();
        harness.frame();
        assert!(harness.grid.notice_buffer.is_none());
        assert_eq!(harness.grid.stats().notice_writes, 0);
        harness.grid.set_notice(Some("Hi"));
        harness.frame();
        harness.frame();
        assert_eq!(harness.grid.stats().notice_writes, 1, "once per change");
        harness.grid.set_notice(Some("Hi"));
        harness.frame();
        assert_eq!(harness.grid.stats().notice_writes, 1, "the same text");
        harness.grid.set_notice(None);
        harness.frame();
        assert!(
            harness.grid.notice_buffer.is_some(),
            "kept for the next one"
        );
        assert_eq!(harness.grid.notice_instances, 0);
    }

    #[test]
    fn the_notice_is_built_again_with_the_grid() {
        let mut harness = harness!(4, 20);
        harness.grid.set_notice(Some("Hi"));
        harness.frame();
        harness.grid.reset_stats();
        // An atlas reset (as a full atlas does) gives the glyphs other slots.
        harness.grid.atlas.reset();
        harness.grid.pane.force_all = true;
        let frame = harness.frame();
        assert_eq!(harness.grid.stats().notice_writes, 1);
        assert!(
            frame.cell(3, 17).contains(&pixel(BACKGROUND)),
            "still drawn"
        );
        // A bigger grid moves it to the new corner.
        harness.resize_grid(6, 30);
        let frame = harness.frame();
        assert!(all_equal(&frame.cell(5, 26), FOREGROUND));
        assert!(frame.cell(5, 27).contains(&pixel(BACKGROUND)));
        assert!(
            all_equal(&frame.cell(3, 16), BACKGROUND),
            "not where it was"
        );
    }

    // --- tab bar (H8.1: R4 to R7, R16) ---

    fn bar_harness(rows: usize, cols: usize) -> Option<Harness> {
        let harness = Harness::with_tab_bar(rows, cols, 36.0);
        if harness.is_none() {
            eprintln!("skipping: no GPU adapter or system font");
        }
        harness
    }

    /// The tabs as the bar places them in the harness.
    fn strip_of(harness: &Harness, count: usize, active: usize) -> bamboo_ui::TabStrip {
        bamboo_ui::TabStrip::layout(
            count,
            active,
            bamboo_ui::StripBar {
                width: harness.size.0 as f32,
                height: harness.bar as f32,
                cell: harness.metrics.width as f32,
                scale: SCALE as f32,
            },
            bamboo_ui::StripOptions::default(),
        )
    }

    /// The middle of a tab, just inside its top edge: above its text, past its border.
    fn inside(strip: &bamboo_ui::TabStrip, index: usize) -> (u32, u32) {
        let place = strip.tabs[index];
        ((place.x + strip.width / 2.0) as u32, 12)
    }

    /// Every pixel of the bar between `from` and `to` in x.
    fn bar_pixels(frame: &Frame, harness: &Harness, from: f32, to: f32) -> Vec<Pixel> {
        (0..harness.bar)
            .flat_map(|y| (from as u32..to as u32).map(move |x| (x, y)))
            .map(|(x, y)| frame.at(x, y))
            .collect()
    }

    fn bar_tint() -> Rgb {
        palette::mix(BACKGROUND, FOREGROUND, 20)
    }

    #[test]
    fn the_bar_is_at_least_as_tall_as_its_points_and_as_a_cell() {
        let Some(harness) = bar_harness(4, 60) else {
            return;
        };
        assert_eq!(harness.bar, 72, "36 points at a scale of 2");
        assert_eq!(harness.grid.grid_origin(), (16, 12 + 72));
        let Some(huge) = Font::load(40.0, SCALE).ok() else {
            return;
        };
        let cell = huge.cell_metrics().height;
        let Some(harness) = Harness::build(4, 60, huge, 36.0) else {
            return;
        };
        assert_eq!(harness.bar, cell.max(72));
    }

    #[test]
    fn the_sidebar_moves_the_grid_and_the_tab_bar_and_draws_its_entries() {
        let Some(mut harness) = bar_harness(16, 60) else {
            return;
        };
        harness.grid.set_sidebar(&harness.queue, 100.0);
        assert_eq!(
            harness.grid.sidebar_width(),
            200,
            "100 points at a scale of 2"
        );
        assert_eq!(harness.grid.grid_origin(), (200 + 16, 12 + 72));
        harness.grid.set_tab_bar(&["zsh", "vim"], 0);
        let entries = [
            SidebarEntry {
                label: "~".into(),
                icon: SIDEBAR_ICON_COLORS[5],
                activity: false,
            },
            SidebarEntry {
                label: "dev".into(),
                icon: SIDEBAR_ICON_COLORS[3],
                activity: false,
            },
        ];
        harness.grid.set_sidebar_entries(&entries, 0);
        let frame = harness.frame();
        let layout = harness.grid.sidebar_layout_of(2);
        assert_eq!(layout.entries.len(), 2);
        // As tall as the tabs: the bar of 72 less 8 above and below.
        let tab_height = (harness.bar - 2 * 8) as f32;
        assert!(
            layout
                .entries
                .iter()
                .all(|entry| entry.height == tab_height)
        );
        assert_eq!(
            layout.new_window.map(|button| button.height),
            Some(tab_height)
        );
        // Inside each card, right of its text: the active one has the background of the
        // terminal, the other one the color of the zone of the tabs.
        let inside = |rect: bamboo_ui::Rect| {
            (
                (rect.x + rect.width - 8.0) as u32,
                (rect.y + rect.height / 2.0) as u32,
            )
        };
        let (x, y) = inside(layout.entries[0]);
        assert_eq!(frame.at(x, y), pixel(BACKGROUND));
        let (x, y) = inside(layout.entries[1]);
        assert_eq!(frame.at(x, y), pixel(bar_tint()));
        // The corner of a card is round: its tip is the terminal.
        let card = layout.entries[1];
        assert_eq!(
            frame.at(card.x as u32, card.y as u32),
            pixel(BACKGROUND),
            "a round corner"
        );
        // The button that folds the sidebar: a square of the height of the tabs (56),
        // 6 points (12) left of the line of the sidebar, with no circle drawn around.
        assert_eq!(
            harness.grid.sidebar_toggle_rect(),
            Some([200.0 - 12.0 - 56.0, 8.0, 56.0, 56.0])
        );
        let left = harness.grid.tab_bar_left();
        assert_eq!(left, 200);
        assert_eq!(
            frame.at(132, 36),
            pixel(BACKGROUND),
            "no circle at its edge"
        );
        assert_eq!(
            frame.at(142, 36),
            pixel(BACKGROUND),
            "nothing around the icon"
        );
        // The window inside: an outline 28 × 22 in its middle, with its sidebar.
        let icon_x = 132 + (56 - 28) / 2;
        assert_eq!(frame.at(icon_x, 36), pixel(FOREGROUND), "its left side");
        assert_eq!(frame.at(icon_x + 9, 36), pixel(FOREGROUND), "the line");
        assert_eq!(frame.at(icon_x + 18, 36), pixel(BACKGROUND), "the window");
        // The tab bar starts after it: the inactive tab is the zone, at its place moved
        // that far to the right.
        let strip = bamboo_ui::TabStrip::layout(
            2,
            0,
            bamboo_ui::StripBar {
                width: (harness.size.0 - left) as f32,
                height: harness.bar as f32,
                cell: harness.metrics.width as f32,
                scale: SCALE as f32,
            },
            bamboo_ui::StripOptions::default(),
        );
        let (x, y) = inside_tab(&strip, 1);
        assert_eq!(frame.at(x + left, y), pixel(bar_tint()));
        let (x, y) = inside_tab(&strip, 0);
        assert_eq!(frame.at(x + left, y), pixel(BACKGROUND), "the active tab");
        // The line between the sidebar and the rest, top to bottom.
        let border = palette::mix(BACKGROUND, FOREGROUND, 102);
        for y in [0, harness.size.1 / 2, harness.size.1 - 1] {
            assert_eq!(frame.at(198, y), pixel(border), "the line at {y}");
        }
        assert_eq!(frame.at(196, harness.size.1 / 2), pixel(BACKGROUND));
        // The one along the bottom of the tab bar runs from it to the right edge, and
        // not into the sidebar.
        let bottom = harness.bar - 1;
        for x in [198, 400, harness.size.0 - 1] {
            assert_eq!(frame.at(x, bottom), pixel(border), "the line at {x}");
        }
        assert_eq!(frame.at(196, bottom), pixel(BACKGROUND), "the sidebar");
        assert_eq!(
            frame.at(400, harness.bar),
            pixel(BACKGROUND),
            "the terminal"
        );
        snapshot("sidebar", &frame);
    }

    fn inside_tab(strip: &bamboo_ui::TabStrip, index: usize) -> (u32, u32) {
        inside(strip, index)
    }

    #[test]
    fn a_peeking_sidebar_is_drawn_over_the_terminal_without_moving_it() {
        let Some(mut harness) = bar_harness(16, 60) else {
            return;
        };
        harness.grid.set_sidebar(&harness.queue, 36.0);
        harness.grid.set_tab_bar(&["zsh"], 0);
        let entries = [SidebarEntry {
            label: "dev".into(),
            icon: SIDEBAR_ICON_COLORS[3],
            activity: false,
        }];
        harness.grid.set_sidebar_entries(&entries, 0);
        let origin = harness.grid.grid_origin();
        let left = harness.grid.tab_bar_left();
        harness.frame();
        harness.grid.set_sidebar_overlay(Some(200.0));
        assert!(!harness.grid.pane.force_all, "the grid is not drawn again");
        assert_eq!(
            harness.grid.sidebar_width(),
            72,
            "it still moves the grid 72"
        );
        assert_eq!(harness.grid.sidebar_drawn_width(), 400);
        assert_eq!(harness.grid.grid_origin(), origin);
        assert_eq!(harness.grid.tab_bar_left(), left);
        // Its entries, its button and the clicks are placed in the width it is drawn with.
        let layout = harness.grid.sidebar_layout_of(1);
        assert!(layout.entries[0].width > layout.entries[0].height);
        assert!(harness.grid.sidebar_label_cells() >= 3, "room for a name");
        assert!(harness.grid.sidebar_toggle_rect().is_some());
        let frame = harness.frame();
        let border = palette::mix(BACKGROUND, FOREGROUND, 102);
        let middle = harness.bar + 200;
        assert_eq!(frame.at(399, middle), pixel(border), "its line, at 400");
        assert_eq!(
            frame.at(71, middle),
            pixel(BACKGROUND),
            "not the folded one"
        );
        harness.grid.set_sidebar_overlay(None);
        assert_eq!(harness.grid.sidebar_drawn_width(), 72);
        let frame = harness.frame();
        assert_eq!(frame.at(71, middle), pixel(border));
        assert_eq!(frame.at(399, middle), pixel(BACKGROUND));
    }

    #[test]
    fn the_scroll_of_the_sidebar_moves_its_entries() {
        let Some(mut harness) = bar_harness(16, 60) else {
            return;
        };
        harness.grid.set_sidebar(&harness.queue, 200.0);
        let entries: Vec<SidebarEntry> = (0..60)
            .map(|index| SidebarEntry {
                label: format!("w{index}"),
                icon: SIDEBAR_ICON_COLORS[3],
                activity: false,
            })
            .collect();
        harness.grid.set_sidebar_entries(&entries, 0);
        let before = harness.grid.sidebar_layout_of(60);
        assert!(before.max_scroll > 0.0, "60 entries do not fit");
        harness.grid.set_sidebar_scroll(before.step() * 2.0);
        let after = harness.grid.sidebar_layout_of(60);
        assert_eq!(after.scroll, before.step() * 2.0);
        assert_eq!(after.entries[5].y, before.entries[3].y);
        harness.grid.set_sidebar_scroll(1.0e6);
        assert_eq!(harness.grid.sidebar_layout_of(60).scroll, before.max_scroll);
    }

    #[test]
    fn a_folded_sidebar_leaves_the_buttons_of_the_window_out_of_the_tab_bar() {
        let Some(mut harness) = bar_harness(16, 60) else {
            return;
        };
        harness.grid.set_title_buttons(78.0);
        harness.grid.set_sidebar(&harness.queue, 200.0);
        assert_eq!(harness.grid.tab_bar_left(), 400, "the sidebar is wider");
        assert!(harness.grid.sidebar_toggle_rect().is_some());
        assert!(harness.grid.sidebar_label_cells() >= 3, "room for a name");
        harness.grid.set_sidebar(&harness.queue, 36.0);
        assert_eq!(harness.grid.sidebar_width(), 72);
        assert_eq!(harness.grid.sidebar_label_cells(), 0, "no room for a name");
        assert_eq!(
            harness.grid.tab_bar_left(),
            156,
            "78 points at a scale of 2"
        );
        // Folded, there is no room for the button that folds it: it is gone.
        assert_eq!(harness.grid.sidebar_toggle_rect(), None);
        // The grid starts after the sidebar all the same.
        assert_eq!(harness.grid.grid_origin().0, 72 + 16);
        harness.grid.set_tab_bar(&["zsh"], 0);
        let entries = [SidebarEntry {
            label: "dev".into(),
            icon: SIDEBAR_ICON_COLORS[3],
            activity: false,
        }];
        harness.grid.set_sidebar_entries(&entries, 0);
        let frame = harness.frame();
        // The line starts at the bottom of the tab bar, out of the way of the buttons,
        // where it meets the one along that bottom.
        let border = palette::mix(BACKGROUND, FOREGROUND, 102);
        assert_eq!(frame.at(71, harness.bar / 2), pixel(BACKGROUND));
        assert_eq!(frame.at(71, harness.bar - 2), pixel(border));
        assert_eq!(frame.at(71, harness.bar + 4), pixel(border));
        assert_eq!(frame.at(120, harness.bar - 1), pixel(border));
        assert_eq!(frame.at(60, harness.bar - 1), pixel(BACKGROUND));
        // The tab starts after the buttons: what is left of them in the row is clear.
        assert_eq!(frame.at(120, harness.bar / 2), pixel(BACKGROUND));
        // Folded, the entry is a square with its icon in the middle and no folder.
        let layout = harness.grid.sidebar_layout_of(1);
        let entry = layout.entries[0];
        assert_eq!(entry.width, entry.height);
        let icon = layout.icon(entry);
        assert_eq!(
            icon.x - entry.x,
            entry.x + entry.width - (icon.x + icon.width)
        );
        snapshot("sidebar-folded", &frame);
        harness.grid.set_title_buttons(0.0);
        assert_eq!(harness.grid.tab_bar_left(), 72, "full screen: no buttons");
        assert_eq!(harness.grid.sidebar_toggle_rect(), None, "nor room for it");
    }

    #[test]
    fn the_font_of_the_bars_keeps_its_size_when_the_terminal_changes_its() {
        let Some(mut harness) = bar_harness(16, 60) else {
            return;
        };
        let Ok(bar_font) = Font::load(16.0, SCALE) else {
            return;
        };
        let bar_cell = bar_font.cell_metrics();
        harness
            .grid
            .set_bar_font(&harness.device, &harness.queue, bar_font, 16.0);
        harness.grid.set_tab_bar(&["zsh", "vim"], 0);
        harness.frame();
        assert_eq!(harness.grid.bar_cell_metrics(), bar_cell);
        let height = harness.grid.tab_bar_height();
        let text = text_cell_of(&harness);
        // `cmd +` twice: the terminal grows, the bars do not.
        harness
            .grid
            .set_font_size(&harness.device, &harness.queue, 20.0);
        assert_ne!(harness.grid.cell_metrics(), harness.metrics);
        harness.frame();
        assert_eq!(harness.grid.bar_cell_metrics(), bar_cell);
        assert_eq!(harness.grid.tab_bar_height(), height);
        assert_eq!(text_cell_of(&harness), text);
        // The scale of the display does move it, from the same points.
        harness
            .grid
            .set_scale_factor(&harness.device, &harness.queue, 1.0);
        assert!(harness.grid.bar_cell_metrics().height < bar_cell.height);
    }

    /// The line of text of the sidebar, which comes from the cell of the font of the
    /// bars.
    fn text_cell_of(harness: &Harness) -> f32 {
        let layout = harness.grid.sidebar_layout_of(1);
        layout.new_window.map_or(0.0, |button| button.height)
    }

    #[test]
    fn without_a_bar_nothing_is_built_or_drawn() {
        let mut harness = harness!(4, 20);
        harness.grid.set_tab_bar(&["zsh"], 0);
        harness.frame();
        assert_eq!(harness.grid.tab_bar_height(), 0);
        assert_eq!(harness.grid.grid_origin(), harness.padding);
        assert!(harness.grid.bar_gpu.instances.is_none());
        assert_eq!(harness.grid.bar_gpu.count, 0);
    }

    #[test]
    fn the_grid_is_drawn_below_the_bar_as_it_was_without_it() {
        let mut plain = harness!(4, 60);
        let Some(mut barred) = bar_harness(4, 60) else {
            return;
        };
        barred.grid.set_tab_bar(&["zsh"], 0);
        let without = plain.frame_after("hello\r\nworld");
        let with = barred.frame_after("hello\r\nworld");
        for (row, col) in [(0, 0), (0, 4), (1, 2), (3, 59)] {
            assert_eq!(
                with.cell(row, col),
                without.cell(row, col),
                "({row}, {col})"
            );
        }
    }

    #[test]
    fn the_active_tab_is_rounded_with_a_border_and_the_others_are_the_bar() {
        let Some(mut harness) = bar_harness(4, 60) else {
            return;
        };
        harness.grid.set_tab_bar(&["zsh", "vim"], 0);
        harness
            .grid
            .set_tab_shortcuts(&[Some("⌘1".into()), Some("⌘2".into())]);
        let frame = harness.frame();
        let strip = strip_of(&harness, 2, 0);
        let (x, y) = inside(&strip, 0);
        assert_eq!(frame.at(x, y), pixel(BACKGROUND));
        let (x1, y1) = inside(&strip, 1);
        assert_eq!(frame.at(x1, y1), pixel(bar_tint()));
        // The border: 1 point along the top edge of the tab, 4 points below the top,
        // where the zone of the tabs starts too.
        let border = palette::mix(BACKGROUND, FOREGROUND, 102);
        assert_eq!(frame.at(x, 8), pixel(border));
        assert_eq!(frame.at(x, 9), pixel(border));
        assert_eq!(frame.at(x1, 8), pixel(bar_tint()), "no border");
        // The end is round: its very tip is out of it, and out of the round zone of the
        // tabs too, so it is the terminal. The rectangle starts a point of gap after the
        // tab.
        let left = strip.tabs[0].x as u32 + 2;
        assert_eq!(frame.at(left, 8), pixel(BACKGROUND));
        // The zone of the tabs is round as well: the corner of the bar is the terminal.
        assert_eq!(frame.at(0, 0), pixel(BACKGROUND));
        assert_eq!(
            frame.at(harness.size.0 - 1, harness.bar - 3),
            pixel(BACKGROUND)
        );
        // Along the bottom of the bar, the line of the borders, 1 point thick.
        assert_eq!(frame.at(harness.size.0 - 1, harness.bar - 1), pixel(border));
        assert_eq!(frame.at(0, harness.bar - 2), pixel(border));
        assert_eq!(frame.at(0, harness.bar - 3), pixel(BACKGROUND));
        assert_eq!(frame.at(left, 36), pixel(border), "the straight side");
        // The title of the active tab in the text color, the other one dimmer.
        let place = |index: usize| strip.tabs[index];
        let title = |index: usize| {
            let middle = place(index).x + strip.width / 2.0;
            bar_pixels(&frame, &harness, middle - 30.0, middle + 30.0)
        };
        assert!(title(0).contains(&pixel(FOREGROUND)));
        assert!(!title(1).contains(&pixel(FOREGROUND)));
        assert!(
            title(1).iter().any(|p| *p != pixel(bar_tint())),
            "vim is drawn"
        );
        // The `+` at the right of the bar.
        let button = strip.new_tab.unwrap();
        assert!(
            bar_pixels(&frame, &harness, button.start, button.end).contains(&pixel(FOREGROUND))
        );
        snapshot("tab_bar", &frame);
    }

    #[test]
    fn a_scrolled_bar_keeps_the_active_tab_at_the_edge_over_its_stack() {
        let Some(mut harness) = bar_harness(4, 60) else {
            return;
        };
        let names: Vec<String> = (1..=20).map(|n| format!("tab {n}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let shortcuts: Vec<Option<String>> = (1..=20)
            .map(|n| (n <= 9).then(|| format!("⌘{n}")))
            .collect();
        harness.grid.set_tab_bar(&names, 2);
        harness.grid.set_tab_shortcuts(&shortcuts);
        let options = bamboo_ui::StripOptions {
            scroll: 1500.0,
            ..bamboo_ui::StripOptions::default()
        };
        harness.grid.set_tab_strip(options);
        harness.grid.set_tab_hover(Some(TabHover {
            index: 6,
            close: false,
        }));
        let frame = harness.frame();
        let strip = bamboo_ui::TabStrip::layout(
            20,
            2,
            bamboo_ui::StripBar {
                width: harness.size.0 as f32,
                height: harness.bar as f32,
                cell: harness.metrics.width as f32,
                scale: SCALE as f32,
            },
            options,
        );
        let active = strip.tabs[2];
        assert_eq!(active.stack, Some(bamboo_ui::Stack::Left));
        let (x, y) = inside(&strip, 2);
        assert_eq!(
            frame.at(x, y),
            pixel(BACKGROUND),
            "the active tab, held at the edge"
        );
        snapshot("tab_bar_scrolled", &frame);
    }

    #[test]
    fn the_pointer_over_a_tab_shows_its_close_button() {
        let Some(mut harness) = bar_harness(4, 60) else {
            return;
        };
        harness.grid.set_tab_bar(&["zsh", "vim"], 0);
        let strip = strip_of(&harness, 2, 0);
        let close = strip.close_button(&strip.tabs[1]);
        // The rows of the text, inside the zone of the tabs.
        let rows = harness.bar / 4..harness.bar * 3 / 4;
        let at_close = |harness: &mut Harness| {
            let frame = harness.frame();
            rows.clone()
                .flat_map(|y| (close.start as u32..close.end as u32).map(move |x| (x, y)))
                .any(|(x, y)| frame.at(x, y) != pixel(bar_tint()))
        };
        assert!(!at_close(&mut harness));
        harness.grid.set_tab_hover(Some(TabHover {
            index: 1,
            close: false,
        }));
        assert!(at_close(&mut harness));
        harness.grid.set_tab_hover(Some(TabHover {
            index: 1,
            close: true,
        }));
        assert!(at_close(&mut harness));
        snapshot("tab_bar_hover", &harness.frame());
        harness.grid.set_tab_hover(None);
        assert!(!at_close(&mut harness));
    }

    #[test]
    fn changing_the_active_tab_rebuilds_the_bar_and_no_row() {
        let Some(mut harness) = bar_harness(4, 60) else {
            return;
        };
        harness.grid.set_tab_bar(&["zsh", "zsh"], 0);
        harness.frame_after("hello");
        harness.grid.reset_stats();
        harness.grid.set_tab_bar(&["zsh", "zsh"], 0);
        harness.frame();
        assert_eq!(harness.grid.stats().tab_bar_writes, 0, "nothing changed");
        harness.grid.set_tab_bar(&["zsh", "zsh"], 1);
        let frame = harness.frame();
        assert_eq!(harness.grid.stats().tab_bar_writes, 1);
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
        let strip = strip_of(&harness, 2, 1);
        let (x, y) = inside(&strip, 0);
        assert_eq!(frame.at(x, y), pixel(bar_tint()));
        let (x, y) = inside(&strip, 1);
        assert_eq!(frame.at(x, y), pixel(BACKGROUND));
    }

    #[test]
    fn a_wider_window_rebuilds_the_bar_and_the_button_follows_the_edge() {
        let Some(mut harness) = bar_harness(4, 40) else {
            return;
        };
        harness.grid.set_tab_bar(&["zsh"], 0);
        harness.frame();
        let capacity = harness.grid.bar_gpu.capacity;
        harness.grid.reset_stats();
        harness.resize_grid(4, 80);
        let frame = harness.frame();
        assert_eq!(harness.grid.stats().tab_bar_writes, 1);
        assert_eq!(harness.grid.bar_gpu.capacity, capacity, "the buffer stays");
        let button = strip_of(&harness, 1, 0).new_tab.unwrap();
        assert!(button.end > harness.size.0 as f32 - 20.0);
        assert!(
            bar_pixels(&frame, &harness, button.start, button.end).contains(&pixel(FOREGROUND))
        );
    }

    #[test]
    fn the_bar_is_built_again_after_the_atlas_is_emptied() {
        let Some(mut harness) = bar_harness(4, 60) else {
            return;
        };
        harness.grid.set_tab_bar(&["zsh"], 0);
        let before = harness.frame();
        harness.grid.reset_stats();
        harness.grid.atlas.reset();
        harness.grid.pane.force_all = true;
        let after = harness.frame();
        assert_eq!(harness.grid.stats().tab_bar_writes, 1);
        assert_eq!(after.pixels, before.pixels);
    }

    #[test]
    fn a_tab_with_activity_has_a_line_along_the_bottom_of_the_bar() {
        let Some(mut harness) = bar_harness(4, 60) else {
            return;
        };
        let red = Rgb::from_hex(0xff0000);
        harness.grid.set_tab_bar(&["zsh", "vim"], 0);
        harness.grid.set_tab_activity(&[false, true]);
        harness.grid.set_tab_activity_color(red);
        let frame = harness.frame();
        let line = activity_line_height(harness.grid.settings.scale_factor);
        let strip = strip_of(&harness, 2, 0);
        let (x, _) = inside(&strip, 1);
        for y in 0..harness.bar {
            let expected = y >= harness.bar - line;
            assert_eq!(frame.at(x, y) == pixel(red), expected, "{y}");
        }
        let (x0, _) = inside(&strip, 0);
        assert_ne!(frame.at(x0, harness.bar - 1), pixel(red));
        harness.grid.set_tab_activity(&[false, false]);
        let frame = harness.frame();
        assert_ne!(frame.at(x, harness.bar - 1), pixel(red));
    }

    #[test]
    fn the_activity_line_is_two_points_and_never_less_than_a_pixel() {
        assert_eq!(activity_line_height(1.0), 2);
        assert_eq!(activity_line_height(2.0), 4);
        assert_eq!(activity_line_height(0.2), 1);
    }

    #[test]
    fn with_a_translucent_background_the_whole_bar_is_more_opaque_than_the_terminal() {
        let Some(mut harness) = bar_harness(4, 60) else {
            return;
        };
        harness.grid.set_tab_bar(&["zsh", "vim"], 0);
        translucent(&mut harness, 0.5);
        let frame = harness.frame();
        let empty = frame.cell(2, 10)[0][3];
        let strip = strip_of(&harness, 2, 0);
        let (x, y) = inside(&strip, 0);
        assert_eq!(frame.at(x, y)[3], 191, "the active tab");
        let (x, y) = inside(&strip, 1);
        assert_eq!(frame.at(x, y)[3], 191, "the rest of the bar");
        assert!(empty < 191);
    }

    #[test]
    fn invalidating_draws_every_row_and_the_cursor_again() {
        let mut harness = harness!(4, 20);
        harness.frame_after("hello");
        harness.grid.reset_stats();
        harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 0);
        harness.grid.invalidate();
        harness.frame();
        assert_eq!(harness.grid.stats().rows_rebuilt, 4);
        assert_eq!(harness.grid.stats().cursor_writes, 1);
    }
}

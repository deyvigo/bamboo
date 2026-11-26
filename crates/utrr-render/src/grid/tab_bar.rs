//! The tab bar above the grid: one quad as tall as the bar for each column, in the color
//! of what is there, and the cells of the titles centered over them. It is drawn with the
//! shader of the grid, from the uniform blocks of [`Layer::BarBackground`] and
//! [`Layer::BarText`].

use utrr_font::{CellGlyphs, FaceStyle, ShapeHints};
use utrr_ui::TabStrip;

use super::{
    CellInstance, GridRenderer, INSTANCE_SIZE, Layer, alpha_byte, fit_cells, pack_color,
    pack_color_alpha, veil_alpha,
};
use crate::Rgb;
use crate::atlas::BLANK_SLOT;
use crate::palette;

/// Share of the text color mixed into the background of the bar, out of 256 (8 %).
const BAR_TINT: u32 = 20;
/// Share of the text color mixed into the background for the titles of the tabs that are
/// not active, out of 256 (60 %).
const INACTIVE_TEXT: u32 = 154;
/// What separates two tabs that are not active.
const SEPARATOR: char = '│';

/// What the bar shows and the GPU buffers it is drawn from, which exist once there is a
/// bar to draw.
#[derive(Debug, Default)]
pub(super) struct TabBar {
    labels: Vec<String>,
    active: usize,
    dirty: bool,
    /// One instance per column of the bar.
    pub(super) background: Option<wgpu::Buffer>,
    /// One instance per cell with a glyph.
    pub(super) text: Option<wgpu::Buffer>,
    /// Instances each buffer holds.
    pub(super) capacity: usize,
    pub(super) background_instances: u32,
    pub(super) text_instances: u32,
}

impl TabBar {
    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }
}

/// The colors of the bar, packed for the instances.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BarColors {
    /// The bar, the tabs that are not active and the `+`.
    pub bar: u32,
    /// The active tab: the background of the terminal, as translucent as its empty cells.
    pub active: u32,
    /// The title of the active tab and the `+`.
    pub text: u32,
    /// The titles of the other tabs and the separators.
    pub dim: u32,
}

impl BarColors {
    /// The colors for a terminal of `background` and `foreground` with `opacity`. They do
    /// not follow a reversed screen: the bar belongs to the window, not to the program.
    pub fn new(background: Rgb, foreground: Rgb, opacity: f32) -> Self {
        Self {
            bar: pack_color_alpha(
                palette::mix(background, foreground, BAR_TINT),
                alpha_byte(opacity),
            ),
            active: pack_color_alpha(background, veil_alpha(opacity, false)),
            text: pack_color(foreground),
            dim: pack_color(palette::mix(background, foreground, INACTIVE_TEXT)),
        }
    }
}

/// Cells of text that start at a column of the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct TextRun {
    pub start: usize,
    pub chars: Vec<char>,
    /// The cells of `chars` that start a wide character.
    pub wide: Vec<usize>,
    pub fg: u32,
}

/// What a bar of `columns` cells shows: the background of each column, and the text. Each
/// tab is its title, cut to fit, in all its cells but the last, which holds the separator
/// between two tabs that are not active.
pub(crate) fn bar_layout(
    labels: &[String],
    active: usize,
    columns: usize,
    colors: BarColors,
) -> (Vec<u32>, Vec<TextRun>) {
    let strip = TabStrip::layout(labels.len(), columns);
    let mut backgrounds = vec![colors.bar; columns];
    let mut runs = Vec::new();
    for (index, span) in strip.tabs.iter().enumerate() {
        let is_active = index == active;
        if is_active {
            backgrounds[span.start..span.end()].fill(colors.active);
        }
        if let Some((chars, wide)) = fit_cells(&labels[index], span.width - 1) {
            runs.push(TextRun {
                start: span.start,
                chars,
                wide,
                fg: if is_active { colors.text } else { colors.dim },
            });
        }
        let next = index + 1;
        if !is_active && next < strip.tabs.len() && next != active {
            runs.push(TextRun {
                start: span.end() - 1,
                chars: vec![SEPARATOR],
                wide: Vec::new(),
                fg: colors.dim,
            });
        }
    }
    if let Some(span) = strip.new_tab {
        runs.push(TextRun {
            start: span.start,
            chars: vec![' ', '+', ' '],
            wide: Vec::new(),
            fg: colors.text,
        });
    }
    (backgrounds, runs)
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

    /// Builds the instances of the bar into its buffers, which grow only when the window
    /// is wider than they hold.
    pub(super) fn write_tab_bar(&mut self, queue: &wgpu::Queue) {
        self.tab_bar.dirty = false;
        self.tab_bar.background_instances = 0;
        self.tab_bar.text_instances = 0;
        if self.tab_bar_height() == 0 {
            return;
        }
        let width = self.font.cell_metrics().width.max(1);
        let columns = self.surface_size.0.div_ceil(width) as usize;
        if columns == 0 {
            return;
        }
        let colors = BarColors::new(
            self.settings.background,
            self.settings.foreground,
            self.settings.opacity,
        );
        let (backgrounds, runs) =
            bar_layout(&self.tab_bar.labels, self.tab_bar.active, columns, colors);

        let mut background_bytes = vec![0u8; columns * INSTANCE_SIZE];
        for (col, &bg) in backgrounds.iter().enumerate() {
            CellInstance {
                col: col as u16,
                row: 0,
                glyph: BLANK_SLOT,
                fg: bg,
                bg,
                decoration: 0,
            }
            .write(&mut background_bytes[col * INSTANCE_SIZE..(col + 1) * INSTANCE_SIZE]);
        }

        let mut text_bytes = Vec::with_capacity(columns * INSTANCE_SIZE);
        let mut glyphs = Vec::new();
        let mut instance = [0u8; INSTANCE_SIZE];
        for run in &runs {
            let hints = ShapeHints {
                wide: &run.wide,
                ..ShapeHints::default()
            };
            self.font
                .shape(&run.chars, FaceStyle::REGULAR, hints, &mut glyphs);
            glyphs.resize(run.chars.len(), CellGlyphs::default());
            for (offset, (&ch, cell)) in run.chars.iter().zip(&glyphs).enumerate() {
                let col = run.start + offset;
                // The background layer already paints the blank cells.
                if ch == ' ' || col >= columns {
                    continue;
                }
                // A full atlas leaves the glyph blank: the bar never empties it.
                let glyph = self
                    .glyph_slot(queue, cell, FaceStyle::REGULAR, true)
                    .unwrap_or(BLANK_SLOT);
                CellInstance {
                    col: col as u16,
                    row: 0,
                    glyph,
                    fg: run.fg,
                    bg: backgrounds[col],
                    decoration: 0,
                }
                .write(&mut instance);
                text_bytes.extend_from_slice(&instance);
            }
        }

        if self.tab_bar.capacity < columns || self.tab_bar.background.is_none() {
            let create = |label| {
                self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some(label),
                    size: (columns * INSTANCE_SIZE) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                })
            };
            self.tab_bar.background = Some(create("tab bar background"));
            self.tab_bar.text = Some(create("tab bar text"));
            self.tab_bar.capacity = columns;
        }
        if let (Some(background), Some(text)) = (&self.tab_bar.background, &self.tab_bar.text) {
            queue.write_buffer(background, 0, &background_bytes);
            if !text_bytes.is_empty() {
                queue.write_buffer(text, 0, &text_bytes);
            }
        }
        self.tab_bar.background_instances = columns as u32;
        self.tab_bar.text_instances = (text_bytes.len() / INSTANCE_SIZE) as u32;
        #[cfg(test)]
        {
            self.stats.tab_bar_writes += 1;
        }
    }

    /// Draws the background of the bar and then its text, each from its uniform block.
    pub(super) fn draw_tab_bar(&self, pass: &mut wgpu::RenderPass<'_>) {
        let layers = [
            (
                Layer::BarBackground,
                &self.tab_bar.background,
                self.tab_bar.background_instances,
            ),
            (
                Layer::BarText,
                &self.tab_bar.text,
                self.tab_bar.text_instances,
            ),
        ];
        for (layer, buffer, instances) in layers {
            if let Some(buffer) = buffer
                && instances > 0
            {
                pass.set_bind_group(0, &self.bind_group, &[self.layer_offset(layer)]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..6, 0..instances);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COLORS: BarColors = BarColors {
        bar: 1,
        active: 2,
        text: 3,
        dim: 4,
    };

    fn labels(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn text(run: &TextRun) -> String {
        run.chars.iter().collect()
    }

    #[test]
    fn the_active_tab_has_the_terminal_background_and_the_rest_the_bar() {
        let (backgrounds, _) = bar_layout(&labels(&["zsh", "zsh"]), 1, 60, COLORS);
        assert!(backgrounds[..24].iter().all(|&bg| bg == COLORS.bar));
        assert!(backgrounds[24..48].iter().all(|&bg| bg == COLORS.active));
        assert!(backgrounds[48..].iter().all(|&bg| bg == COLORS.bar));
    }

    #[test]
    fn titles_start_at_their_tab_and_the_button_follows_the_last_one() {
        let (_, runs) = bar_layout(&labels(&["zsh", "vim"]), 0, 60, COLORS);
        assert_eq!(runs.len(), 3);
        assert_eq!(
            (runs[0].start, text(&runs[0]), runs[0].fg),
            (0, " zsh ".into(), 3)
        );
        assert_eq!(
            (runs[1].start, text(&runs[1]), runs[1].fg),
            (24, " vim ".into(), 4)
        );
        assert_eq!((runs[2].start, text(&runs[2])), (48, " + ".into()));
    }

    #[test]
    fn a_long_title_is_cut_with_an_ellipsis_inside_its_tab() {
        let long = "a".repeat(40);
        let (_, runs) = bar_layout(&labels(&[&long]), 0, 60, COLORS);
        assert_eq!(runs[0].chars.len(), 23);
        assert_eq!(runs[0].chars[21], '…');
    }

    #[test]
    fn only_two_tabs_that_are_not_active_have_a_separator() {
        let (_, runs) = bar_layout(&labels(&["a", "b", "c", "d"]), 1, 100, COLORS);
        let separators: Vec<usize> = runs
            .iter()
            .filter(|run| run.chars == [SEPARATOR])
            .map(|run| run.start)
            .collect();
        // Between c and d only: a is next to the active b, and d is the last.
        assert_eq!(separators, [3 * 24 - 1]);
    }

    #[test]
    fn the_bar_follows_the_opacity_and_the_active_tab_the_empty_cells() {
        let background = Rgb::from_hex(0x000000);
        let foreground = Rgb::from_hex(0xffffff);
        let opaque = BarColors::new(background, foreground, 1.0);
        assert_eq!(opaque.bar >> 24, 255);
        assert_eq!(opaque.active >> 24, 255);
        assert_eq!(opaque.bar & 0xff, 19, "8 % of the text over the background");
        let translucent = BarColors::new(background, foreground, 0.5);
        assert_eq!(translucent.bar >> 24, 128);
        assert_eq!(translucent.active >> 24, 0, "the window color is the veil");
    }
}

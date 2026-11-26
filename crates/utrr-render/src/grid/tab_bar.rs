//! The tab bar above the grid: one quad as tall as the bar for each column, in the color
//! of what is there, and the cells of the titles centered over them. It is drawn with the
//! shader of the grid, from the uniform blocks of [`Layer::BarBackground`] and
//! [`Layer::BarText`].

use utrr_font::{CellGlyphs, FaceStyle, ShapeHints};
use utrr_ui::{Span, StripOptions, TabStrip};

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

/// The name of a tab being edited in the bar: the text of its label, with a cursor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TabEdit {
    /// The tab whose label is the text being edited.
    pub index: usize,
    /// The cursor, in characters of the label.
    pub cursor: usize,
    /// All the text is selected: it shows selected and without a cursor.
    pub selected: bool,
}

/// What the bar shows and the GPU buffers it is drawn from, which exist once there is a
/// bar to draw.
#[derive(Debug, Default)]
pub(super) struct TabBar {
    labels: Vec<String>,
    active: usize,
    edit: Option<TabEdit>,
    /// The narrowest a tab gets and the first one shown when they do not all fit.
    strip: StripOptions,
    dirty: bool,
    /// One instance per column of the bar.
    pub(super) background: Option<wgpu::Buffer>,
    /// One instance per cell with a glyph.
    pub(super) text: Option<wgpu::Buffer>,
    /// Instances each buffer holds.
    pub(super) capacity: usize,
    pub(super) background_instances: u32,
    pub(super) text_instances: u32,
    /// Which tabs have the line of activity, and its color.
    activity: Vec<bool>,
    activity_color: Option<Rgb>,
    /// One instance per column with the line, created with the first line.
    pub(super) line: Option<wgpu::Buffer>,
    pub(super) line_capacity: usize,
    pub(super) line_instances: u32,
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
    /// Text over `text` or `dim`: the cursor and the selection of a name being edited.
    pub inverse: u32,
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
            inverse: pack_color(background),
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

/// The part of a text being edited that fits in `room` cells with its cursor: the
/// characters shown with their widths, and the cell of the cursor among them. The text
/// shows from its start when the cursor fits; otherwise from the first character that
/// leaves the cursor in. The cursor at the end takes a cell of its own.
pub(crate) fn edit_view(text: &str, cursor: usize, room: usize) -> (Vec<(char, usize)>, usize) {
    use unicode_width::UnicodeWidthChar;
    let chars: Vec<(char, usize)> = text
        .chars()
        .map(|ch| (ch, ch.width().unwrap_or(1).clamp(1, 2)))
        .collect();
    let cursor = cursor.min(chars.len());
    let cursor_width = chars.get(cursor).map_or(1, |(_, width)| *width);
    let mut start = 0;
    let cells = |start: usize| -> usize {
        chars[start..cursor]
            .iter()
            .map(|(_, width)| width)
            .sum::<usize>()
            + cursor_width
    };
    while start < cursor && cells(start) > room {
        start += 1;
    }
    let mut shown = Vec::new();
    let mut used = 0;
    for &(ch, width) in &chars[start..] {
        if used + width > room {
            break;
        }
        shown.push((ch, width));
        used += width;
    }
    let cursor_cell = chars[start..cursor].iter().map(|(_, width)| width).sum();
    (shown, cursor_cell)
}

/// The cells of the tab being edited at `start`, with `room` cells for its text.
fn edit_runs(
    text: &str,
    edit: TabEdit,
    start: usize,
    room: usize,
    colors: BarColors,
    backgrounds: &mut [u32],
    runs: &mut Vec<TextRun>,
) {
    let (shown, cursor_cell) = edit_view(text, edit.cursor, room);
    let mut chars = Vec::new();
    let mut wide = Vec::new();
    for &(ch, width) in &shown {
        if width == 2 {
            wide.push(chars.len());
        }
        chars.push(ch);
        if width == 2 {
            chars.push(' ');
        }
    }
    let first = start + 1;
    let fg = if edit.selected {
        let end = (first + chars.len()).min(backgrounds.len());
        backgrounds[first.min(end)..end].fill(colors.dim);
        colors.inverse
    } else {
        colors.text
    };
    if !chars.is_empty() {
        runs.push(TextRun {
            start: first,
            chars: chars.clone(),
            wide: wide.clone(),
            fg,
        });
    }
    if edit.selected {
        return;
    }
    let col = first + cursor_cell;
    let under = chars.get(cursor_cell).copied();
    let width = if wide.contains(&cursor_cell) { 2 } else { 1 };
    let end = (col + width).min(backgrounds.len());
    if col < end {
        backgrounds[col..end].fill(colors.text);
    }
    if let Some(ch) = under.filter(|ch| *ch != ' ') {
        runs.push(TextRun {
            start: col,
            chars: if width == 2 { vec![ch, ' '] } else { vec![ch] },
            wide: if width == 2 { vec![0] } else { Vec::new() },
            fg: colors.inverse,
        });
    }
}

/// The columns of a bar of `columns` cells under which the line of activity goes: every
/// column of each tab marked in `activity`.
pub(crate) fn activity_columns(
    activity: &[bool],
    columns: usize,
    options: StripOptions,
) -> Vec<usize> {
    TabStrip::layout(activity.len(), columns, options)
        .shown()
        .filter(|(index, _)| activity[*index])
        .flat_map(|(_, span)| span.start..span.end().min(columns))
        .collect()
}

/// The text of an arrow of the bar: in the color of the text when it scrolls, dim when
/// there is nothing more on its side.
fn arrow_run(span: Option<Span>, arrow: char, enabled: bool, colors: BarColors) -> Option<TextRun> {
    span.map(|span| TextRun {
        start: span.start,
        chars: vec![' ', arrow, ' '],
        wide: Vec::new(),
        fg: if enabled { colors.text } else { colors.dim },
    })
}

/// What a bar of `columns` cells shows: the background of each column, and the text. Each
/// tab is its title, cut to fit, in all its cells but the last, which holds the separator
/// between two tabs that are not active. The tab of `edit` shows its label as a field.
/// With more tabs than fit, the arrows are at the sides and the tabs from the offset of
/// `options` are shown.
pub(crate) fn bar_layout(
    labels: &[String],
    active: usize,
    edit: Option<TabEdit>,
    columns: usize,
    options: StripOptions,
    colors: BarColors,
) -> (Vec<u32>, Vec<TextRun>) {
    let strip = TabStrip::layout(labels.len(), columns, options);
    let mut backgrounds = vec![colors.bar; columns];
    let mut runs = Vec::new();
    let last_shown = strip.first + strip.tabs.len();
    for (index, span) in strip.shown() {
        let is_active = index == active;
        let editing = edit.filter(|edit| edit.index == index);
        if is_active || editing.is_some() {
            backgrounds[span.start..span.end()].fill(colors.active);
        }
        if let Some(edit) = editing {
            if span.width >= 4 {
                let room = span.width - 3;
                edit_runs(
                    &labels[index],
                    edit,
                    span.start,
                    room,
                    colors,
                    &mut backgrounds,
                    &mut runs,
                );
            }
        } else if let Some((chars, wide)) = fit_cells(&labels[index], span.width - 1) {
            runs.push(TextRun {
                start: span.start,
                chars,
                wide,
                fg: if is_active { colors.text } else { colors.dim },
            });
        }
        let next = index + 1;
        let plain = |tab: usize| tab != active && edit.is_none_or(|edit| edit.index != tab);
        if plain(index) && next < last_shown && plain(next) {
            runs.push(TextRun {
                start: span.end() - 1,
                chars: vec![SEPARATOR],
                wide: Vec::new(),
                fg: colors.dim,
            });
        }
    }
    runs.extend(arrow_run(
        strip.scroll_left,
        '‹',
        strip.can_scroll_left(),
        colors,
    ));
    runs.extend(arrow_run(
        strip.scroll_right,
        '›',
        strip.can_scroll_right(),
        colors,
    ));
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

    /// How narrow the tabs get and which one is shown first when they do not all fit.
    pub fn set_tab_strip(&mut self, options: StripOptions) {
        if self.tab_bar.strip != options {
            self.tab_bar.strip = options;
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
        let (backgrounds, runs) = bar_layout(
            &self.tab_bar.labels,
            self.tab_bar.active,
            self.tab_bar.edit,
            columns,
            self.tab_bar.strip,
            colors,
        );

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
        self.write_activity_line(queue, columns);
        #[cfg(test)]
        {
            self.stats.tab_bar_writes += 1;
        }
    }

    /// Builds the instances of the line of activity, if any tab has it. Its buffer is
    /// created with the first line and grows only when the window is wider than it holds.
    fn write_activity_line(&mut self, queue: &wgpu::Queue, columns: usize) {
        self.tab_bar.line_instances = 0;
        let marked = activity_columns(&self.tab_bar.activity, columns, self.tab_bar.strip);
        if marked.is_empty() {
            return;
        }
        let color = pack_color(
            self.tab_bar
                .activity_color
                .unwrap_or(self.settings.foreground),
        );
        let mut bytes = vec![0u8; marked.len() * INSTANCE_SIZE];
        for (instance, &col) in bytes
            .as_chunks_mut::<INSTANCE_SIZE>()
            .0
            .iter_mut()
            .zip(&marked)
        {
            CellInstance {
                col: col as u16,
                row: 0,
                glyph: BLANK_SLOT,
                fg: color,
                bg: color,
                decoration: 0,
            }
            .write(instance);
        }
        if self.tab_bar.line_capacity < columns || self.tab_bar.line.is_none() {
            self.tab_bar.line = Some(self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("tab bar activity line"),
                size: (columns * INSTANCE_SIZE) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
            self.tab_bar.line_capacity = columns;
        }
        if let Some(line) = &self.tab_bar.line {
            queue.write_buffer(line, 0, &bytes);
        }
        self.tab_bar.line_instances = marked.len() as u32;
    }

    /// Draws the background of the bar, then its text and its lines of activity, each from
    /// its uniform block.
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
            (
                Layer::BarLine,
                &self.tab_bar.line,
                self.tab_bar.line_instances,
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
        inverse: 5,
    };

    /// The bar with the tabs at 8 cells at least, as it was before `tab-min-width`.
    const NARROW: StripOptions = StripOptions {
        min_width: 8,
        offset: 0,
    };

    fn layout(names: &[&str], active: usize, columns: usize) -> (Vec<u32>, Vec<TextRun>) {
        bar_layout(&labels(names), active, None, columns, NARROW, COLORS)
    }

    fn editing(name: &str, cursor: usize, selected: bool) -> (Vec<u32>, Vec<TextRun>) {
        let edit = TabEdit {
            index: 0,
            cursor,
            selected,
        };
        bar_layout(&labels(&[name, "b"]), 0, Some(edit), 60, NARROW, COLORS)
    }

    #[test]
    fn the_line_of_activity_covers_every_column_of_the_marked_tabs() {
        assert_eq!(
            activity_columns(&[false, true, false], 100, NARROW),
            (24..48).collect::<Vec<_>>()
        );
        let both: Vec<usize> = (0..24).chain(48..72).collect();
        assert_eq!(activity_columns(&[true, false, true], 100, NARROW), both);
        assert!(activity_columns(&[false, false], 100, NARROW).is_empty());
        assert!(activity_columns(&[], 100, NARROW).is_empty());
    }

    #[test]
    fn the_line_of_activity_follows_its_tab_when_the_bar_scrolls() {
        let mut activity = vec![false; 20];
        activity[5] = true;
        // 83 columns at 12 cells: six tabs from column 3, after the left arrow.
        let at = |offset| {
            activity_columns(
                &activity,
                83,
                StripOptions {
                    min_width: 12,
                    offset,
                },
            )
        };
        assert_eq!(at(0), (63..75).collect::<Vec<_>>(), "the sixth shown");
        assert_eq!(at(4), (15..27).collect::<Vec<_>>(), "the second shown");
        assert!(at(6).is_empty(), "scrolled out on the left");
    }

    #[test]
    fn a_bar_with_more_tabs_than_fit_has_arrows_dim_at_its_ends() {
        let names: Vec<String> = (0..20).map(|index| format!("t{index}")).collect();
        let options = |offset| StripOptions {
            min_width: 12,
            offset,
        };
        let arrow = |runs: &[TextRun], ch: char| {
            runs.iter()
                .find(|run| run.chars.contains(&ch))
                .map(|run| (run.start, run.fg))
        };
        let (_, runs) = bar_layout(&names, 0, None, 83, options(0), COLORS);
        assert_eq!(arrow(&runs, '‹'), Some((0, COLORS.dim)));
        assert_eq!(arrow(&runs, '›'), Some((75, COLORS.text)));
        let (backgrounds, runs) = bar_layout(&names, 15, None, 83, options(99), COLORS);
        assert_eq!(arrow(&runs, '‹'), Some((0, COLORS.text)));
        assert_eq!(arrow(&runs, '›'), Some((75, COLORS.dim)));
        assert!(
            runs.iter()
                .any(|run| run.start == 3 && text(run) == " t14 ")
        );
        assert_eq!(
            backgrounds[15], COLORS.active,
            "t15, the second shown, is active"
        );
        assert_eq!(backgrounds[3], COLORS.bar);
    }

    #[test]
    fn the_view_of_a_field_starts_at_the_start_while_the_cursor_fits() {
        let (shown, cursor) = edit_view("api", 3, 21);
        assert_eq!(shown.iter().map(|(ch, _)| *ch).collect::<String>(), "api");
        assert_eq!(cursor, 3);
        let (shown, cursor) = edit_view("abcdef", 0, 3);
        assert_eq!(shown.iter().map(|(ch, _)| *ch).collect::<String>(), "abc");
        assert_eq!(cursor, 0);
    }

    #[test]
    fn the_view_of_a_field_moves_to_keep_the_cursor_in() {
        // Five cells: the cursor at the end needs one, so the last four characters.
        let (shown, cursor) = edit_view("abcdefgh", 8, 5);
        assert_eq!(shown.iter().map(|(ch, _)| *ch).collect::<String>(), "efgh");
        assert_eq!(cursor, 4);
        let (shown, cursor) = edit_view("abcdefgh", 6, 5);
        assert_eq!(shown.iter().map(|(ch, _)| *ch).collect::<String>(), "cdefg");
        assert_eq!(cursor, 4, "on the g");
    }

    #[test]
    fn a_wide_character_takes_two_cells_of_the_view() {
        let (shown, cursor) = edit_view("漢字x", 2, 3);
        assert_eq!(shown, [('字', 2), ('x', 1)]);
        assert_eq!(cursor, 2, "on the x");
    }

    #[test]
    fn the_cursor_of_a_field_is_a_cell_of_the_text_color() {
        let (backgrounds, runs) = editing("api", 3, false);
        assert_eq!(
            backgrounds[4], COLORS.text,
            "after `api`, past the leading blank"
        );
        assert_eq!(backgrounds[3], COLORS.active);
        assert_eq!(
            (runs[0].start, text(&runs[0]), runs[0].fg),
            (1, "api".into(), 3)
        );
        let (backgrounds, runs) = editing("api", 1, false);
        assert_eq!(backgrounds[2], COLORS.text);
        assert_eq!(
            runs.iter()
                .find(|run| run.fg == COLORS.inverse)
                .map(|run| (run.start, text(run))),
            Some((2, "p".into())),
            "the character under it is drawn inverted"
        );
    }

    #[test]
    fn a_selected_field_has_the_dim_color_and_no_cursor() {
        let (backgrounds, runs) = editing("api", 3, true);
        assert!(backgrounds[1..4].iter().all(|&bg| bg == COLORS.dim));
        assert_eq!(backgrounds[4], COLORS.active, "no cursor");
        assert_eq!(runs[0].fg, COLORS.inverse);
        assert!(!runs.iter().any(|run| run.chars.contains(&'…')));
    }

    #[test]
    fn a_long_name_being_edited_is_not_cut_with_an_ellipsis() {
        let long = "a".repeat(40);
        let (_, runs) = editing(&long, 40, false);
        assert_eq!(
            runs[0].chars.len(),
            20,
            "24 cells: blank, 20, cursor, blank, edge"
        );
        assert!(!runs[0].chars.contains(&'…'));
    }

    fn labels(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    fn text(run: &TextRun) -> String {
        run.chars.iter().collect()
    }

    #[test]
    fn the_active_tab_has_the_terminal_background_and_the_rest_the_bar() {
        let (backgrounds, _) = layout(&["zsh", "zsh"], 1, 60);
        assert!(backgrounds[..24].iter().all(|&bg| bg == COLORS.bar));
        assert!(backgrounds[24..48].iter().all(|&bg| bg == COLORS.active));
        assert!(backgrounds[48..].iter().all(|&bg| bg == COLORS.bar));
    }

    #[test]
    fn titles_start_at_their_tab_and_the_button_follows_the_last_one() {
        let (_, runs) = layout(&["zsh", "vim"], 0, 60);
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
        let (_, runs) = layout(&[&long], 0, 60);
        assert_eq!(runs[0].chars.len(), 23);
        assert_eq!(runs[0].chars[21], '…');
    }

    #[test]
    fn only_two_tabs_that_are_not_active_have_a_separator() {
        let (_, runs) = layout(&["a", "b", "c", "d"], 1, 100);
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

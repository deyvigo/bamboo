use bamboo_font::{CellMetrics, Feature, Font, Weights};
use bamboo_term::Terminal;

use crate::color::Rgb;
use crate::grid::GridRenderer;
pub use crate::grid::{BlinkStyle, GridSettings};
use crate::palette::Palette;

/// Errors raised while setting up the GPU.
#[derive(Debug, thiserror::Error)]
pub enum RendererError {
    #[error("failed to create the window surface: {0}")]
    CreateSurface(#[from] wgpu::CreateSurfaceError),
    #[error("no compatible GPU adapter found: {0}")]
    NoAdapter(#[from] wgpu::RequestAdapterError),
    #[error("failed to open the GPU device: {0}")]
    RequestDevice(#[from] wgpu::RequestDeviceError),
    #[error("the surface is not supported by the selected adapter")]
    UnsupportedSurface,
}

/// Returns the surface size to use, or `None` when either axis is zero
/// (for example while the window is minimized).
pub fn surface_extent(width: u32, height: u32) -> Option<(u32, u32)> {
    (width > 0 && height > 0).then_some((width, height))
}

/// The alpha mode of the surface for an opacity: opaque while the background is, so the
/// window costs no compositing, and transparent otherwise. Metal offers no other modes.
fn alpha_mode_for(
    opacity: f32,
    supported: &[wgpu::CompositeAlphaMode],
) -> Option<wgpu::CompositeAlphaMode> {
    let wanted = if opacity < 1.0 {
        wgpu::CompositeAlphaMode::PostMultiplied
    } else {
        wgpu::CompositeAlphaMode::Opaque
    };
    // Without the one asked for, the surface still works with the first it offers.
    supported
        .contains(&wanted)
        .then_some(wanted)
        .or_else(|| supported.first().copied())
}

/// Owns the GPU objects needed to present frames to a window surface.
pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// The alpha modes the surface supports.
    alpha_modes: Vec<wgpu::CompositeAlphaMode>,
    /// Whether `config` has been applied to the surface with a non-zero size.
    configured: bool,
    /// How long the last `present` waited for a drawable.
    last_acquire: std::time::Duration,
    grid: GridRenderer,
    /// Kept to make the surface of the cursor layer (H12.6).
    instance: wgpu::Instance,
    adapter: wgpu::Adapter,
    /// The surface over the layer that shows the cursor while it blinks, on macOS.
    cursor_surface: Option<(wgpu::Surface<'static>, wgpu::SurfaceConfiguration)>,
}

impl Renderer {
    /// Creates a renderer for `target` with an initial size in physical pixels.
    ///
    /// It draws a terminal of `settings.rows × settings.cols` cells with `font`.
    pub fn new(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
        font: Font,
        settings: GridSettings,
    ) -> Result<Self, RendererError> {
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(target)?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        let info = adapter.get_info();
        tracing::info!(backend = ?info.backend, adapter = %info.name, "GPU adapter selected");

        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            }))?;

        let caps = surface.get_capabilities(&adapter);
        // A non-sRGB format shows hex colors exactly as written.
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|format| !format.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .ok_or(RendererError::UnsupportedSurface)?;
        let present_mode =
            choose_present_mode(&caps.present_modes).ok_or(RendererError::UnsupportedSurface)?;
        let alpha_mode = alpha_mode_for(settings.opacity, &caps.alpha_modes)
            .ok_or(RendererError::UnsupportedSurface)?;
        tracing::info!(?format, ?present_mode, "surface format selected");

        let grid = GridRenderer::new(&device, &queue, format, font, settings, (width, height));
        let mut renderer = Self {
            surface,
            device,
            queue,
            grid,
            config: wgpu::SurfaceConfiguration {
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                format,
                color_space: wgpu::SurfaceColorSpace::Auto,
                width,
                height,
                desired_maximum_frame_latency: 1,
                present_mode,
                alpha_mode,
                view_formats: vec![],
            },
            alpha_modes: caps.alpha_modes,
            configured: false,
            last_acquire: std::time::Duration::ZERO,
            instance,
            adapter,
            cursor_surface: None,
        };
        renderer.resize(width, height);
        Ok(renderer)
    }

    /// Reconfigures the surface for a new size in physical pixels.
    ///
    /// A zero-sized axis is ignored and drawing is skipped until a valid size arrives.
    pub fn resize(&mut self, width: u32, height: u32) {
        let Some((width, height)) = surface_extent(width, height) else {
            self.configured = false;
            return;
        };
        if self.configured && (self.config.width, self.config.height) == (width, height) {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.configured = true;
        self.grid.set_surface_size(&self.queue, width, height);
        tracing::debug!(width, height, "surface configured");
    }

    /// Changes the number of rows and columns drawn.
    ///
    /// Resize the terminal to the same size before the next [`Self::update`].
    pub fn resize_grid(&mut self, rows: usize, cols: usize) {
        self.grid.resize_grid(&self.device, rows, cols);
    }

    /// Places the panes of the tab shown and their sizes (H13.1); `focused` is the one
    /// typed into. Resize each terminal to its size before the next update.
    pub fn set_panes(&mut self, panes: &[crate::PaneLayout], focused: u64) {
        self.grid
            .set_panes(&self.device, &self.queue, panes, focused);
    }

    /// Uploads what changed in the terminal of the pane `id` without the focus. Call it
    /// for each such pane before [`Self::update`] with the focused one.
    pub fn update_pane(&mut self, id: u64, terminal: &mut Terminal) {
        if self.configured {
            self.grid.prepare_pane(&self.queue, id, terminal);
        }
    }

    /// Holds the cells of the pane `id` during a synchronized update of its program.
    pub fn set_pane_held(&mut self, id: u64, held: bool) {
        self.grid.set_pane_held(id, held);
    }

    /// The colors of the borders of the panes, the focused one first: those asked for,
    /// or the border of the active tab and that mixed with the background.
    pub fn pane_border_colors(&self, active: Option<Rgb>, inactive: Option<Rgb>) -> (Rgb, Rgb) {
        self.grid.pane_border_colors(active, inactive)
    }

    /// Draws the cells of the panes listed only inside their rectangles, while the panes
    /// glide (H13.1); none draws them whole.
    pub fn set_pane_clips(&mut self, clips: &[(u64, [f32; 4])]) {
        self.grid.set_pane_clips(clips);
    }

    /// The borders of the panes; none takes them away.
    pub fn set_pane_frames(&mut self, frames: &[crate::PaneFrame]) {
        self.grid.set_pane_frames(frames);
    }

    /// Shows the tabs `labels` in the bar above the grid, `active` being the one drawn.
    /// The bar is built again on the next frame only when something changed.
    pub fn set_tab_bar(&mut self, labels: &[&str], active: usize) {
        self.grid.set_tab_bar(labels, active);
    }

    /// How narrow the tabs get and how far the row of tabs is scrolled.
    pub fn set_tab_strip(&mut self, options: bamboo_ui::StripOptions) {
        self.grid.set_tab_strip(options);
    }

    /// What identifies each tab, in the order of the labels: when it changes, the tabs
    /// glide to their new places.
    pub fn set_tab_ids(&mut self, ids: &[u64]) {
        self.grid.set_tab_ids(ids);
    }

    /// The next tabs appear in their places without gliding from the ones drawn now.
    pub fn reset_tab_ids(&mut self) {
        self.grid.reset_tab_ids();
    }

    /// Whether the tabs are still gliding: the bar needs more frames.
    pub fn tab_bar_animating(&self) -> bool {
        self.grid.tab_bar_animating()
    }

    /// The tab under the pointer, which shows its `×`, or `None`.
    pub fn set_tab_hover(&mut self, hover: Option<crate::TabHover>) {
        self.grid.set_tab_hover(hover);
    }

    /// The width of the sidebar in points; 0 is no sidebar. Fit the grid to the window
    /// again after.
    pub fn set_sidebar(&mut self, width_pt: f32) {
        self.grid.set_sidebar(&self.queue, width_pt);
    }

    /// The width of the sidebar in physical pixels: 0 without one.
    pub fn sidebar_width(&self) -> u32 {
        self.grid.sidebar_width()
    }

    /// The room the buttons of the window take at the left of the top row, in points.
    pub fn set_title_buttons(&mut self, width_pt: f32) {
        self.grid.set_title_buttons(width_pt);
    }

    /// Where the tab bar starts, in physical pixels.
    pub fn tab_bar_left(&self) -> u32 {
        self.grid.tab_bar_left()
    }

    /// The width the sidebar is drawn with, in physical pixels: wider than
    /// [`Self::sidebar_width`] while it peeks over the terminal.
    pub fn sidebar_drawn_width(&self) -> u32 {
        self.grid.sidebar_drawn_width()
    }

    /// Draws the sidebar `width_pt` wide over the terminal, which does not move: the
    /// sidebar peeks. `None` draws it as wide as it moves the terminal aside again.
    pub fn set_sidebar_overlay(&mut self, width_pt: Option<f32>) {
        self.grid.set_sidebar_overlay(width_pt);
    }

    /// Whether the button that folds and unfolds the sidebar is drawn and takes clicks:
    /// not while the configuration hides the sidebar.
    pub fn set_sidebar_toggle(&mut self, shown: bool) {
        self.grid.set_sidebar_toggle(shown);
    }

    /// How far the column of entries of the sidebar is scrolled, in pixels.
    pub fn set_sidebar_scroll(&mut self, scroll: f32) {
        self.grid.set_sidebar_scroll(scroll);
    }

    /// The button that folds and unfolds the sidebar, in physical pixels.
    pub fn sidebar_toggle_rect(&self) -> Option<[f32; 4]> {
        self.grid.sidebar_toggle_rect()
    }

    /// Where the entries of `count` windows and the `+` are in the sidebar.
    pub fn sidebar_layout(&self, count: usize) -> bamboo_ui::Sidebar {
        self.grid.sidebar_layout_of(count)
    }

    /// How many cells of text the label of an entry of the sidebar has room for now.
    pub fn sidebar_label_cells(&self) -> usize {
        self.grid.sidebar_label_cells()
    }

    /// What identifies each window of the sidebar, in order: when it changes, the
    /// entries glide to their new places.
    pub fn set_sidebar_ids(&mut self, ids: &[u64]) {
        self.grid.set_sidebar_ids(ids);
    }

    /// The windows of the sidebar, in order, and which one is active.
    pub fn set_sidebar_entries(&mut self, entries: &[crate::SidebarEntry], active: usize) {
        self.grid.set_sidebar_entries(entries, active);
    }

    /// Shows the label of an entry of the sidebar as a field being edited (`index` is
    /// the entry), or no field with `None`.
    pub fn set_sidebar_edit(&mut self, edit: Option<crate::TabEdit>) {
        self.grid.set_sidebar_edit(edit);
    }

    /// What of the sidebar is under the pointer.
    pub fn set_sidebar_hover(&mut self, hover: Option<bamboo_ui::SidebarHit>) {
        self.grid.set_sidebar_hover(hover);
    }

    /// The colors and the opacity of the bar that the configuration sets.
    /// Whether the pointer is over the `+` that opens a tab (H8.11).
    pub fn set_new_tab_hover(&mut self, hover: bool) {
        self.grid.set_new_tab_hover(hover);
    }

    pub fn set_tab_bar_style(&mut self, style: crate::TabBarStyle) {
        self.grid.set_tab_bar_style(style);
    }

    /// The shortcut each tab shows on its right, in the order of the labels.
    pub fn set_tab_shortcuts(&mut self, shortcuts: &[Option<String>]) {
        self.grid.set_tab_shortcuts(shortcuts);
    }

    /// Marks with a line at the bottom of the bar the tabs that are `true` in
    /// `activity`, in the order of the labels.
    pub fn set_tab_activity(&mut self, activity: &[bool]) {
        self.grid.set_tab_activity(activity);
    }

    /// The color of the line of activity under the tabs.
    pub fn set_tab_activity_color(&mut self, color: Rgb) {
        self.grid.set_tab_activity_color(color);
    }

    /// Shows the label of a tab as a field being edited (its text, cursor and
    /// selection), or no field with `None`.
    pub fn set_tab_edit(&mut self, edit: Option<crate::TabEdit>) {
        self.grid.set_tab_edit(edit);
    }

    /// Underlines the cells of the link under the pointer, `(row, first, last)` in the
    /// view; empty takes the underline away.
    pub fn set_link_hover(&mut self, cells: &[(usize, usize, usize)]) {
        self.grid.set_link_hover(cells);
    }

    /// Shows the text the input method is composing at the cursor, or takes it away
    /// with `None`.
    pub fn set_preedit(&mut self, preedit: Option<crate::Preedit>) {
        self.grid.set_preedit(preedit);
    }

    /// Shows the box of a search over the terminal, or none with `None`.
    pub fn set_search_box(&mut self, search: Option<crate::SearchBox>) {
        self.grid.set_search_box(search);
    }

    /// The height of the tab bar in physical pixels, `0` without one. The grid starts
    /// below it.
    pub fn tab_bar_height(&self) -> u32 {
        self.grid.tab_bar_height()
    }

    /// Where the first cell of the grid starts, in physical pixels: below the tab bar and
    /// inside the padding.
    pub fn grid_origin(&self) -> (u32, u32) {
        self.grid.grid_origin()
    }

    /// Draws every row and the cursor again on the next frame: another terminal (the
    /// one of another tab) is drawn from now on.
    pub fn invalidate(&mut self) {
        self.grid.invalidate();
    }

    /// Keeps the cells and the cursor of the terminal as they were drawn while `held`:
    /// the program is in the middle of a synchronized update (`?2026`). The bars, the
    /// notice and the animations are still drawn.
    pub fn set_terminal_held(&mut self, held: bool) {
        self.grid.set_held(held);
    }

    /// Shows a notice at the bottom right of the window, over the grid, or takes it away
    /// with `None`. It is drawn on the next frame; the grid is not rebuilt.
    pub fn set_notice(&mut self, text: Option<&str>) {
        self.grid.set_notice(text);
    }

    /// Tells the renderer whether the window has the keyboard focus. Without it the
    /// cursor is a hollow outline that does not blink.
    pub fn set_focused(&mut self, focused: bool) {
        self.grid.set_focused(focused);
    }

    /// Sets the blink phase of the cursor. It only decides whether the cursor is drawn;
    /// nothing is uploaded.
    pub fn set_blink_on(&mut self, blink_on: bool) {
        self.grid.set_blink_on(blink_on);
    }

    /// Sets how much of the blinking cursor shows, from 0 (hidden) to 1 (full size).
    /// Nothing is uploaded. Returns whether what is drawn changes, so a frame is needed.
    pub fn set_cursor_level(&mut self, level: f32) -> bool {
        self.grid.set_cursor_level(level)
    }

    /// The size the window surface is configured for, in physical pixels.
    pub fn surface_size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    /// Chooses how the cursor blinks.
    pub fn set_blink_style(&mut self, style: BlinkStyle) {
        self.grid.set_blink_style(style);
    }

    /// The size of one grid cell in physical pixels.
    pub fn cell_metrics(&self) -> CellMetrics {
        self.grid.cell_metrics()
    }

    /// The window padding in physical pixels.
    pub fn padding(&self) -> (u32, u32) {
        self.grid.padding()
    }

    /// Rebuilds the font and glyph atlas after the display's scale factor changed.
    pub fn set_scale_factor(&mut self, scale_factor: f64) {
        self.grid
            .set_scale_factor(&self.device, &self.queue, scale_factor);
    }

    /// Changes the font size, in points: the font and the glyph atlas are built again.
    pub fn set_font_size(&mut self, size_pt: f32) {
        self.grid.set_font_size(&self.device, &self.queue, size_pt);
    }

    /// Changes the cell: `line_height` multiplies its height and `letter_spacing_pt` adds
    /// points to its width. The glyph atlas is built again; the caller fits the grid to
    /// the window again.
    pub fn set_font_metrics(&mut self, line_height: f32, letter_spacing_pt: f32) {
        self.grid
            .set_font_metrics(&self.device, &self.queue, line_height, letter_spacing_pt);
    }

    /// Changes the weight of normal and bold text. Every row is drawn again; the glyph
    /// atlas is built again only if the cell changed.
    pub fn set_font_weights(&mut self, weights: Weights) {
        self.grid
            .set_font_weights(&self.device, &self.queue, weights);
    }

    /// Changes the OpenType features of the font (`liga`, `-calt`...). The glyph atlas
    /// keeps its size and every row is drawn again.
    pub fn set_font_features(&mut self, features: &[Feature]) {
        self.grid.set_font_features(features);
    }

    /// Makes the cursor break the ligature it is over (`font-ligatures-cursor = break`), or
    /// keep it whole. Only the rows of the cursor are drawn again.
    pub fn set_break_at_cursor(&mut self, enabled: bool) {
        self.grid.set_break_at_cursor(enabled);
    }

    /// Sets the cells `(row, col)` where a ligature breaks besides the cursor's, such as the
    /// edge of a selection. Only the rows whose cells changed are drawn again.
    pub fn set_ligature_breaks(&mut self, cells: Vec<(usize, usize)>) {
        self.grid.set_ligature_breaks(cells);
    }

    /// Replaces the font, for example after `font-family` changed. The new font must be at
    /// the current size and scale factor. The glyph atlas is built again.
    pub fn set_font(&mut self, font: Font) {
        self.grid.set_font(&self.device, &self.queue, font);
    }

    /// The font of the text of the tab bar and the sidebar, loaded at `size_pt`: its
    /// size no longer follows the terminal's. Fit the grid to the window again after.
    pub fn set_bar_font(&mut self, font: Font, size_pt: f32) {
        self.grid
            .set_bar_font(&self.device, &self.queue, font, size_pt);
    }

    /// The cell of the font of the bars.
    pub fn bar_cell_metrics(&self) -> bamboo_font::CellMetrics {
        self.grid.bar_cell_metrics()
    }

    /// Changes the window padding, in points. The glyph atlas is not touched.
    pub fn set_padding_pt(&mut self, padding_pt: (f32, f32)) {
        self.grid.set_padding_pt(&self.queue, padding_pt);
    }

    /// Changes the default colors, the cursor color and the palette. Every row is rebuilt
    /// on the next frame; the glyph atlas is not touched.
    pub fn set_colors(&mut self, background: Rgb, foreground: Rgb, cursor: Rgb, palette: Palette) {
        self.grid
            .set_colors(&self.queue, background, foreground, cursor, palette);
    }

    /// Changes the background of the selected cells. Every row is rebuilt on the next
    /// frame; the glyph atlas is not touched.
    pub fn set_selection_color(&mut self, color: Rgb) {
        self.grid.set_selection_color(color);
    }

    /// Changes the backgrounds of the matches of a search and of the current one. Every
    /// row is rebuilt on the next frame; the glyph atlas is not touched.
    pub fn set_search_colors(&mut self, matches: Rgb, current: Rgb) {
        self.grid.set_search_colors(matches, current);
    }

    /// Changes the opacity of the default background, from 0 to 1. Every row is rebuilt on
    /// the next frame; the glyph atlas is not touched. Crossing 1 switches the surface
    /// between opaque and transparent.
    pub fn set_opacity(&mut self, opacity: f32) {
        self.grid.set_opacity(opacity);
        if let Some(mode) = alpha_mode_for(opacity, &self.alpha_modes)
            && mode != self.config.alpha_mode
        {
            self.config.alpha_mode = mode;
            if self.configured {
                self.surface.configure(&self.device, &self.config);
            }
        }
    }

    /// Uploads what changed in `terminal` since the last call and clears its damage.
    ///
    /// Call it while holding the terminal, then [`Self::present`] without holding it.
    pub fn update(&mut self, terminal: &mut Terminal) {
        if self.configured {
            self.grid.prepare(&self.queue, terminal);
        }
    }

    /// Draws the last uploaded state and presents the frame.
    ///
    /// Returns `false` when the frame could not be presented and should be retried.
    /// How long the last [`present`](Self::present) waited for a drawable of the window.
    pub fn last_acquire(&self) -> std::time::Duration {
        self.last_acquire
    }

    /// Makes the surface the cursor is drawn into while it blinks without frames (H12.6).
    /// Returns whether it could.
    ///
    /// # Safety
    ///
    /// `layer` must be a `CAMetalLayer` that lives as long as the renderer.
    #[cfg(target_os = "macos")]
    pub unsafe fn attach_cursor_layer(&mut self, layer: *mut std::ffi::c_void) -> bool {
        // SAFETY: the caller promises a live CAMetalLayer that outlives the surface.
        let surface = match unsafe {
            self.instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(layer))
        } {
            Ok(surface) => surface,
            Err(error) => {
                tracing::warn!(%error, "failed to create the surface of the cursor layer");
                return false;
            }
        };
        let caps = surface.get_capabilities(&self.adapter);
        // Transparent outside the cursor, and the same format as the pipeline.
        if !caps.formats.contains(&self.config.format)
            || !caps
                .alpha_modes
                .contains(&wgpu::CompositeAlphaMode::PostMultiplied)
        {
            tracing::warn!("the cursor layer does not support the format of the window");
            return false;
        }
        let config = wgpu::SurfaceConfiguration {
            alpha_mode: wgpu::CompositeAlphaMode::PostMultiplied,
            width: 0,
            height: 0,
            ..self.config.clone()
        };
        self.cursor_surface = Some((surface, config));
        true
    }

    /// Where the cursor can be shown by its layer, as of the last update; `None` when it
    /// cannot (see [`GridRenderer::cursor_layer`]).
    pub fn cursor_layer(&self) -> Option<crate::CursorLayer> {
        self.grid.cursor_layer()
    }

    /// Whether the cursor is shown by its layer: the next frames draw the grid without
    /// it.
    pub fn set_cursor_in_layer(&mut self, in_layer: bool) {
        self.grid.set_cursor_in_layer(in_layer);
    }

    /// Draws the cursor, as of the last update, into its layer, at the size of `rect`.
    /// Returns whether it was presented.
    pub fn present_cursor_layer(&mut self, rect: [u32; 4]) -> bool {
        let Some((surface, config)) = &mut self.cursor_surface else {
            return false;
        };
        let (width, height) = (rect[2], rect[3]);
        if width == 0 || height == 0 {
            return false;
        }
        if (config.width, config.height) != (width, height) {
            config.width = width;
            config.height = height;
            surface.configure(&self.device, config);
        }
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            _ => {
                surface.configure(&self.device, config);
                return false;
            }
        };
        self.grid.prepare_cursor_layer(&self.queue, rect);
        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("cursor layer"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.grid.draw_cursor_layer(&mut pass);
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);
        true
    }

    pub fn present(&mut self) -> bool {
        if !self.configured {
            return true;
        }
        let acquire = std::time::Instant::now();
        let current = self.surface.get_current_texture();
        self.last_acquire = acquire.elapsed();
        let (frame, suboptimal) = match current {
            wgpu::CurrentSurfaceTexture::Success(frame) => (frame, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (frame, true),
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return false;
            }
            // Occluded windows get a redraw request when they become visible again.
            wgpu::CurrentSurfaceTexture::Occluded => return true,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Validation => {
                return false;
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("terminal"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(self.grid.clear_color()),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.grid.draw(&mut pass);
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(frame);

        if suboptimal {
            self.surface.configure(&self.device, &self.config);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extent_rejects_zero_axes() {
        assert_eq!(surface_extent(0, 600), None);
        assert_eq!(surface_extent(800, 0), None);
        assert_eq!(surface_extent(0, 0), None);
    }

    #[test]
    fn the_surface_is_opaque_until_the_background_is_not() {
        use wgpu::CompositeAlphaMode::{Opaque, PostMultiplied};
        let metal = [Opaque, PostMultiplied];
        assert_eq!(alpha_mode_for(1.0, &metal), Some(Opaque));
        assert_eq!(alpha_mode_for(0.99, &metal), Some(PostMultiplied));
        assert_eq!(alpha_mode_for(0.0, &metal), Some(PostMultiplied));
    }

    #[test]
    fn a_surface_without_the_mode_asked_for_uses_the_first_it_offers() {
        use wgpu::CompositeAlphaMode::{Opaque, PreMultiplied};
        assert_eq!(alpha_mode_for(0.5, &[Opaque]), Some(Opaque));
        assert_eq!(alpha_mode_for(1.0, &[PreMultiplied]), Some(PreMultiplied));
        assert_eq!(alpha_mode_for(0.5, &[]), None);
    }

    #[test]
    fn extent_keeps_valid_sizes() {
        assert_eq!(surface_extent(1920, 1080), Some((1920, 1080)));
    }
}

/// `Immediate` hands each frame to the compositor at once, which shows the last one at
/// each refresh: with vsync (`Fifo`), a frame drawn right after another waited for the
/// next refresh, up to 16 ms more for the echo of a key (H12.1). The app paces itself to
/// one frame per refresh. Without it, `Fifo`, which every surface must offer; failing
/// that, the first mode listed.
fn choose_present_mode(modes: &[wgpu::PresentMode]) -> Option<wgpu::PresentMode> {
    if modes.contains(&wgpu::PresentMode::Immediate) {
        Some(wgpu::PresentMode::Immediate)
    } else if modes.contains(&wgpu::PresentMode::Fifo) {
        Some(wgpu::PresentMode::Fifo)
    } else {
        let first = modes.first().copied();
        tracing::warn!(?first, "the surface has no vsync mode");
        first
    }
}

#[cfg(test)]
mod present_mode_tests {
    use super::*;
    use wgpu::PresentMode::{Fifo, Immediate, Mailbox};

    #[test]
    fn immediate_is_chosen_and_then_vsync() {
        assert_eq!(
            choose_present_mode(&[Fifo, Mailbox, Immediate]),
            Some(Immediate)
        );
        assert_eq!(choose_present_mode(&[Mailbox, Fifo]), Some(Fifo));
    }

    #[test]
    fn without_vsync_the_first_mode_is_used() {
        assert_eq!(choose_present_mode(&[Mailbox]), Some(Mailbox));
        assert_eq!(choose_present_mode(&[]), None);
    }
}

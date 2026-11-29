//! The grid drawn without a window, into a texture, waiting for the GPU to finish: what a
//! frame costs Bamboo except handing it to the window (H12.1, `bamboo-bench latency`).

use bamboo_font::Font;
use bamboo_term::Terminal;

use crate::grid::{GridRenderer, PaneLayout};
use crate::layout::{grid_pixel_size, scaled_padding};
use crate::palette::Palette;
use crate::{GridSettings, Rgb};

const SCALE: f64 = 2.0;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bgra8Unorm;

/// A grid of `rows` × `cols` cells and the texture it is drawn into.
pub struct OffscreenGrid {
    device: wgpu::Device,
    queue: wgpu::Queue,
    grid: GridRenderer,
    view: wgpu::TextureView,
}

impl OffscreenGrid {
    /// `None` when there is no GPU, or the font does not load.
    pub fn new(rows: usize, cols: usize) -> Option<Self> {
        let font = Font::load(14.0, SCALE).ok()?;
        let instance = wgpu::Instance::default();
        let adapter =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
                .ok()?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
        let metrics = font.cell_metrics();
        let settings = GridSettings {
            rows,
            cols,
            font_size_pt: 14.0,
            scale_factor: SCALE,
            padding_pt: (8.0, 6.0),
            background: Rgb::from_hex(0x1a1b26),
            foreground: Rgb::from_hex(0xc0caf5),
            cursor: Rgb::from_hex(0xff9e64),
            selection: Rgb::from_hex(0x33467c),
            palette: Palette::standard(),
            opacity: 1.0,
            tab_bar_pt: 0.0,
        };
        let padding = scaled_padding(settings.padding_pt, SCALE);
        let (width, height) = grid_pixel_size(metrics, rows, cols, padding);
        let mut grid = GridRenderer::new(&device, &queue, FORMAT, font, settings, (width, height));
        grid.set_surface_size(&queue, width, height);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("offscreen grid"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Some(Self {
            device,
            queue,
            grid,
            view,
        })
    }

    /// The width and the height of a cell, in physical pixels.
    pub fn cell_size(&self) -> (u32, u32) {
        let metrics = self.grid.cell_metrics();
        (metrics.width, metrics.height)
    }

    /// Where the first cell of the grid starts, in physical pixels.
    pub fn grid_origin(&self) -> (u32, u32) {
        self.grid.grid_origin()
    }

    /// Splits the grid into these panes, `focused` the one with the focus (H13.3): each
    /// gets its buffers, and the ones no longer listed let theirs go.
    pub fn set_panes(&mut self, panes: &[PaneLayout], focused: u64) {
        self.grid
            .set_panes(&self.device, &self.queue, panes, focused);
    }

    /// Builds what changed in `terminal`, draws it, and waits for the GPU to finish.
    pub fn frame(&mut self, terminal: &mut Terminal) {
        self.frame_panes(terminal, &mut []);
    }

    /// Builds what changed in the terminal of each pane, the focused one and the
    /// `others` by their id, draws them all, and waits for the GPU to finish.
    pub fn frame_panes(&mut self, focused: &mut Terminal, others: &mut [(u64, &mut Terminal)]) {
        for (id, terminal) in others.iter_mut() {
            self.grid.prepare_pane(&self.queue, *id, terminal);
        }
        self.grid.prepare(&self.queue, focused);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("offscreen grid"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.view,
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
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }
}

use utrr_font::{CellMetrics, Font};
use utrr_term::Terminal;

use crate::Rgb;
use crate::atlas::{BLANK_SLOT, GlyphAtlas};
use crate::layout::scaled_padding;

/// Bytes of one cell instance: position, glyph slot, foreground and background.
pub(crate) const INSTANCE_SIZE: usize = 16;
/// Bytes of the uniform block, see `Uniforms` in `grid.wgsl`.
const UNIFORM_SIZE: usize = 32;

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
}

/// Packs a color as `0xAABBGGRR`, with full opacity.
pub(crate) fn pack_color(color: Rgb) -> u32 {
    u32::from(color.r) | u32::from(color.g) << 8 | u32::from(color.b) << 16 | 0xff00_0000
}

/// One cell as the GPU reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CellInstance {
    pub col: u16,
    pub row: u16,
    pub glyph: u32,
    pub fg: u32,
    pub bg: u32,
}

impl CellInstance {
    /// Writes the instance, little endian, into the first [`INSTANCE_SIZE`] bytes of `out`.
    pub fn write(&self, out: &mut [u8]) {
        let position = u32::from(self.col) | u32::from(self.row) << 16;
        out[0..4].copy_from_slice(&position.to_le_bytes());
        out[4..8].copy_from_slice(&self.glyph.to_le_bytes());
        out[8..12].copy_from_slice(&self.fg.to_le_bytes());
        out[12..16].copy_from_slice(&self.bg.to_le_bytes());
    }
}

/// Serializes the uniform block: surface, cell and origin in pixels, and slots per atlas row.
fn uniform_bytes(
    surface: (u32, u32),
    cell: (u32, u32),
    origin: (u32, u32),
    slots_per_row: u32,
) -> [u8; UNIFORM_SIZE] {
    let floats = [
        surface.0 as f32,
        surface.1 as f32,
        cell.0 as f32,
        cell.1 as f32,
        origin.0 as f32,
        origin.1 as f32,
    ];
    let mut bytes = [0u8; UNIFORM_SIZE];
    for (index, value) in floats.iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(&value.to_le_bytes());
    }
    bytes[24..28].copy_from_slice(&slots_per_row.to_le_bytes());
    bytes
}

/// Draws a [`Terminal`] as one instanced quad per cell.
pub(crate) struct GridRenderer {
    settings: GridSettings,
    font: Font,
    atlas: GlyphAtlas,
    pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    uniform_buffer: wgpu::Buffer,
    instance_buffer: wgpu::Buffer,
    surface_size: (u32, u32),
    padding: (u32, u32),
    /// Rows to rebuild in the current frame, reused to avoid allocating.
    dirty_rows: Vec<usize>,
    row_bytes: Vec<u8>,
    /// Rebuild every row on the next frame, for example after the atlas changed.
    force_all: bool,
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
        let padding = scaled_padding(settings.padding_pt, settings.scale_factor);

        let uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("grid uniforms"),
            size: UNIFORM_SIZE as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cell instances"),
            size: (settings.rows * settings.cols * INSTANCE_SIZE) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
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
                        has_dynamic_offset: false,
                        min_binding_size: None,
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
            ],
        });
        let bind_group =
            Self::create_bind_group(device, &bind_group_layout, &uniform_buffer, &atlas);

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
            row_bytes: vec![0; settings.cols * INSTANCE_SIZE],
            dirty_rows: Vec::with_capacity(settings.rows),
            settings,
            font,
            atlas,
            pipeline,
            bind_group_layout,
            bind_group,
            uniform_buffer,
            instance_buffer,
            surface_size,
            padding,
            force_all: true,
        };
        renderer.write_uniforms(queue);
        renderer
    }

    fn create_bind_group(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniform_buffer: &wgpu::Buffer,
        atlas: &GlyphAtlas,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grid bind group"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(atlas.view()),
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

    fn write_uniforms(&self, queue: &wgpu::Queue) {
        let metrics = self.font.cell_metrics();
        let bytes = uniform_bytes(
            self.surface_size,
            (metrics.width, metrics.height),
            self.padding,
            self.atlas.layout().per_row,
        );
        queue.write_buffer(&self.uniform_buffer, 0, &bytes);
    }

    pub fn set_surface_size(&mut self, queue: &wgpu::Queue, width: u32, height: u32) {
        self.surface_size = (width, height);
        self.write_uniforms(queue);
    }

    /// Changes the grid size, recreating the instance buffer. The terminal must be
    /// resized to the same size before the next [`Self::prepare`].
    pub fn resize_grid(&mut self, device: &wgpu::Device, rows: usize, cols: usize) {
        if (rows, cols) == (self.settings.rows, self.settings.cols) {
            return;
        }
        self.settings.rows = rows;
        self.settings.cols = cols;
        self.instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("cell instances"),
            size: (rows * cols * INSTANCE_SIZE) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.row_bytes = vec![0; cols * INSTANCE_SIZE];
        self.dirty_rows = Vec::with_capacity(rows);
        self.force_all = true;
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
        self.font.set_size(self.settings.font_size_pt, scale_factor);
        self.padding = scaled_padding(self.settings.padding_pt, scale_factor);
        self.atlas = GlyphAtlas::new(device, self.font.cell_metrics());
        self.bind_group = Self::create_bind_group(
            device,
            &self.bind_group_layout,
            &self.uniform_buffer,
            &self.atlas,
        );
        self.force_all = true;
        self.write_uniforms(queue);
    }

    /// Uploads the instances of the damaged rows and clears the terminal's damage.
    pub fn prepare(&mut self, queue: &wgpu::Queue, terminal: &mut Terminal) {
        debug_assert_eq!(
            (terminal.rows(), terminal.cols()),
            (self.settings.rows, self.settings.cols),
            "the terminal size must match the grid settings"
        );
        self.collect_dirty_rows(terminal);
        if self.dirty_rows.is_empty() {
            return;
        }

        let mut degrade = false;
        let mut index = 0;
        while index < self.dirty_rows.len() {
            let row = self.dirty_rows[index];
            if self.write_row(queue, terminal, row, degrade).is_err() {
                // The atlas is full: start over with an empty one and every row.
                tracing::debug!("glyph atlas full, resetting it");
                self.atlas.reset();
                self.dirty_rows.clear();
                self.dirty_rows.extend(0..self.settings.rows);
                degrade = true;
                index = 0;
                continue;
            }
            index += 1;
        }
        self.force_all = false;
        terminal.clear_damage();
    }

    fn collect_dirty_rows(&mut self, terminal: &Terminal) {
        self.dirty_rows.clear();
        if self.force_all {
            self.dirty_rows.extend(0..self.settings.rows);
        } else {
            self.dirty_rows.extend(terminal.damaged_rows());
        }
    }

    /// Builds the instances of one row and uploads them.
    ///
    /// With `degrade`, a glyph that does not fit in a full atlas is drawn blank instead
    /// of failing.
    fn write_row(
        &mut self,
        queue: &wgpu::Queue,
        terminal: &Terminal,
        row: usize,
        degrade: bool,
    ) -> Result<(), AtlasFull> {
        let settings = &self.settings;
        let cursor = terminal.cursor_visible().then(|| terminal.cursor());
        let cells = terminal.grid().row(row);
        for (col, cell) in cells.iter().enumerate() {
            let glyph = match self.atlas.slot_for(queue, &mut self.font, cell.ch) {
                Some(slot) => slot,
                None if degrade => BLANK_SLOT,
                None => return Err(AtlasFull),
            };
            let (fg, bg) = if cursor == Some((row, col)) {
                (settings.background, settings.cursor)
            } else {
                (settings.foreground, settings.background)
            };
            CellInstance {
                col: col as u16,
                row: row as u16,
                glyph,
                fg: pack_color(fg),
                bg: pack_color(bg),
            }
            .write(&mut self.row_bytes[col * INSTANCE_SIZE..(col + 1) * INSTANCE_SIZE]);
        }
        let offset = (row * settings.cols * INSTANCE_SIZE) as u64;
        queue.write_buffer(&self.instance_buffer, offset, &self.row_bytes);
        Ok(())
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, self.instance_buffer.slice(..));
        pass.draw(0..6, 0..(self.settings.rows * self.settings.cols) as u32);
    }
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
        }
        .write(&mut bytes);
        assert_eq!(&bytes[0..4], &0x0003_0005u32.to_le_bytes());
        assert_eq!(&bytes[4..8], &7u32.to_le_bytes());
        assert_eq!(&bytes[8..12], &0x1122_3344u32.to_le_bytes());
        assert_eq!(&bytes[12..16], &0x5566_7788u32.to_le_bytes());
    }

    #[test]
    fn uniform_block_matches_the_shader_layout() {
        let bytes = uniform_bytes((1392, 816), (17, 33), (16, 12), 30);
        let float =
            |index: usize| f32::from_le_bytes(bytes[index * 4..index * 4 + 4].try_into().unwrap());
        assert_eq!(
            [float(0), float(1), float(2), float(3), float(4), float(5)],
            [1392.0, 816.0, 17.0, 33.0, 16.0, 12.0]
        );
        assert_eq!(&bytes[24..28], &30u32.to_le_bytes());
        assert_eq!(&bytes[28..32], &[0u8; 4]);
        assert_eq!(bytes.len(), 32);
    }
}

/// Tests that render to an offscreen texture and inspect the pixels. They are skipped
/// when no GPU adapter is available. Set `UTRR_SNAPSHOT_DIR` to also write PNG files.
#[cfg(test)]
mod gpu_tests {
    use utrr_term::Processor;

    use super::*;
    use crate::layout::grid_pixel_size;

    const BACKGROUND: Rgb = Rgb::from_hex(0x1a1b26);
    const FOREGROUND: Rgb = Rgb::from_hex(0xc0caf5);
    const CURSOR: Rgb = Rgb::from_hex(0xff9e64);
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
            let instance = wgpu::Instance::default();
            let adapter = pollster::block_on(
                instance.request_adapter(&wgpu::RequestAdapterOptions::default()),
            )
            .ok()?;
            let (device, queue) =
                pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default()))
                    .ok()?;
            let font = Font::load(14.0, SCALE).ok()?;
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
            };
            let padding = scaled_padding(settings.padding_pt, SCALE);
            let size = grid_pixel_size(metrics, rows, cols, padding);
            let grid = GridRenderer::new(
                &device,
                &queue,
                wgpu::TextureFormat::Rgba8Unorm,
                font,
                settings,
                size,
            );
            Some(Self {
                device,
                queue,
                grid,
                terminal: Terminal::new(rows, cols),
                processor: Processor::new(),
                size,
                metrics,
                padding,
            })
        }

        /// Resizes the terminal and the grid and fits the target to the new grid.
        fn resize_grid(&mut self, rows: usize, cols: usize) {
            self.terminal.resize(rows, cols);
            self.grid.resize_grid(&self.device, rows, cols);
            self.size = grid_pixel_size(self.metrics, rows, cols, self.padding);
            self.grid
                .set_surface_size(&self.queue, self.size.0, self.size.1);
        }

        fn feed(&mut self, text: &str) {
            self.processor.advance(&mut self.terminal, text.as_bytes());
        }

        /// Draws the terminal the way the app does and reads the pixels back.
        fn frame(&mut self) -> Frame {
            self.grid.prepare(&self.queue, &mut self.terminal);

            let (width, height) = self.size;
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
                            load: wgpu::LoadOp::Clear(BACKGROUND.to_wgpu()),
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    ..Default::default()
                });
                self.grid.draw(&mut pass);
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

            Frame {
                pixels,
                width,
                metrics: self.metrics,
                padding: self.padding,
            }
        }
    }

    /// Writes the frame as a PNG when `UTRR_SNAPSHOT_DIR` is set.
    fn snapshot(name: &str, frame: &Frame) {
        let Some(dir) = std::env::var_os("UTRR_SNAPSHOT_DIR").filter(|dir| !dir.is_empty()) else {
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
            "~/dev/uTrr main* % ls\r\nCargo.toml  README.md  crates  docs\r\n~/dev/uTrr main* % ",
        );
        snapshot("prompt", &harness.frame());
    }

    #[test]
    fn an_atlas_overflow_resets_it_and_keeps_drawing_correct_glyphs() {
        let mut harness = harness!(24, 80);
        // 1919 distinct characters against an atlas with 450 slots.
        let text: String = ('\u{0100}'..).take(24 * 80 - 1).collect();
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
}

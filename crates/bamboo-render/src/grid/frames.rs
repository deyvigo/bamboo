//! The borders of the panes (H13.1): one rounded outline per pane, drawn over the grids.

use crate::color::Rgb;

/// The border of one pane: its outer edge in physical pixels, from the left edge of the
/// terminal (the right one of the sidebar) and the top of the window, its color, and the width of
/// its line and the radius of its corners, also in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneFrame {
    pub rect: [f32; 4],
    pub color: Rgb,
    pub width: f32,
    pub radius: f32,
}

/// Bytes of one instance: the rectangle, the color, the width and the radius.
const FRAME_INSTANCE_SIZE: usize = 28;
/// Bytes of the uniform block: the size of the surface and padding.
const FRAME_UNIFORM_SIZE: usize = 16;

/// The bytes of `frame` as `Instance` in `frames.wgsl` reads them.
fn frame_bytes(frame: &PaneFrame) -> [u8; FRAME_INSTANCE_SIZE] {
    let mut bytes = [0u8; FRAME_INSTANCE_SIZE];
    let color = u32::from(frame.color.r)
        | u32::from(frame.color.g) << 8
        | u32::from(frame.color.b) << 16
        | 0xff << 24;
    let words: [[u8; 4]; 7] = [
        frame.rect[0].to_le_bytes(),
        frame.rect[1].to_le_bytes(),
        frame.rect[2].to_le_bytes(),
        frame.rect[3].to_le_bytes(),
        color.to_le_bytes(),
        frame.width.to_le_bytes(),
        frame.radius.to_le_bytes(),
    ];
    for (index, word) in words.iter().enumerate() {
        bytes[index * 4..index * 4 + 4].copy_from_slice(word);
    }
    bytes
}

/// What draws the borders, and the borders it was last given.
pub(crate) struct Frames {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    instances: Option<wgpu::Buffer>,
    /// Instances the buffer holds.
    capacity: usize,
    frames: Vec<PaneFrame>,
    /// The borders changed since they were last uploaded.
    dirty: bool,
    /// Where the terminal started when they were uploaded: the width of the sidebar.
    offset: f32,
}

impl Frames {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pane frame bindings"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(FRAME_UNIFORM_SIZE as u64),
                },
                count: None,
            }],
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pane frame uniforms"),
            size: FRAME_UNIFORM_SIZE as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pane frame bind group"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("pane frame shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("frames.wgsl").into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pane frame pipeline layout"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("pane frames"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: FRAME_INSTANCE_SIZE as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![
                        0 => Float32x4,
                        1 => Uint32,
                        2 => Float32,
                        3 => Float32,
                    ],
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            uniforms,
            bind_group,
            instances: None,
            capacity: 0,
            frames: Vec::new(),
            dirty: false,
            offset: 0.0,
        }
    }

    /// The borders to draw from the next frame on; none takes them away.
    pub fn set(&mut self, frames: &[PaneFrame]) {
        if self.frames != frames {
            self.frames = frames.to_vec();
            self.dirty = true;
        }
    }

    pub fn set_surface_size(&self, queue: &wgpu::Queue, (width, height): (u32, u32)) {
        let mut bytes = [0u8; FRAME_UNIFORM_SIZE];
        bytes[0..4].copy_from_slice(&(width as f32).to_le_bytes());
        bytes[4..8].copy_from_slice(&(height as f32).to_le_bytes());
        queue.write_buffer(&self.uniforms, 0, &bytes);
    }

    /// Uploads the borders if they changed, or the terminal moved to start at `offset`,
    /// growing the buffer when they do not fit.
    pub fn upload(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, offset: f32) {
        if !self.dirty && offset == self.offset {
            return;
        }
        self.offset = offset;
        self.dirty = false;
        if self.frames.is_empty() {
            return;
        }
        if self.frames.len() > self.capacity || self.instances.is_none() {
            self.capacity = self.frames.len().next_power_of_two().max(4);
            self.instances = Some(device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("pane frame instances"),
                size: (self.capacity * FRAME_INSTANCE_SIZE) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }));
        }
        let bytes: Vec<u8> = self
            .frames
            .iter()
            .map(|frame| {
                let mut moved = *frame;
                moved.rect[0] += offset;
                moved
            })
            .flat_map(|frame| frame_bytes(&frame))
            .collect();
        if let Some(buffer) = &self.instances {
            queue.write_buffer(buffer, 0, &bytes);
        }
    }

    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(buffer) = &self.instances else {
            return;
        };
        if self.frames.is_empty() {
            return;
        }
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bind_group, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
        pass.draw(0..6, 0..self.frames.len() as u32);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_is_written_as_the_shader_reads_it() {
        let bytes = frame_bytes(&PaneFrame {
            rect: [1.0, 2.0, 3.0, 4.0],
            color: Rgb::from_hex(0x112233),
            width: 2.0,
            radius: 16.0,
        });
        assert_eq!(&bytes[0..4], &1.0f32.to_le_bytes());
        assert_eq!(&bytes[12..16], &4.0f32.to_le_bytes());
        assert_eq!(&bytes[16..20], &0xff33_2211u32.to_le_bytes());
        assert_eq!(&bytes[20..24], &2.0f32.to_le_bytes());
        assert_eq!(&bytes[24..28], &16.0f32.to_le_bytes());
    }
}

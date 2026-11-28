use std::collections::HashMap;

use bamboo_font::{CellGlyphs, CellMetrics, FaceStyle, Font};

/// Side of the atlas texture, in pixels, unless the cells are too large for it.
const DEFAULT_ATLAS_SIZE: u32 = 512;
/// The atlas grows until it holds at least this many glyphs.
const MIN_SLOTS: u32 = 128;
/// The slot of the blank cell. It is never written, so it stays zero.
pub(crate) const BLANK_SLOT: u32 = 0;

/// Where glyph slots live inside the atlas texture.
///
/// Every slot is one cell in size, so a glyph always fits and slot `n` is at
/// `(n % per_row, n / per_row)` in cell units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct AtlasLayout {
    pub cell: (u32, u32),
    pub size: u32,
    pub per_row: u32,
    pub per_col: u32,
}

impl AtlasLayout {
    pub fn new(metrics: CellMetrics) -> Self {
        let cell = (metrics.width.max(1), metrics.height.max(1));
        let mut size = DEFAULT_ATLAS_SIZE;
        while (size / cell.0) * (size / cell.1) < MIN_SLOTS {
            size *= 2;
        }
        Self {
            cell,
            size,
            per_row: size / cell.0,
            per_col: size / cell.1,
        }
    }

    pub fn capacity(&self) -> u32 {
        self.per_row * self.per_col
    }

    /// The pixel position of the top-left corner of `slot`.
    pub fn origin(&self, slot: u32) -> (u32, u32) {
        (
            (slot % self.per_row) * self.cell.0,
            (slot / self.per_row) * self.cell.1,
        )
    }
}

/// What a slot holds: what a cell shows (usually one glyph, or a slice of a ligature) in
/// one face.
pub(crate) type GlyphKey = (CellGlyphs, FaceStyle);

/// Assigns atlas slots to glyphs.
#[derive(Debug)]
pub(crate) struct SlotMap {
    slots: HashMap<GlyphKey, u32>,
    capacity: u32,
}

impl SlotMap {
    pub fn new(capacity: u32) -> Self {
        Self {
            slots: HashMap::new(),
            capacity,
        }
    }

    pub fn get(&self, key: GlyphKey) -> Option<u32> {
        self.slots.get(&key).copied()
    }

    /// Assigns the next free slot to `key`, or returns `None` when the atlas is full.
    pub fn insert(&mut self, key: GlyphKey) -> Option<u32> {
        // Slot 0 is the blank cell, so assigned slots start at 1.
        let next = u32::try_from(self.slots.len()).ok()? + 1;
        if next >= self.capacity {
            return None;
        }
        self.slots.insert(key, next);
        Some(next)
    }

    pub fn clear(&mut self) {
        self.slots.clear();
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.slots.len()
    }
}

/// The glyph atlas: a single-channel texture holding one coverage bitmap per slot.
///
/// No copy of the bitmaps is kept on the CPU after they are uploaded.
pub(crate) struct GlyphAtlas {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    layout: AtlasLayout,
    slots: SlotMap,
    scratch: Vec<u8>,
}

impl GlyphAtlas {
    pub fn new(device: &wgpu::Device, metrics: CellMetrics) -> Self {
        let layout = AtlasLayout::new(metrics);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glyph atlas"),
            size: wgpu::Extent3d {
                width: layout.size,
                height: layout.size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        tracing::info!(
            size = layout.size,
            slots = layout.capacity(),
            "glyph atlas created"
        );
        Self {
            texture,
            view,
            layout,
            slots: SlotMap::new(layout.capacity()),
            scratch: Vec::new(),
        }
    }

    /// How many slots hold a glyph.
    #[cfg(test)]
    pub fn slot_count(&self) -> usize {
        self.slots.len()
    }

    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub fn layout(&self) -> AtlasLayout {
        self.layout
    }

    /// Forgets every glyph. The texture keeps its pixels, but they are overwritten
    /// as new glyphs are assigned the slots again.
    pub fn reset(&mut self) {
        self.slots.clear();
    }

    /// The slot holding what `cell` shows in `face`, rasterizing and uploading it the
    /// first time.
    ///
    /// Returns `None` when the atlas is full.
    pub fn slot_for(
        &mut self,
        queue: &wgpu::Queue,
        font: &mut Font,
        cell: &CellGlyphs,
        face: FaceStyle,
    ) -> Option<u32> {
        self.slot_with(queue, cell, face, |out| {
            font.rasterize_cell(cell, face, out)
        })
    }

    /// The slot holding what `cell` shows in `face`, drawn by `rasterize` into a bitmap
    /// of one slot the first time.
    ///
    /// Returns `None` when the atlas is full.
    pub fn slot_with(
        &mut self,
        queue: &wgpu::Queue,
        cell: &CellGlyphs,
        face: FaceStyle,
        rasterize: impl FnOnce(&mut Vec<u8>),
    ) -> Option<u32> {
        if cell.is_blank() {
            return Some(BLANK_SLOT);
        }
        if let Some(slot) = self.slots.get((*cell, face)) {
            return Some(slot);
        }
        let slot = self.slots.insert((*cell, face))?;

        rasterize(&mut self.scratch);
        let (x, y) = self.layout.origin(slot);
        let (width, height) = self.layout.cell;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &self.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            &self.scratch,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        Some(slot)
    }
}

/// The bit of a glyph slot that says the glyph is in the color atlas.
pub(crate) const COLOR_BIT: u32 = 1 << 31;

/// The atlas of the glyphs that are images in color, as emoji are: four bytes per pixel of
/// premultiplied RGBA, in slots of the same size and layout as those of [`GlyphAtlas`].
///
/// Text almost never has color, so the texture only exists once a color glyph needs a
/// slot. Until then there is a 1×1 texture in its place, so the bindings of the shader are
/// the same.
pub(crate) struct ColorAtlas {
    placeholder_view: wgpu::TextureView,
    created: Option<CreatedColorAtlas>,
    layout: AtlasLayout,
    uploads: usize,
}

struct CreatedColorAtlas {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    slots: SlotMap,
}

impl ColorAtlas {
    pub fn new(device: &wgpu::Device, metrics: CellMetrics) -> Self {
        let placeholder = Self::texture(device, "color atlas placeholder", 1);
        let placeholder_view = placeholder.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            placeholder_view,
            created: None,
            layout: AtlasLayout::new(metrics),
            uploads: 0,
        }
    }

    fn texture(device: &wgpu::Device, label: &str, size: u32) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    /// The texture the shader binds: the atlas, or the placeholder if it does not exist.
    pub fn view(&self) -> &wgpu::TextureView {
        self.created
            .as_ref()
            .map_or(&self.placeholder_view, |atlas| &atlas.view)
    }

    /// Creates the atlas if it does not exist, and says whether it just did: the bind
    /// group must then be made again, to point at it.
    pub fn ensure(&mut self, device: &wgpu::Device) -> bool {
        if self.created.is_some() {
            return false;
        }
        let texture = Self::texture(device, "color atlas", self.layout.size);
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        tracing::info!(
            size = self.layout.size,
            slots = self.layout.capacity(),
            "color atlas created"
        );
        self.created = Some(CreatedColorAtlas {
            texture,
            view,
            slots: SlotMap::new(self.layout.capacity()),
        });
        true
    }

    /// Forgets every glyph. The texture, if there is one, keeps its pixels until the slots
    /// are given again.
    pub fn reset(&mut self) {
        if let Some(atlas) = &mut self.created {
            atlas.slots.clear();
        }
    }

    /// The slot holding what `cell` shows, rasterizing and uploading it the first time.
    /// The atlas must exist (see [`ColorAtlas::ensure`]). Returns `None` when it is full.
    pub fn slot_for(
        &mut self,
        queue: &wgpu::Queue,
        font: &mut Font,
        cell: &CellGlyphs,
        scratch: &mut Vec<u8>,
    ) -> Option<u32> {
        self.slot_with(queue, cell, scratch, |out| {
            font.rasterize_color_cell(cell, out)
        })
    }

    /// The slot holding what `cell` shows, drawn by `rasterize` into a bitmap of one slot
    /// the first time, as [`ColorAtlas::slot_for`] does.
    pub fn slot_with(
        &mut self,
        queue: &wgpu::Queue,
        cell: &CellGlyphs,
        scratch: &mut Vec<u8>,
        rasterize: impl FnOnce(&mut Vec<u8>),
    ) -> Option<u32> {
        let atlas = self.created.as_mut()?;
        // A color glyph looks the same in every face.
        let key = (*cell, FaceStyle::REGULAR);
        if let Some(slot) = atlas.slots.get(key) {
            return Some(slot);
        }
        let slot = atlas.slots.insert(key)?;
        rasterize(scratch);
        let (x, y) = self.layout.origin(slot);
        let (width, height) = self.layout.cell;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &atlas.texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            scratch,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        self.uploads += 1;
        Some(slot)
    }

    /// Whether the atlas has been created.
    #[cfg(test)]
    pub fn is_created(&self) -> bool {
        self.created.is_some()
    }

    /// How many glyphs were uploaded.
    #[cfg(test)]
    pub fn uploads(&self) -> usize {
        self.uploads
    }

    #[cfg(test)]
    pub fn slot_count(&self) -> usize {
        self.created.as_ref().map_or(0, |atlas| atlas.slots.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: FaceStyle = FaceStyle::REGULAR;

    fn glyph(ch: char) -> CellGlyphs {
        CellGlyphs::single(ch as u16)
    }

    fn metrics(width: u32, height: u32) -> CellMetrics {
        CellMetrics {
            width,
            height,
            baseline: height * 3 / 4,
        }
    }

    #[test]
    fn typical_cells_fit_in_the_default_atlas() {
        let layout = AtlasLayout::new(metrics(17, 33));
        assert_eq!(layout.size, 512);
        assert_eq!((layout.per_row, layout.per_col), (30, 15));
        assert_eq!(layout.capacity(), 450);
    }

    #[test]
    fn huge_cells_make_the_atlas_grow() {
        let layout = AtlasLayout::new(metrics(120, 240));
        assert!(layout.size > 512);
        assert!(layout.capacity() >= MIN_SLOTS);
    }

    #[test]
    fn tiny_cells_do_not_divide_by_zero() {
        let layout = AtlasLayout::new(metrics(0, 0));
        assert!(layout.capacity() >= MIN_SLOTS);
    }

    #[test]
    fn the_same_character_in_two_faces_gets_two_slots() {
        let mut slots = SlotMap::new(10);
        let bold = FaceStyle {
            bold: true,
            italic: false,
        };
        let regular = slots.insert((glyph('a'), R)).unwrap();
        let heavy = slots.insert((glyph('a'), bold)).unwrap();
        assert_ne!(regular, heavy);
        assert_eq!(slots.get((glyph('a'), bold)), Some(heavy));
    }

    #[test]
    fn slot_origins_tile_the_atlas_without_overlap() {
        let layout = AtlasLayout::new(metrics(17, 33));
        assert_eq!(layout.origin(0), (0, 0));
        assert_eq!(layout.origin(1), (17, 0));
        assert_eq!(layout.origin(30), (0, 33));
        let last = layout.origin(layout.capacity() - 1);
        assert!(last.0 + 17 <= layout.size && last.1 + 33 <= layout.size);
    }

    #[test]
    fn slots_are_unique_and_skip_the_blank_slot() {
        let mut slots = SlotMap::new(10);
        let a = slots.insert((glyph('a'), R)).unwrap();
        let b = slots.insert((glyph('b'), R)).unwrap();
        assert_eq!((a, b), (1, 2));
        assert_eq!(slots.get((glyph('a'), R)), Some(1));
        assert_eq!(slots.get((glyph('c'), R)), None);
    }

    #[test]
    fn the_map_reports_when_it_is_full_and_recovers_after_clearing() {
        let mut slots = SlotMap::new(3);
        assert!(slots.insert((glyph('a'), R)).is_some());
        assert!(slots.insert((glyph('b'), R)).is_some());
        assert_eq!(slots.insert((glyph('c'), R)), None);
        slots.clear();
        assert_eq!(slots.len(), 0);
        assert_eq!(slots.insert((glyph('c'), R)), Some(1));
    }
}

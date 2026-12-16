//! The vertex-free upload of the v2 Field–Region Complex.
//!
//! Three storage buffers: cell coordinates, 64-byte headers, and the 32-byte
//! plane side table. The data is a projection of [`HolonComplex`], not a second
//! scene description; the future resolve pass indexes these arrays directly.

use rheo_dzog::holon::{HOLON_CELL_BYTES, HOLON_HEADER_BYTES, HOLON_PLANE_BYTES, HolonPack};

/// A GPU-resident copy of one packed complex.
pub struct HolonBuffer {
    pub cells: wgpu::Buffer,
    pub headers: wgpu::Buffer,
    pub planes: wgpu::Buffer,
    pub index: wgpu::Buffer,
    pub dims: [u32; 3],
    pub support_origin: [f32; 3],
    pub support_cell: f32,
    pub region_count: u32,
    pub plane_count: u32,
}

impl HolonBuffer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, pack: &HolonPack) -> Self {
        let buffer = |label: &str, bytes: &[u8], usage: wgpu::BufferUsages| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: (bytes.len() as u64).max(4),
                usage,
                mapped_at_creation: false,
            });
            if !bytes.is_empty() {
                queue.write_buffer(&buffer, 0, bytes);
            }
            buffer
        };
        let usage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let index_bytes: Vec<u8> = pack
            .index
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        Self {
            cells: buffer("dzog holon cells", &pack.cells, usage),
            headers: buffer("dzog holon headers", &pack.headers, usage),
            planes: buffer("dzog holon planes", &pack.planes, usage),
            index: buffer("dzog holon index", &index_bytes, usage),
            dims: pack.dims,
            support_origin: pack.support_origin,
            support_cell: pack.support_cell,
            region_count: pack.region_count,
            plane_count: pack.plane_count,
        }
    }

    pub fn counts(&self) -> (u32, u32) {
        (self.region_count, self.plane_count)
    }

    /// Byte sizes of the three buffers, for residency accounting.
    pub fn bytes(&self) -> u64 {
        self.cells.size() + self.headers.size() + self.planes.size() + self.index.size()
    }
}

/// Fixed-capacity GPU table used by the product renderer. The bind group is
/// created once; an upload rewrites the arrays and the params. A region is
/// addressed by the dense cell index: 0 empty, `header + 1` otherwise.
pub const MAX_HOLON_REGIONS: usize = 131072;
pub const MAX_HOLON_PLANES: usize = 131072;
pub const MAX_HOLON_DIMS: usize = 192;

pub struct HolonTable {
    pub cells: wgpu::Buffer,
    pub headers: wgpu::Buffer,
    pub planes: wgpu::Buffer,
    pub index: wgpu::Buffer,
    pub params: wgpu::Buffer,
    pub region_count: u32,
    pub plane_count: u32,
    pub used_bytes: u64,
    /// The CPU-side pack is retained so the one complex also projects into the
    /// coarse GI support. It is not a second upload path.
    pub pack: Option<rheo_dzog::holon::HolonPack>,
    /// Bumped on every upload; the resolve pass uses it to dirty the GI bricks.
    pub generation: u64,
    /// The support was already projected by the scene's complex; the renderer
    /// must not re-project it per frame.
    pub support_projected: bool,
}

impl HolonTable {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let storage = wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST;
        let make = |label: &str, size: u64, usage: wgpu::BufferUsages| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        let cells = make(
            "dzog holon cells",
            (MAX_HOLON_REGIONS * HOLON_CELL_BYTES) as u64,
            storage,
        );
        let headers = make(
            "dzog holon headers",
            (MAX_HOLON_REGIONS * HOLON_HEADER_BYTES) as u64,
            storage,
        );
        let planes = make(
            "dzog holon planes",
            (MAX_HOLON_PLANES * HOLON_PLANE_BYTES) as u64,
            storage,
        );
        let index = make(
            "dzog holon index",
            (MAX_HOLON_DIMS * MAX_HOLON_DIMS * MAX_HOLON_DIMS * 4) as u64,
            storage,
        );
        let params = make(
            "dzog holon params",
            144,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        // Empty complex: zero index, zero region count.
        queue.write_buffer(
            &index,
            0,
            &vec![0u8; MAX_HOLON_DIMS * MAX_HOLON_DIMS * MAX_HOLON_DIMS * 4],
        );
        queue.write_buffer(&params, 0, &[0u8; 144]);
        Self {
            cells,
            headers,
            planes,
            index,
            params,
            region_count: 0,
            plane_count: 0,
            used_bytes: 0,
            pack: None,
            generation: 0,
            support_projected: false,
        }
    }

    pub fn upload(
        &mut self,
        queue: &wgpu::Queue,
        pack: &rheo_dzog::holon::HolonPack,
    ) -> Result<(), String> {
        if pack.region_count as usize > MAX_HOLON_REGIONS {
            return Err(format!(
                "holon regions {} exceed {MAX_HOLON_REGIONS}",
                pack.region_count
            ));
        }
        if pack.plane_count as usize > MAX_HOLON_PLANES {
            return Err(format!(
                "holon planes {} exceed {MAX_HOLON_PLANES}",
                pack.plane_count
            ));
        }
        if pack.dims.iter().any(|dim| *dim as usize > MAX_HOLON_DIMS) {
            return Err(format!(
                "holon dims {:?} exceed {MAX_HOLON_DIMS}",
                pack.dims
            ));
        }
        if !pack.cells.is_empty() {
            queue.write_buffer(&self.cells, 0, &pack.cells);
        }
        if !pack.headers.is_empty() {
            queue.write_buffer(&self.headers, 0, &pack.headers);
        }
        if !pack.planes.is_empty() {
            queue.write_buffer(&self.planes, 0, &pack.planes);
        }
        let index_bytes: Vec<u8> = pack
            .index
            .iter()
            .flat_map(|value| value.to_le_bytes())
            .collect();
        if !index_bytes.is_empty() {
            queue.write_buffer(&self.index, 0, &index_bytes);
        }
        let mut params = [0u8; 112];
        for (axis, value) in pack.support_origin.iter().enumerate() {
            params[axis * 4..axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
        params[12..16].copy_from_slice(&pack.support_cell.to_le_bytes());
        for (axis, value) in pack.dims.iter().enumerate() {
            params[16 + axis * 4..16 + axis * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
        params[28..32].copy_from_slice(&pack.region_count.to_le_bytes());
        // The GI visibility is active only when a boundary set is resident.
        params[32..36].copy_from_slice(&u32::from(pack.region_count > 0).to_le_bytes());
        // The plane-wedge AO is active only when the pack carries a 2+ plane
        // region. A one-plane shell/floor pack must not pay the 3x3x3 query.
        let wedges = pack
            .headers
            .chunks_exact(HOLON_HEADER_BYTES)
            .any(|header| u32::from_le_bytes(header[32..36].try_into().unwrap()) >= 2);
        params[36..40].copy_from_slice(&u32::from(wedges).to_le_bytes());
        // Role-tagged unfolded packs carry a complete inferred architectural
        // complex; the observed leaf mesh is their observed carrier, so the
        // redundant observed atom cells are not rendered as direct Holon walls.
        let role_tagged = pack.headers.chunks_exact(HOLON_HEADER_BYTES).any(|header| {
            u32::from_le_bytes(header[44..48].try_into().unwrap()) != 0
        });
        params[40..44].copy_from_slice(&u32::from(role_tagged).to_le_bytes());
        queue.write_buffer(&self.params, 0, &params);
        self.region_count = pack.region_count;
        self.plane_count = pack.plane_count;
        self.pack = Some(pack.clone());
        self.generation = self.generation.wrapping_add(1);
        self.used_bytes = pack.cells.len() as u64
            + pack.headers.len() as u64
            + pack.planes.len() as u64
            + index_bytes.len() as u64
            + 32;
        Ok(())
    }

    pub fn counts(&self) -> (u32, u32) {
        (self.region_count, self.plane_count)
    }

    pub fn bytes(&self) -> u64 {
        self.used_bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::holon::{HolonComplex, HolonPlane, HolonRegion, HolonSupport};
    use rheo_dzog::provenance::Origin;

    fn device() -> (wgpu::Device, wgpu::Queue) {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("adapter");
        let limits = adapter.limits();
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("dzog holon upload test"),
            required_features: wgpu::Features::empty(),
            required_limits: limits,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("device")
    }

    #[test]
    fn a_fixed_holon_table_uploads_one_region() {
        let support = HolonSupport::new([8, 8, 8], [0.0; 3], 0.25).expect("support");
        let mut complex = HolonComplex::new(support);
        let wall = HolonPlane::new([0.0, 0.0, 1.0], 0.0, 1.0, 0.0).expect("plane");
        complex
            .insert(
                [1, 1, 1],
                HolonRegion::from_planes(&[wall], 0, Origin::Observed).expect("region"),
            )
            .expect("insert");
        let pack = complex.pack();
        let (device, queue) = device();
        let mut table = HolonTable::new(&device, &queue);
        assert_eq!(table.counts(), (0, 0));
        table.upload(&queue, &pack).expect("upload");
        assert_eq!(table.counts(), (1, 1));
        assert!(table.bytes() > 0);
    }

    #[test]
    fn a_packed_complex_uploads_three_sized_buffers() {
        let support = HolonSupport::new([8, 8, 8], [0.0; 3], 0.25).expect("support");
        let mut complex = HolonComplex::new(support);
        let wall = HolonPlane::new([0.0, 0.0, 1.0], 0.0, 1.0, 0.0).expect("plane");
        complex
            .insert(
                [1, 1, 1],
                HolonRegion::from_planes(&[wall], 0, Origin::Observed).expect("region"),
            )
            .expect("insert");
        let pack = complex.pack();
        let (device, queue) = device();
        let uploaded = HolonBuffer::new(&device, &queue, &pack);
        assert_eq!(uploaded.counts(), (1, 1));
        assert_eq!(uploaded.cells.size(), HOLON_CELL_BYTES as u64);
        assert_eq!(uploaded.headers.size(), HOLON_HEADER_BYTES as u64);
        assert_eq!(uploaded.planes.size(), HOLON_PLANE_BYTES as u64);
        assert_eq!(uploaded.index.size(), 8 * 8 * 8 * 4);
        assert_eq!(
            uploaded.bytes(),
            (HOLON_CELL_BYTES + HOLON_HEADER_BYTES + HOLON_PLANE_BYTES) as u64 + 8 * 8 * 8 * 4
        );
    }
}

impl HolonTable {
    /// Publish the tables for the AO/plane queries but keep the direct DDA and
    /// the GI visibility off. The scene's support is already the complex
    /// projection, so the support is not reprojected.
    pub fn upload_tables_only(
        &mut self,
        queue: &wgpu::Queue,
        pack: &rheo_dzog::holon::HolonPack,
    ) -> Result<(), String> {
        self.upload(queue, pack)?;
        queue.write_buffer(&self.params, 28, &0u32.to_le_bytes());
        queue.write_buffer(&self.params, 32, &0u32.to_le_bytes());
        self.support_projected = true;
        Ok(())
    }
}

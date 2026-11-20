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
        self.cells.size()
            + self.headers.size()
            + self.planes.size()
            + self.index.size()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::holon::{
        HolonComplex, HolonPlane, HolonRegion, HolonSupport,
    };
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
            (HOLON_CELL_BYTES + HOLON_HEADER_BYTES + HOLON_PLANE_BYTES) as u64
                + 8 * 8 * 8 * 4
        );
    }
}

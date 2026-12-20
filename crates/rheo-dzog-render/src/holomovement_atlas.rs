//! HM5 sparse active pre-space atlas: deterministic CPU packing of the core
//! `HolomovementSeed` p-set/contact record into GPU storage buffers. The atlas
//! is the renderer-facing representation of the one pre-space complex; no
//! separate light/material/geometry table is created.

use bytemuck::{Pod, Zeroable};

use rheo_dzog::holomovement_bridge::CoreSeed;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
pub struct CoreAtlasHeader {
    pub region_count: u32,
    pub channel_count: u32,
    pub contact_count: u32,
    pub observation_count: u32,
}

/// CPU packing of the core seed's pre-space complex into flat GPU lanes.
#[derive(Clone, Debug, PartialEq)]
pub struct CoreAtlas {
    pub header: CoreAtlasHeader,
    /// Raw region ids (`u64` core ids truncated only if outside u32; ids are
    /// bounded by observed world regions).
    pub region_ids: Vec<u32>,
    /// Four floats per region: `[rank, measure, uncertainty, reserved]`.
    pub region_meta: Vec<f32>,
    /// Complex p-set lanes: `region * channels * 2` as `re, im` pairs.
    pub p_sets: Vec<f32>,
    /// Sparse directed contact rows.
    pub contact_from: Vec<u32>,
    pub contact_to: Vec<u32>,
    /// Complex contact weights: `re, im` pairs per contact entry.
    pub contact_weight: Vec<f32>,
}

impl CoreAtlas {
    pub fn from_seed(seed: &CoreSeed) -> Result<Self, String> {
        seed.validate()?;
        let pre = &seed.pre_space;
        let ids = pre.region_ids();
        if ids.len() > u32::MAX as usize || pre.p_sets.channels > u32::MAX as usize {
            return Err("core pre-space exceeds GPU atlas bounds".into());
        }
        let channels = pre.p_sets.channels;
        let mut region_ids = Vec::with_capacity(ids.len());
        let mut region_meta = Vec::with_capacity(ids.len() * 4);
        let mut p_sets = Vec::with_capacity(ids.len() * channels * 2);
        for (slot, region) in ids.iter().enumerate() {
            let _ = slot;
            if region.0 > u32::MAX as u64 {
                return Err("core region id exceeds GPU atlas u32 bound".into());
            }
            let chart = pre
                .regions
                .get(region)
                .ok_or_else(|| "core atlas missing region chart".to_string())?;
            region_ids.push(region.0 as u32);
            region_meta.extend_from_slice(&[
                chart.rank as f32,
                chart.measure as f32,
                chart.uncertainty as f32,
                0.0,
            ]);
            let values = pre
                .p_sets
                .values(*region)
                .ok_or_else(|| "core atlas missing region p-set".to_string())?;
            for value in values {
                p_sets.push(value.re as f32);
                p_sets.push(value.im as f32);
            }
        }
        let entries = pre.contact.entries();
        let mut contact_from = Vec::with_capacity(entries.len());
        let mut contact_to = Vec::with_capacity(entries.len());
        let mut contact_weight = Vec::with_capacity(entries.len() * 2);
        for entry in entries {
            if entry.from.0 > u32::MAX as u64 || entry.to.0 > u32::MAX as u64 {
                return Err("core contact id exceeds GPU atlas u32 bound".into());
            }
            contact_from.push(entry.from.0 as u32);
            contact_to.push(entry.to.0 as u32);
            contact_weight.push(entry.weight.re as f32);
            contact_weight.push(entry.weight.im as f32);
        }
        Ok(Self {
            header: CoreAtlasHeader {
                region_count: ids.len() as u32,
                channel_count: channels as u32,
                contact_count: entries.len() as u32,
                observation_count: seed.observations.len() as u32,
            },
            region_ids,
            region_meta,
            p_sets,
            contact_from,
            contact_to,
            contact_weight,
        })
    }

    /// Stable FNV-1a digest of the flat atlas lanes for parity/diagnostics.
    pub fn digest(&self) -> u64 {
        let mut hash = 1469598103934665603u64;
        let mut feed = |bytes: &[u8]| {
            for byte in bytes {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(1099511628211);
            }
        };
        feed(bytemuck::bytes_of(&self.header));
        for value in &self.region_ids {
            feed(&value.to_le_bytes());
        }
        for value in &self.region_meta {
            feed(&value.to_le_bytes());
        }
        for value in &self.p_sets {
            feed(&value.to_le_bytes());
        }
        for value in &self.contact_from {
            feed(&value.to_le_bytes());
        }
        for value in &self.contact_to {
            feed(&value.to_le_bytes());
        }
        for value in &self.contact_weight {
            feed(&value.to_le_bytes());
        }
        hash
    }

    pub fn total_bytes(&self) -> usize {
        std::mem::size_of::<CoreAtlasHeader>()
            + self.region_ids.len() * 4
            + self.region_meta.len() * 4
            + self.p_sets.len() * 4
            + self.contact_from.len() * 4
            + self.contact_to.len() * 4
            + self.contact_weight.len() * 4
    }
}

/// GPU-resident storage buffers for one uploaded core atlas.
pub struct CoreAtlasGpu {
    pub header: CoreAtlasHeader,
    pub header_buffer: wgpu::Buffer,
    pub region_ids: wgpu::Buffer,
    pub region_meta: wgpu::Buffer,
    pub p_sets: wgpu::Buffer,
    pub contact_from: wgpu::Buffer,
    pub contact_to: wgpu::Buffer,
    pub contact_weight: wgpu::Buffer,
}

impl CoreAtlasGpu {
    pub fn upload(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        atlas: &CoreAtlas,
    ) -> Result<Self, String> {
        let buffer = |label: &str, bytes: &[u8]| -> wgpu::Buffer {
            let size = (bytes.len().max(4)) as u64;
            let buf = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            if !bytes.is_empty() {
                queue.write_buffer(&buf, 0, bytes);
            }
            buf
        };
        let header_buffer = buffer(
            "dzog core atlas header",
            bytemuck::bytes_of(&atlas.header),
        );
        let region_ids = buffer(
            "dzog core atlas region ids",
            bytemuck::cast_slice(&atlas.region_ids),
        );
        let region_meta = buffer(
            "dzog core atlas region meta",
            bytemuck::cast_slice(&atlas.region_meta),
        );
        let p_sets = buffer(
            "dzog core atlas p-sets",
            bytemuck::cast_slice(&atlas.p_sets),
        );
        let contact_from = buffer(
            "dzog core atlas contact from",
            bytemuck::cast_slice(&atlas.contact_from),
        );
        let contact_to = buffer(
            "dzog core atlas contact to",
            bytemuck::cast_slice(&atlas.contact_to),
        );
        let contact_weight = buffer(
            "dzog core atlas contact weights",
            bytemuck::cast_slice(&atlas.contact_weight),
        );
        Ok(Self {
            header: atlas.header,
            header_buffer,
            region_ids,
            region_meta,
            p_sets,
            contact_from,
            contact_to,
            contact_weight,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::holomovement_bridge::{
        Complex, ContactMatrix, CoreSeed, ObservationOperator, OrderHierarchy, PSet,
        PreSpaceComplex, Provenance, RegionChart, RegionId,
    };

    fn mini_seed() -> CoreSeed {
        let regions = vec![
            RegionChart {
                id: RegionId(0),
                scale: 0,
                rank: 2,
                measure: 1.0,
                boundary: Vec::new(),
                provenance: Provenance::Observed,
                uncertainty: 0.0,
            },
            RegionChart {
                id: RegionId(1),
                scale: 0,
                rank: 2,
                measure: 2.0,
                boundary: Vec::new(),
                provenance: Provenance::Inferred,
                uncertainty: 0.1,
            },
        ];
        let mut pset = PSet::new(3).unwrap();
        pset.set(RegionId(0), vec![Complex::ONE, Complex::new(0.0, 1.0), Complex::new(2.0, 0.0)])
            .unwrap();
        pset.set(RegionId(1), vec![Complex::new(0.5, 0.0), Complex::ONE, Complex::new(1.0, -1.0)])
            .unwrap();
        let mut contact = ContactMatrix::new();
        contact.set(RegionId(0), RegionId(1), Complex::new(0.3, 0.2)).unwrap();
        contact.set(RegionId(1), RegionId(0), Complex::new(0.3, -0.2)).unwrap();
        let orders = vec![OrderHierarchy::from_samples(&[0.0, 1.0, 2.0], 2).unwrap()];
        let pre = PreSpaceComplex::new(regions, pset, contact, orders).unwrap();
        let observation = ObservationOperator::new(
            1,
            0,
            vec![(RegionId(0), Complex::ONE)],
            1.0,
            Provenance::Observed,
        )
        .unwrap();
        CoreSeed::new(pre, vec![observation], None, None).unwrap()
    }

    #[test]
    fn core_atlas_packs_seed_p_sets_contacts_and_digest_deterministically() {
        let seed = mini_seed();
        let atlas = CoreAtlas::from_seed(&seed).unwrap();
        assert_eq!(atlas.header.region_count, 2);
        assert_eq!(atlas.header.channel_count, 3);
        assert_eq!(atlas.header.contact_count, 2);
        assert_eq!(atlas.region_ids, vec![0, 1]);
        assert_eq!(atlas.region_meta.len(), 8);
        assert_eq!(atlas.p_sets.len(), 2 * 3 * 2);
        assert_eq!(atlas.contact_weight, vec![0.3, 0.2, 0.3, -0.2]);
        assert_eq!(atlas.total_bytes(), 16 + 8 + 32 + 48 + 8 + 8 + 16);
        let first = atlas.digest();
        let second = CoreAtlas::from_seed(&seed).unwrap().digest();
        assert_eq!(first, second);
        let mut other = atlas.clone();
        other.p_sets[1] = -1.0;
        assert_ne!(first, other.digest());
    }
}

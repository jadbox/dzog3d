//! Dzog renderer plugin boundary and CPU reference compositor.
//!
//! The renderer is a plugin over `rheo-dzog`; the engine names no pipeline.
//! This reference implements the composite law: a base
//! RGBA frame plus a scalar field contribution, with a per-pixel provenance bit
//! set only when the output differs from the base.
//!
//! The headless wgpu backend lives in [`gpu`]; `dzog-play` owns the window and
//! presentation. This crate owns the renderer; the engine names no pipeline.

pub mod blueprint;
pub mod unfold_forms;
pub mod pavilion;
pub mod budget;
pub mod bvh;
pub mod bvh_refit;
pub mod caustic;
pub mod fracture_wave;
pub mod deferred;
pub mod doom3;
pub mod field_scene;
pub mod geometry;
pub mod gpu;
pub mod core_transport;
pub mod holomovement_atlas;
pub mod holomovement_texture_projection;
pub mod holon_upload;
pub mod level;
pub mod material;
pub mod pages;
pub mod presentation_transport;
pub mod probe;
pub mod q2;
pub mod renderer_constants;
pub mod residency;
pub mod room;
pub mod shade3d;
pub mod surface_query;
pub mod topology;
pub mod terrain;

pub use deferred::{
    DeferredFrame, DeferredGpu, DeferredParams, Light, MAX_LIGHTS, deferred_shade_cpu,
};
pub use field_scene::{ActiveSet, FieldScene, FieldStratum, FieldView, PreparedFrame};
pub use geometry::{Aabb, ImpactPatch, SectorCurtain, SheetAxis};
pub use gpu::{FieldChannel, GpuComposite, gpe_field_values};
pub use material::MaterialSection;
pub use pages::FieldFrame;
pub use pages::{FieldPage, FieldPageTable, PageLod, PageProvenance};
pub use presentation_transport::{
    COMPOSITION_ADDITIVE, COMPOSITION_BLEND, COMPOSITION_CUTOUT, COMPOSITION_OPAQUE,
    MAX_PRESENTED_BILLBOARDS, MAX_SCREEN_LAYERS, PROCESS_METADATA_NONE,
    PROCESS_METADATA_ROW_BYTES, PROCESS_METADATA_SLOTS, PROCESS_PRIMITIVE_CAPSULE,
    PROCESS_PRIMITIVE_PANEL, PROCESS_PRIMITIVE_SPHERE, PresentationRecord,
    PresentationRecordKind, ProcessMetadataGpu, ProcessPrimitiveKind, ScreenComposite,
    composite_screen_layers, composition_code, composition_from_code,
    presentation_form_placeholder, process_metadata_bytes, process_metadata_rows,
    process_metadata_upload_bytes, validate_process_metadata_rows,
};
pub use probe::{RailHit, RailProbe, RailSample, WolfRoom, rail_cast, ray_aabb, room_certificate};
pub use room::{
    Capsule, MAX_CAPSULES, MAX_PANELS, Panel, PanelKind, RenderReport, RoomCamera, RoomLight,
    RoomRenderer, RoomScene, RoomSurfaceDispatch, upload_process_metadata_table,
    upload_surface_carrier_table,
};
pub use shade3d::{
    BrickShadeGpu, GBuffer, ShadeCamera, ShadeFrame, ShadeParams, gbuffer_cpu, shade_cpu,
};
pub use surface_query::{
    SURFACE_CARRIER_GPU_ROW_BYTES, SURFACE_CARRIER_KIND_COUNT, SURFACE_QUERY_SCHEMA, SupportDigest,
    SupportKey, SurfaceCarrier, SurfaceCarrierGpu, SurfaceCarrierGpuTable, SurfaceCarrierRecord,
    SurfaceHit, SurfaceQuery, SurfaceRay, carrier_form_placeholder, join_provenance,
};

/// Plugin identity carried by the renderer adapter.
pub const PLUGIN_NAME: &str = "rheo.dzog.render";
pub const PLUGIN_API: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PluginDescriptor {
    pub name: &'static str,
    pub api: u32,
}

pub const fn descriptor() -> PluginDescriptor {
    PluginDescriptor {
        name: PLUGIN_NAME,
        api: PLUGIN_API,
    }
}

/// Composite controls; all values are per-frame data, not constants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CompositeParams {
    /// Field contribution scale.
    pub gain: f32,
    /// Field contribution offset.
    pub bias: f32,
    /// Set the per-pixel provenance bit on changed pixels.
    pub provenance: bool,
    /// Palette levels for the 2D path; `0` or `1` disables quantization.
    pub palette_levels: u32,
}

impl Default for CompositeParams {
    fn default() -> Self {
        Self {
            gain: 1.0,
            bias: 0.0,
            provenance: true,
            palette_levels: 0,
        }
    }
}

/// Composited frame plus the per-pixel field-provenance bit.
#[derive(Clone, Debug, PartialEq)]
pub struct CompositeFrame {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<[u8; 4]>,
    pub field_bit: Vec<bool>,
}

/// Composite a scalar field over a base RGBA frame.
///
/// The field is added equally to RGB and alpha is preserved. A pixel's bit is
/// set iff `provenance` is on and the quantized output differs from the base.
pub fn composite(
    base: &[[u8; 4]],
    field: &[f32],
    width: usize,
    height: usize,
    params: CompositeParams,
) -> Result<CompositeFrame, String> {
    if width == 0 || height == 0 {
        return Err("frame dimensions must be non-zero".into());
    }
    let len = width
        .checked_mul(height)
        .ok_or_else(|| "frame dimensions overflow".to_string())?;
    if base.len() != len {
        return Err(format!("base has {} pixels, expected {len}", base.len()));
    }
    if field.len() != len {
        return Err(format!("field has {} cells, expected {len}", field.len()));
    }
    if !params.gain.is_finite() || !params.bias.is_finite() {
        return Err("composite gain/bias must be finite".into());
    }
    if params.palette_levels == 1 || params.palette_levels > 256 {
        return Err("palette levels must be 0 or 2..=256".into());
    }
    let palette_step = if params.palette_levels >= 2 {
        255.0 / (params.palette_levels - 1) as f32
    } else {
        1.0
    };
    let quantize = |value: f32| {
        if params.palette_levels >= 2 {
            (value / palette_step).round() * palette_step
        } else {
            value
        }
    };

    let mut rgba = Vec::with_capacity(len);
    let mut field_bit = Vec::with_capacity(len);
    for (index, (&source, &value)) in base.iter().zip(field).enumerate() {
        if !value.is_finite() {
            return Err(format!("field cell {index} is not finite"));
        }
        let contribution = params.bias + params.gain * value;
        if !contribution.is_finite() {
            return Err(format!("field contribution {index} is not finite"));
        }
        let shade =
            |channel: u8| quantize((f32::from(channel) + contribution).clamp(0.0, 255.0)) as u8;
        let output = [
            shade(source[0]),
            shade(source[1]),
            shade(source[2]),
            source[3],
        ];
        field_bit.push(params.provenance && output != source);
        rgba.push(output);
    }

    Ok(CompositeFrame {
        width,
        height,
        rgba,
        field_bit,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Vec<[u8; 4]> {
        vec![[10, 20, 30, 255], [200, 100, 50, 128]]
    }

    #[test]
    fn zero_field_preserves_the_base_and_clears_the_bit() {
        let frame = composite(&base(), &[0.0, 0.0], 2, 1, CompositeParams::default()).unwrap();
        assert_eq!(frame.rgba, base());
        assert_eq!(frame.field_bit, vec![false, false]);
    }

    #[test]
    fn field_shading_sets_the_bit_and_clamps() {
        let frame = composite(&base(), &[10.0, 100.0], 2, 1, CompositeParams::default()).unwrap();
        assert_eq!(frame.rgba[0], [20, 30, 40, 255]);
        assert_eq!(frame.rgba[1], [255, 200, 150, 128]);
        assert_eq!(frame.field_bit, vec![true, true]);
        assert_eq!(frame.rgba[1][3], 128, "alpha is preserved");
    }

    #[test]
    fn provenance_can_be_disabled() {
        let params = CompositeParams {
            provenance: false,
            ..CompositeParams::default()
        };
        let frame = composite(&base(), &[1.0, 2.0], 2, 1, params).unwrap();
        assert_eq!(frame.field_bit, vec![false, false]);
    }

    #[test]
    fn zero_gain_has_no_effect() {
        let params = CompositeParams {
            gain: 0.0,
            ..CompositeParams::default()
        };
        let frame = composite(&base(), &[100.0, -100.0], 2, 1, params).unwrap();
        assert_eq!(frame.rgba, base());
        assert_eq!(frame.field_bit, vec![false, false]);
    }

    #[test]
    fn palette_quantizes_and_zero_field_stays_observed() {
        let base = vec![[0, 85, 170, 255], [255, 170, 85, 128]];
        let params = CompositeParams {
            gain: 50.0,
            bias: 0.0,
            provenance: true,
            palette_levels: 4,
        };
        let zero = composite(&base, &[0.0, 0.0], 2, 1, params).unwrap();
        assert_eq!(zero.rgba, base);
        assert_eq!(zero.field_bit, vec![false, false]);
        let field = composite(&base, &[1.0, 1.0], 2, 1, params).unwrap();
        for (pixel, source) in field.rgba.iter().zip(&base) {
            assert!(
                pixel[..3].iter().all(|channel| channel % 85 == 0),
                "palette leaked {pixel:?}"
            );
            assert_eq!(pixel[3], source[3]);
        }
        assert_eq!(
            field.field_bit,
            field
                .rgba
                .iter()
                .zip(&base)
                .map(|(pixel, source)| pixel != source)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn invalid_palette_levels_are_refused() {
        let bad = CompositeParams {
            palette_levels: 1,
            ..CompositeParams::default()
        };
        assert!(composite(&base(), &[0.0, 0.0], 2, 1, bad).is_err());
        let bad = CompositeParams {
            palette_levels: 257,
            ..CompositeParams::default()
        };
        assert!(composite(&base(), &[0.0, 0.0], 2, 1, bad).is_err());
    }

    #[test]
    fn mismatched_lengths_are_refused() {
        assert!(composite(&base(), &[0.0], 2, 1, CompositeParams::default()).is_err());
        assert!(composite(&base(), &[0.0, 0.0], 3, 1, CompositeParams::default()).is_err());
        assert!(composite(&[], &[], 0, 1, CompositeParams::default()).is_err());
    }

    #[test]
    fn non_finite_field_is_refused() {
        assert!(composite(&base(), &[f32::NAN, 0.0], 2, 1, CompositeParams::default()).is_err());
        let bad = CompositeParams {
            gain: f32::INFINITY,
            ..CompositeParams::default()
        };
        assert!(composite(&base(), &[0.0, 0.0], 2, 1, bad).is_err());
    }

    #[test]
    fn plugin_descriptor_is_stable() {
        let descriptor = descriptor();
        assert_eq!(descriptor.name, "rheo.dzog.render");
        assert_eq!(descriptor.api, 1);
    }
}

#[cfg(test)]
pub(crate) mod test_lock {
    use std::sync::{Mutex, MutexGuard};

    static GPU: Mutex<()> = Mutex::new(());

    pub(crate) fn gpu() -> MutexGuard<'static, ()> {
        GPU.lock().unwrap_or_else(|poison| poison.into_inner())
    }
}

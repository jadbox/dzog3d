use bytemuck::{bytes_of, from_bytes};
use rheo_algebra::{Cl4_0, FieldFrame, GpuFieldFrame, Pga3};
use std::mem::{align_of, size_of};

#[test]
fn algebra_types_have_fixed_gpu_layouts() {
    assert_eq!(size_of::<Cl4_0>(), 64);
    assert_eq!(align_of::<Cl4_0>(), 64);
    assert_eq!(size_of::<Pga3>(), 64);
    assert_eq!(align_of::<Pga3>(), 64);
    assert_eq!(size_of::<GpuFieldFrame>(), 96);
    assert_eq!(align_of::<GpuFieldFrame>(), 8);
}

#[test]
fn gpu_frame_bytes_roundtrip() {
    let frame = FieldFrame::new(3, [1.0, 2.0, 3.0], 0.25, Pga3::identity()).unwrap();
    let gpu = frame.to_gpu();
    let bytes = bytes_of(&gpu);
    assert_eq!(bytes.len(), 96);
    let back: &GpuFieldFrame = from_bytes(bytes);
    assert_eq!(back, &gpu);
    assert_eq!(back.to_frame().unwrap().origin, frame.origin);
}

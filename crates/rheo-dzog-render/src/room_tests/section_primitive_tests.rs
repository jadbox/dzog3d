    use super::*;
    use crate::field_scene::{SECTION_NORMAL_MASK, SECTION_PRIMITIVE_MASK};

    #[test]
    fn shader_section_primitives_match_the_cpu_table() {
        let mask = format!(
            "const SECTION_PRIMITIVE_MASK: u32 = 0x{:X}u;",
            SECTION_PRIMITIVE_MASK
        );
        let sphere = format!(
            "const SECTION_PRIMITIVE_SPHERE: u32 = 0x{:X}u;",
            SECTION_PRIMITIVE_SPHERE
        );
        assert!(room_shader_source().contains(&mask), "shader primitive mask drifted");
        assert!(room_shader_source().contains(&sphere), "shader sphere primitive drifted");
        assert!(
            room_shader_source().contains("trace_sphere(ro, rd, hit.t, instance.base, instance.count)"),
            "the one traversal does not dispatch the sphere primitive"
        );
        assert!(
            room_shader_source().contains("(section.flags & SECTION_PRIMITIVE_MASK) != 0u"),
            "the shadow loop does not skip non-capsule implicit primitives"
        );
    }

    #[test]
    fn shader_uses_the_clifford_refraction_element() {
        for needle in [
            "struct CliffordRadiance",
            "fn snell_versor",
            "fn versor_rotate",
            "fn clifford_reflect",
            "fn curvature_jacobian",
            "vec4<f32>(transmitted * absorb",
            "element.scalar_coherence.rgb * element.flux_dir_conc.w",
            "vec4<f32>(path, jacobian, length(exit_p - hit.p), 0.0)",
        ] {
            assert!(room_shader_source().contains(needle), "missing {needle}");
        }
    }

    #[test]
    fn primitive_bits_and_normal_bits_are_disjoint() {
        assert_eq!(SECTION_PRIMITIVE_MASK & SECTION_NORMAL_MASK, 0);
        assert_eq!(
            SECTION_PRIMITIVE_SPHERE & SECTION_PRIMITIVE_MASK,
            SECTION_PRIMITIVE_SPHERE
        );
        assert_eq!(SECTION_PRIMITIVE_CAPSULE & SECTION_PRIMITIVE_MASK, 0);
    }

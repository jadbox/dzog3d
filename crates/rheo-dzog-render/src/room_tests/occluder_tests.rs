    use super::*;

    #[test]
    fn capsule_blocks_the_shadow_segment() {
        let capsule = Capsule::new([-1.0, 1.0, 0.0], [1.0, 1.0, 0.0], 0.1, [0.0; 3], 0.0);
        let occluders = RoomOccluders {
            panels: &[],
            capsules: &[capsule],
            spheres: &[],
            optics: None,
        };
        assert_eq!(
            occluders.transport([0.0, 0.0, 2.0], [0.0, 2.0, -2.0]),
            [0.0; 3]
        );
        assert_eq!(
            occluders.transport([0.0, 0.0, 2.0], [0.0, 0.0, -2.0]),
            [1.0; 3]
        );
    }

    #[test]
    fn opaque_sphere_blocks_but_transmissive_sphere_does_not() {
        let opaque = Sphere {
            center: [0.0; 3],
            radius: 0.5,
            material: crate::room::PhysicalMaterial {
                albedo: [1.0; 3],
                emission: 0.0,
                transmission: 0.0,
                ior: 1.4,
                metallic: 0.0,
                roughness: 0.0,
                absorption: [0.0; 3],
                density: 0.0,
                ..Default::default()
            },
            surface: None,
        };
        let mut glass = opaque;
        glass.material.transmission = 1.0;
        let opaque_occluders = RoomOccluders {
            panels: &[],
            capsules: &[],
            spheres: &[opaque],
            optics: None,
        };
        let glass_occluders = RoomOccluders {
            spheres: &[glass],
            ..opaque_occluders
        };
        assert_eq!(
            opaque_occluders.transport([0.0, 0.0, 2.0], [0.0, 0.0, -2.0]),
            [0.0; 3]
        );
        assert_eq!(
            glass_occluders.transport([0.0, 0.0, 2.0], [0.0, 0.0, -2.0]),
            [1.0; 3]
        );
    }

    #[test]
    fn optical_transport_multiplies_with_structural_occlusion() {
        let capsule = Capsule::new([-1.0, 0.5, 0.0], [1.0, 0.5, 0.0], 0.1, [0.0; 3], 0.0);
        let mut field = OpticalField::new([-1.0, -1.0, -1.0], [1.0, 1.0, 1.0], [8, 8, 8]).unwrap();
        field
            .stamp_sphere([0.0, -0.5, 0.0], 0.4, [1.0, 0.2, 0.2], 1.0, None)
            .unwrap();
        let occluders = RoomOccluders {
            panels: &[],
            capsules: &[capsule],
            spheres: &[],
            optics: Some(&field),
        };
        assert_eq!(
            occluders.transport([0.0, 0.0, 2.0], [0.0, 1.0, -2.0]),
            [0.0; 3]
        );
        let tinted = occluders.transport([0.0, -0.5, 2.0], [0.0, -0.5, -2.0]);
        assert!(tinted[0] < tinted[1], "tint {tinted:?}");
    }

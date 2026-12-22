    use super::{select_support_authority, APERTURE_SUB};
    use rheo_dzog::holon::{HolonComplex, HolonPlane, HolonRegion, HolonSupport};
    use rheo_dzog::provenance::Origin;

    #[test]
    fn observed_frame_support_is_used_exactly_without_a_pack() {
        let support = vec![1u8, 0, 2, 1];
        let aperture = vec![1.0f32, 0.0, 0.5, 1.0];
        let selected_support = select_support_authority(
            None,
            [2, 1, 2],
            [0.0; 3],
            [2.0, 1.0, 2.0],
            Some((&support, [2, 1, 2], &aperture)),
        )
        .expect("selection")
        .expect("frame authority");
        assert_eq!(selected_support.0, support);
        assert_eq!(selected_support.1, [2, 1, 2]);
        assert_eq!(selected_support.2, aperture);
        assert!(selected_support.3.is_none());
    }

    #[test]
    fn subcell_aperture_transmission_is_directional() {
        use super::{aperture_transmission_between, APERTURE_SUB};
        let dims = [3, 1, 1];
        let sub = APERTURE_SUB;
        let sub_dims = [dims[0] * sub, dims[1] * sub, dims[2] * sub];
        let mut fine = vec![1.0f32; sub_dims[0] * sub_dims[1] * sub_dims[2]];
        let index = |x: usize, y: usize, z: usize| (z * sub_dims[1] + y) * sub_dims[0] + x;
        // Center cell [1,0,0] has its low-x sub-cell slab blocked: a coarse
        // average of 0.5 that must not leak through the solid side.
        for z in 0..sub {
            for y in 0..sub {
                for x in 0..(sub / 2) {
                    fine[index(sub + x, y, z)] = 0.0;
                }
            }
        }
        assert_eq!(
            aperture_transmission_between(&fine, dims, sub, [1, 0, 0], [1, 0, 0]),
            1.0,
            "the open high-x side transmits to its free neighbor"
        );
        assert_eq!(
            aperture_transmission_between(&fine, dims, sub, [1, 0, 0], [-1, 0, 0]),
            0.0,
            "the blocked low-x slab stops transmission"
        );
    }

    #[test]
    fn the_pack_takes_precedence_over_the_frame() {
        let mut complex =
            HolonComplex::new(HolonSupport::new([2, 1, 2], [0.0; 3], 0.5).expect("support"));
        let plane = HolonPlane::new([0.0, 1.0, 0.0], 0.0, 1.0, 0.0).expect("plane");
        let region = HolonRegion::from_planes(&[plane], 0, Origin::Observed).expect("region");
        complex.insert([0, 0, 0], region).expect("insert");
        let pack = complex.pack();
        let frame_support = vec![1u8; 8];
        let frame_aperture = vec![1.0f32; 8];
        let selected_support = select_support_authority(
            Some(&pack),
            [2, 1, 2],
            [0.0; 3],
            [2.0, 1.0, 2.0],
            Some((&frame_support, [2, 1, 2], &frame_aperture)),
        )
        .expect("selection")
        .expect("pack authority");
        assert_eq!(
            selected_support.0[0], 2,
            "a pack cell with a partial fine wall is a coarse aperture"
        );
        assert!(selected_support.1[1] > 0, "the aperture count must be derived");
        assert!(
            selected_support.3.as_ref().is_some_and(|fine| fine.len()
                == 4 * APERTURE_SUB * APERTURE_SUB * APERTURE_SUB),
            "the pack path carries the sub-cell aperture grid"
        );
    }

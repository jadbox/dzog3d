    use super::*;
    #[test]
    fn architecture_provenance_sentinel_round_trips_all_origins() {
        use rheo_dzog::provenance::Origin;
        for origin in [
            Origin::Observed,
            Origin::Mirrored,
            Origin::Inferred,
            Origin::Hypothesized,
            Origin::Relit,
            Origin::Hybrid,
            Origin::Imported,
            Origin::NewInstance,
            Origin::Unsupported,
            Origin::Unknown,
        ] {
            let encoded = encode_architecture_provenance(origin);
            assert!(encoded <= ARCH_PROVENANCE_BASE);
            assert_eq!(decode_architecture_provenance(encoded), Some(origin));
        }
        assert_eq!(decode_architecture_provenance(1.0), None);
    }

    use super::*;
    use crate::field_scene::{DynamicMesh, DynamicPiece, SectionProvenance};

    fn mesh(sizes: &[usize]) -> DynamicMesh {
        let pieces = sizes
            .iter()
            .enumerate()
            .map(|(index, &count)| DynamicPiece {
                body: index as u64 + 1,
                key: index as u64,
                triangles: (0..count)
                    .map(|triangle| {
                        let x = (index * 4096 + triangle) as f32 * 0.001;
                        ObservedTriangle {
                            p0: [x, 0.0, 0.0, 0.0],
                            p1: [x + 0.001, 0.0, 0.0, 0.0],
                            p2: [x, 0.001, 0.0, 0.0],
                            ..ObservedTriangle::default()
                        }
                    })
                    .collect(),
                bounds_min: [x_margin(index), 0.0, 0.0],
                bounds_max: [x_margin(index) + 1.0, 1.0, 1.0],
                generation: 1,
            })
            .collect();
        DynamicMesh {
            pieces,
            generation: 1,
            provenance: SectionProvenance::Inferred,
        }
    }

    fn x_margin(index: usize) -> f32 {
        (index * 4096) as f32 * 0.001
    }

    /// Fold 4: the section mints the body key, so the array ordinal cannot
    /// decide a body's slot. Two bodies of one material share `key` but are
    /// distinct; a reordering assigns every body the same identity.
    #[test]
    fn body_identity_is_unique_and_order_independent() {
        let bodies = [
            DynamicPiece {
                body: 0x11,
                key: 7,
                triangles: Vec::new(),
                bounds_min: [0.0; 3],
                bounds_max: [1.0; 3],
                generation: 1,
            },
            DynamicPiece {
                body: 0x12,
                key: 7,
                triangles: Vec::new(),
                bounds_min: [2.0; 3],
                bounds_max: [3.0; 3],
                generation: 1,
            },
        ];
        let forward: Vec<_> = bodies
            .iter()
            .enumerate()
            .map(|(i, piece)| dynamic_piece_identity(piece, i as u32))
            .collect();
        let reversed: Vec<_> = bodies
            .iter()
            .rev()
            .enumerate()
            .map(|(i, piece)| dynamic_piece_identity(piece, i as u32))
            .collect();
        assert_ne!(forward[0], forward[1], "duplicate key, distinct bodies");
        assert_eq!(
            forward[0], reversed[1],
            "a body keeps its identity when the array order changes"
        );
        assert_eq!(forward[1], reversed[0]);
    }

    /// The occurrence counter is only the safety net for pieces that did not
    /// mint a body: a duplicate key still gets distinct identities.
    #[test]
    fn body_identity_falls_back_to_the_occurrence() {
        let piece = DynamicPiece {
            body: 0,
            key: 9,
            triangles: Vec::new(),
            bounds_min: [0.0; 3],
            bounds_max: [1.0; 3],
            generation: 1,
        };
        assert_ne!(
            dynamic_piece_identity(&piece, 0),
            dynamic_piece_identity(&piece, 1),
            "an unminted body still disambiguates by occurrence"
        );
    }

    /// The gate: a tear in one body must not move another body's slot. A body's
    /// identity depends on its minted key, not on any piece's triangle count.
    #[test]
    fn a_tear_does_not_move_the_other_body() {
        let intact = DynamicPiece {
            body: 0x21,
            key: 3,
            triangles: Vec::new(),
            bounds_min: [0.0; 3],
            bounds_max: [1.0; 3],
            generation: 1,
        };
        let mut tearing = DynamicPiece {
            body: 0x22,
            key: 3,
            triangles: Vec::new(),
            bounds_min: [2.0; 3],
            bounds_max: [3.0; 3],
            generation: 1,
        };
        let before = dynamic_piece_identity(&intact, 0);
        // The neighbour tears: fewer triangles, a new generation.
        tearing.triangles.truncate(0);
        tearing.generation = 2;
        let after = dynamic_piece_identity(&intact, 1);
        assert_eq!(
            before, after,
            "the intact body's slot identity is unchanged"
        );
        assert_ne!(
            dynamic_piece_identity(&tearing, 0),
            before,
            "the torn body is still a distinct slot"
        );
    }

    #[test]
    fn dynamic_piece_trees_stay_inside_the_fixed_node_range() {
        for sizes in [
            vec![3900usize],
            vec![3900, 50, 20],
            vec![4000, 500, 500, 500, 500],
            vec![3866, 40, 20, 10, 5],
            vec![1; 400],
        ] {
            let mesh = mesh(&sizes);
            let mut total = 0usize;
            for piece in &mesh.pieces {
                let (_, nodes, root) = build_piece_tree(piece, 0, 0);
                assert!(
                    nodes.len() <= piece_node_capacity(piece.triangles.len()),
                    "{} nodes for {} triangles",
                    nodes.len(),
                    piece.triangles.len()
                );
                assert!(root >= DYNAMIC_NODE_BASE as u32);
                total += nodes.len();
            }
            assert!(
                total <= MAX_DYNAMIC_NODES,
                "{total} nodes for {} pieces {:?}",
                sizes.len(),
                &sizes[..sizes.len().min(6)]
            );
        }
        // Many small pieces: each keeps one node and its own root.
        let sizes = vec![1usize; 400];
        let mesh = mesh(&sizes);
        let mut total = 0usize;
        for piece in &mesh.pieces {
            let (_, nodes, _root) = build_piece_tree(piece, 0, 0);
            assert_eq!(nodes.len(), 1);
            total += nodes.len();
        }
        assert!(total <= MAX_DYNAMIC_NODES);
    }

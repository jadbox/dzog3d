//! The pavilion family as one Holon blueprint.
//!
//! This is the Rust port of the fitted Python courtyard. The bay is a `Pga3`
//! translator orbit, the posts are `Line3`s carried by that orbit, and the
//! siding laps are `Plane3` offsets of the fitted wall. The visible panels and
//! the structural complex are projections of the same parts, so there is no
//! second geometry store.

use rheo_dzog::provenance::Origin;
use rheo_dzog::{Line3, Pga3, Plane3};

use crate::blueprint::{
    BlueprintMaterial, BlueprintProjection, HolonBlueprint, HolonForm, HolonPart,
};

/// Fitted pavilion parameters. Values are metres in the render frame.
#[derive(Clone, Copy, Debug)]
pub struct PavilionParams {
    pub floor: f32,
    pub wall_x: f32,
    pub roof_y: f32,
    pub room_min: [f32; 3],
    pub room_max: [f32; 3],
    pub post_rows: [f32; 2],
    pub bay: f32,
    pub bays: u32,
    pub start_z: f32,
    pub post_radius: f32,
    pub siding_pitch: f32,
    pub siding_count: u32,
    pub court: [f32; 4],
}

impl PavilionParams {
    /// The 2026-12-12 film-run fit.
    pub fn fitted() -> Self {
        Self {
            floor: -1.365,
            wall_x: 1.475,
            roof_y: 2.288,
            room_min: [-4.4, -1.6, -22.4],
            room_max: [4.0, 2.8, 0.45],
            post_rows: [-1.06, 1.155],
            bay: 2.5,
            bays: 6,
            start_z: -1.9,
            post_radius: 0.13,
            siding_pitch: 0.36,
            siding_count: 10,
            court: [-4.4, -22.4, 4.0, -15.2],
        }
    }
}

fn material(albedo: [f32; 3], roughness: f32) -> BlueprintMaterial {
    BlueprintMaterial {
        albedo,
        roughness,
        emission: 0.0,
    }
}

fn inferred(form: HolonForm, material_id: u32, mat: BlueprintMaterial) -> HolonPart {
    let mut part = HolonPart::new(form, material_id, mat);
    part.provenance = Origin::Inferred;
    part
}

/// Project the fitted family into the one complex, support and visible leaves.
pub fn pavilion_family(params: &PavilionParams) -> Result<BlueprintProjection, String> {
    if (0..3).any(|axis| params.room_max[axis] <= params.room_min[axis]) {
        return Err("pavilion room bounds are invalid".into());
    }
    let mut blueprint = HolonBlueprint::new(params.room_min, params.room_max, 0.25)?;
    let stone = material([0.26, 0.25, 0.23], 0.9);
    let wood = material([0.24, 0.16, 0.10], 0.85);
    let siding = material([0.30, 0.26, 0.22], 0.9);
    let leaf = material([0.07, 0.14, 0.06], 0.95);

    // One ground plane is the support relation; the court and pavilion share it.
    blueprint.push(inferred(
        HolonForm::Ground {
            min: [params.court[0], params.court[1]],
            max: [params.court[2], params.court[3]],
            y: params.floor,
            thickness: 0.06,
        },
        0,
        stone,
    ));
    // House wall and roof are solid sections of the same fit.
    blueprint.push(inferred(
        HolonForm::Box {
            min: [params.wall_x, params.floor, params.court[3]],
            max: [params.wall_x + 0.06, params.roof_y, params.room_max[2]],
        },
        1,
        siding,
    ));
    blueprint.push(inferred(
        HolonForm::Box {
            min: [params.court[0] + 0.2, params.roof_y, params.start_z - params.bay * (params.bays as f32 - 1.0) - 0.4],
            max: [params.wall_x + 0.12, params.roof_y + 0.09, params.room_max[2]],
        },
        2,
        wood,
    ));

    // The bay is one motor; the posts are its orbit, not a list of positions.
    let bay = Pga3::translator([0.0, 0.0, -params.bay])
        .ok_or("pavilion bay translator is invalid")?;
    let mut motor = Pga3::translator([0.0, 0.0, 0.0])
        .ok_or("pavilion identity is invalid")?;
    let wall_plane = Plane3::new([1.0, 0.0, 0.0], -params.wall_x)
        .ok_or("pavilion wall plane is invalid")?;
    for bay_index in 0..params.bays {
        let z = params.start_z;
        for row in params.post_rows {
            let post = Line3::through(
                [row, params.floor, z],
                [row, params.roof_y + 0.02, z],
            )
            .ok_or("pavilion post line is invalid")?;
            let line = motor.transform_line(&post).ok_or("pavilion post orbit failed")?;
            let a = line.closest_point([row, params.floor, z]);
            let b = line.closest_point([row, params.roof_y, z]);
            blueprint.push(inferred(
                HolonForm::Capsule {
                    a,
                    b,
                    radius: params.post_radius,
                    radius_b: params.post_radius,
                    blend: 0.0,
                    relief: 0.02,
                },
                3,
                wood,
            ));
        }
        // Cross beam at this bay.
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [params.post_rows[0] - 0.18, params.roof_y - 0.12, z],
                b: [params.post_rows[1] + 0.18, params.roof_y - 0.12, z],
                radius: 0.075,
                radius_b: 0.075,
                blend: 0.0,
                relief: 0.01,
            },
            3,
            wood,
        ));
        // A vertical batten on the wall follows the same bay orbit.
        let batten = Line3::through(
            [params.wall_x - 0.02, params.floor, z],
            [params.wall_x - 0.02, params.roof_y, z],
        )
        .ok_or("pavilion batten line is invalid")?;
        let batten = motor.transform_line(&batten).ok_or("pavilion batten orbit failed")?;
        let a = batten.closest_point([params.wall_x - 0.02, params.floor, z]);
        let b = batten.closest_point([params.wall_x - 0.02, params.roof_y, z]);
        blueprint.push(inferred(
            HolonForm::Capsule {
                a,
                b,
                radius: 0.03,
                radius_b: 0.03,
                blend: 0.0,
                relief: 0.005,
            },
            4,
            wood,
        ));
        motor = motor.geo_mul(&bay);
        let _ = bay_index;
    }

    // Siding laps are wall-plane offsets: one similar difference per lap.
    for lap in 0..params.siding_count {
        let plane = wall_plane.translated(0.03 + lap as f32 * params.siding_pitch);
        let x = -plane.offset;
        let y = params.floor + 0.12 + lap as f32 * params.siding_pitch;
        if y >= params.roof_y - 0.05 {
            break;
        }
        blueprint.push(inferred(
            HolonForm::Box {
                min: [x - 0.012, y, params.court[3]],
                max: [x, y + 0.024, params.room_max[2]],
            },
            4,
            siding,
        ));
    }

    // Longitudinal beams tie the bays into one frame.
    for row in params.post_rows {
        blueprint.push(inferred(
            HolonForm::Capsule {
                a: [row, params.roof_y - 0.21, params.start_z],
                b: [row, params.roof_y - 0.21, params.start_z - params.bay * params.bays as f32],
                radius: 0.06,
                radius_b: 0.06,
                blend: 0.0,
                relief: 0.01,
            },
            3,
            wood,
        ));
    }

    // Court boundary: four low hedges with a gate the colonnade opens through.
    let hedge_height = params.floor + 1.55;
    for (min, max) in [
        ([params.court[0], params.floor, params.court[1]], [params.court[0] + 0.34, hedge_height, params.court[3]]),
        ([params.court[2] - 0.34, params.floor, params.court[1]], [params.court[2], hedge_height, params.court[3]]),
        ([params.court[0], params.floor, params.court[1]], [params.court[2], hedge_height, params.court[1] + 0.34]),
        ([params.court[0], params.floor, params.court[3] - 0.28], [-1.55, hedge_height, params.court[3]]),
        ([1.55, params.floor, params.court[3] - 0.28], [params.court[2], hedge_height, params.court[3]]),
    ] {
        blueprint.push(inferred(HolonForm::Box { min, max }, 5, leaf));
    }

    blueprint.project()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rheo_dzog::projection::Occupancy;

    #[test]
    fn pavilion_family_is_one_complex_with_a_walkable_floor() {
        let params = PavilionParams::fitted();
        let projection = pavilion_family(&params).expect("pavilion projects");
        assert!(projection.stats.panels >= 3, "{:?}", projection.stats);
        assert!(projection.stats.capsules >= params.bays as usize * 3, "{:?}", projection.stats);
        assert!(projection.stats.regions > 0, "{:?}", projection.stats);
        let free = projection
            .support
            .cells
            .iter()
            .filter(|cell| matches!(cell, Occupancy::Free))
            .count();
        assert!(free > 0, "the court must retain walkable support");
        let pack = projection.complex.pack();
        let bytes = pack.to_bytes();
        assert_eq!(
            rheo_dzog::holon::HolonPack::from_bytes(&bytes)
                .expect("pack round trip")
                .region_count,
            pack.region_count
        );
    }

    #[test]
    fn posts_are_a_motor_orbit_not_a_position_table() {
        let params = PavilionParams::fitted();
        let bay = Pga3::translator([0.0, 0.0, -params.bay]).expect("bay");
        let post = Line3::through(
            [params.post_rows[0], params.floor, params.start_z],
            [params.post_rows[0], params.roof_y, params.start_z],
        )
        .expect("post");
        let mut motor = Pga3::translator([0.0, 0.0, 0.0]).expect("identity");
        for _ in 0..params.bays {
            let line = motor.transform_line(&post).expect("orbit");
            let base = line.closest_point([params.post_rows[0], params.floor, 0.0]);
            assert!(base[1] >= params.floor - 1.0e-3);
            assert!(line.unit_direction()[1].abs() > 0.999);
            motor = motor.geo_mul(&bay);
        }
    }
}

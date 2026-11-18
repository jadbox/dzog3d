//! T3.7 synthetic Wolf3D room and Quake rail probe.
//!
//! `cargo run -p rheo-dzog-render --release --example wolf_room_probe`

use rheo_dzog_render::{
    Aabb, DeferredParams, Light, RailProbe, ShadeCamera, ShadeParams, WolfRoom, deferred_shade_cpu,
    gbuffer_cpu, rail_cast, ray_aabb, room_certificate,
};

fn view() -> ShadeParams {
    ShadeParams {
        width: 160,
        height: 90,
        camera: ShadeCamera {
            origin: [16.0, 6.0, 2.0],
            forward: [0.0, 0.0, 1.0],
            right: [1.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            tan_half_fov: 0.8,
        },
        max_steps: 128,
        step: 0.5,
        density_scale: 1.0,
        light: [-0.4, 0.8, -0.2],
        background: [8, 12, 20, 255],
    }
}

fn base(width: usize, height: usize) -> Vec<[u8; 4]> {
    (0..width * height)
        .map(|index| {
            let x = (index % width) as u8;
            let y = (index / width) as u8;
            [16 + x / 8, 24 + y / 4, 40, 255]
        })
        .collect()
}

fn probe(origin: [f32; 3], direction: [f32; 3]) -> RailProbe {
    RailProbe {
        origin,
        direction,
        max_distance: 64.0,
        step: 0.25,
    }
}

fn main() {
    let room = WolfRoom::synthetic().unwrap();
    let total = room.field.table.slot_count();
    let active = room.field.table.active_count();
    println!(
        "Wolf3D room 32x32x40: {active}/{total} active bricks, Betti {:?}, hash {:#x}",
        room.signature.betti, room.signature.hash
    );

    let doorway = rail_cast(&room.field, &probe(room.spawn, [0.0, 0.0, 1.0])).unwrap();
    let hit = doorway.hit.unwrap();
    println!(
        "rail doorway: t={:.2}, z={:.2}, origin={}, normal.z={:.2}",
        hit.distance,
        hit.position[2],
        doorway.origin.label(),
        hit.normal[2]
    );

    let wall_probe = probe([4.0, 6.0, 2.0], [0.0, 0.0, 1.0]);
    let wall = rail_cast(&room.field, &wall_probe).unwrap().hit.unwrap();
    let analytic = ray_aabb(
        wall_probe.origin,
        wall_probe.direction,
        Aabb::new([0.0, 0.0, 18.0], [32.0, 32.0, 20.0]).unwrap(),
    )
    .unwrap()
    .unwrap();
    println!(
        "rail wall: t={:.2}, analytic={:.2}, error={:.2}",
        wall.distance,
        analytic,
        (wall.distance - analytic).abs()
    );

    let body = ray_aabb(room.spawn, [0.0, 0.0, 1.0], room.body)
        .unwrap()
        .unwrap();
    println!(
        "body before wall: body t={:.2}, world t={:.2}",
        body, hit.distance
    );

    let outside = rail_cast(&room.field, &probe([16.0, 6.0, -4.0], [0.0, 0.0, -1.0])).unwrap();
    println!(
        "outside support: hit={}, origin={}",
        outside.hit.is_some(),
        outside.origin.label()
    );

    let view = view();
    let base = base(160, 90);
    let gbuffer = gbuffer_cpu(&room.field, &view).unwrap();
    let lights = [Light::Directional {
        direction: [0.3, 0.5, 1.0],
        color: [1.0, 0.95, 0.85],
        intensity: 1.2,
    }];
    let frame = deferred_shade_cpu(&gbuffer, &lights, &base, &DeferredParams::default()).unwrap();
    println!(
        "deferred frame: {} covered pixels, {} changed",
        gbuffer.field_bit.iter().filter(|bit| **bit).count(),
        frame.rgba.iter().zip(&base).filter(|(a, b)| a != b).count()
    );

    let (assembly, certificate) = room_certificate(&room).unwrap();
    println!(
        "certificate: topology/assembly/load ok, assembly hash {:#x}",
        assembly.hash
    );

    let mut breached = room.topology.clone();
    breached.portals[1].traversable = true;
    let signature = breached.signature().unwrap();
    println!(
        "breach: topology changed={}, certificate invalidated={}",
        signature.hash != room.signature.hash,
        certificate.verify_topology(&signature).is_err()
    );
}

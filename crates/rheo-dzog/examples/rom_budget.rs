//! Isolated ROM/bundle load-budget probe (T3.5/T3.6).
//!
//! `cargo run -p rheo-dzog --release --example rom_budget`

use rheo_dzog::{
    BalancedPack, BalancedRom, BalancedTraining, BundleBudget, PodRom, RationalKrylovPack,
    RationalKrylovRom, RationalKrylovTraining, ResponseAssembly, ResponseMode, RomFallback,
    RomPack, RomTraining, Room, RoomPortalComplex,
};

fn snapshots() -> Vec<Vec<f64>> {
    let base = [0.5, -0.2, 0.3, 0.1, -0.4, 0.2];
    let a = [1.0, 0.5, -0.5, 0.2, 0.8, -0.3];
    let b = [0.2, -0.4, 0.6, 0.3, -0.2, 0.7];
    [-1.0, -0.5, 0.0, 0.5, 1.0]
        .iter()
        .map(|mu| {
            (0..6)
                .map(|index| base[index] + mu * a[index] + mu * mu * b[index])
                .collect()
        })
        .collect()
}

fn main() {
    let training = snapshots();
    let pod = PodRom::fit(&training, &training, 2, RomFallback::None).unwrap();
    let pod_packed = RomPack::from_rom(&pod);
    let pod_regenerated = RomTraining {
        training: training.clone(),
        validation: training.clone(),
        rank: 2,
        fallback: RomFallback::None,
    };

    let a = vec![vec![-0.1, 0.0], vec![0.0, -0.2]];
    let b = vec![1.0, 0.5];
    let c = vec![1.0, -0.5];
    let rational = RationalKrylovRom::fit(
        a.clone(),
        b.clone(),
        c.clone(),
        vec![0.1, 0.2],
        [0.01, 2.0],
        RomFallback::None,
    )
    .unwrap();
    let rational_packed = RationalKrylovPack::from_rom(&rational);
    let rational_regenerated = RationalKrylovTraining {
        a: a.clone(),
        b: b.clone(),
        c: c.clone(),
        shifts: vec![0.1, 0.2],
        frequency_domain: [0.01, 2.0],
        fallback: RomFallback::None,
    };

    let balanced = BalancedRom::fit(a, b, c, 2, [0.01, 2.0], RomFallback::None).unwrap();
    let balanced_packed = BalancedPack::from_rom(&balanced);
    let balanced_regenerated = BalancedTraining {
        a: vec![vec![-0.1, 0.0], vec![0.0, -0.2]],
        b: vec![1.0, 0.5],
        c: vec![1.0, -0.5],
        rank: 2,
        frequency_domain: [0.01, 2.0],
        fallback: RomFallback::None,
    };

    let topology = RoomPortalComplex::new(
        vec![
            Room {
                id: 0,
                volume: 100.0,
                provenance: rheo_dzog::Origin::Observed,
            },
            Room {
                id: 1,
                volume: 120.0,
                provenance: rheo_dzog::Origin::Observed,
            },
        ],
        vec![rheo_dzog::Portal {
            id: 10,
            a: 0,
            b: 1,
            aperture: 2.0,
            traversable: true,
            provenance: rheo_dzog::Origin::Observed,
        }],
        0.1,
    )
    .unwrap();
    let signature = topology.signature().unwrap();
    let modes = [
        ResponseMode {
            room: 0,
            frequency: 80.0,
            damping: 3.0,
            amplitude: 1.0,
        },
        ResponseMode {
            room: 1,
            frequency: 160.0,
            damping: 5.0,
            amplitude: 0.5,
        },
    ];
    let assembly = ResponseAssembly::assemble(&signature, &modes, 48_000.0, 1.0).unwrap();

    println!("pod packed          {} bytes", pod_packed.approx_bytes());
    println!(
        "pod regenerate      {} bytes",
        pod_regenerated.approx_bytes()
    );
    println!(
        "rational packed     {} bytes",
        rational_packed.approx_bytes()
    );
    println!(
        "rational regenerate {} bytes",
        rational_regenerated.approx_bytes()
    );
    println!(
        "balanced packed     {} bytes",
        balanced_packed.approx_bytes()
    );
    println!(
        "balanced regenerate {} bytes",
        balanced_regenerated.approx_bytes()
    );
    println!("ir assembly         {} bytes", assembly.approx_bytes());

    let total = pod_packed.approx_bytes() + assembly.approx_bytes();
    let budget = BundleBudget::new(total).unwrap();
    let load = budget
        .check(pod_packed.approx_bytes(), assembly.approx_bytes())
        .unwrap();
    println!(
        "bundle total        {} bytes, budget {} bytes, headroom {} bytes",
        load.total_bytes,
        load.budget_bytes,
        load.headroom_bytes()
    );
    let tight = BundleBudget::new(total - 1).unwrap();
    match tight.check(pod_packed.approx_bytes(), assembly.approx_bytes()) {
        Ok(_) => println!("tight budget unexpectedly accepted"),
        Err(error) => println!("tight budget rejected: {error}"),
    }
}

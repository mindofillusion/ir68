//! Compilateur hôte. Entrée = plages de faces, sortie = fichiers intermédiaires.
use ir68_3d::{galaxy, model, physics, surface, universe};
use std::fs;
fn main() {
    let mut decoded = Vec::new();
    for path in std::env::args().skip(1) {
        let raw = fs::read(path).unwrap();
        let mut mesh = Vec::new();
        model::faces(&raw[1..], raw[0] as usize, |f| mesh.push(f.to_vec())).unwrap();
        decoded.push(mesh);
    }
    fs::write("orbite/decoded.json", format!("{:?}", decoded)).unwrap();
    let mut out = Vec::new();
    for s in [11, 72, 194, 225] {
        for y in 0..256 {
            for x in 0..384 {
                out.push(surface::height(s, x * 2, y * 4) as u8);
            }
        }
    }
    fs::write("orbite/terrain43.raw", out).unwrap();
    let mut grid = Vec::with_capacity(65536);
    for seed in [11,72,194,225] {
        for z in 0..128 {
            for x in 0..128 {
                grid.push(surface::height(seed,x*8,z*8) as u8);
            }
        }
    }
    fs::write("orbite/grid47.bin",grid).unwrap();
    let mut entries = Vec::new();
    let mut stars = [0u16; 186];
    let mut names = 0;
    for dx in -8..=8 {
        for dy in -8..=8 {
            let x = 5912 + dx;
            let y = 5412 + dy;
            let n = unsafe { galaxy::sector(x as u16, y as u16, stars.as_mut_ptr(), &mut names) }
                as i32;
            for i in 0..n {
                entries.push([
                    x,
                    y,
                    i,
                    universe::seed(x, y, i),
                    stars[i as usize * 3] as i32,
                    stars[i as usize * 3 + 1] as i32,
                ]);
            }
        }
    }
    assert!(entries.len() >= 64);
    entries.sort_by_key(|e| (e[0] - 5912).abs() + (e[1] - 5412).abs());
    entries.truncate(64);
    fs::write(
        "orbite/ports43.csv",
        format!(
            "x;y;rank;seed;hi;lo\n{}",
            entries
                .iter()
                .map(|r| format!("{};{};{};{};{};{}\n", r[0], r[1], r[2], r[3], r[4], r[5]))
                .collect::<String>()
        ),
    )
    .unwrap();
    let seeds: Vec<i32> = entries.iter().map(|r| r[3]).collect();
    fs::write(
        "orbite/env43.rs",
        format!(
            "pub static FIELD:[i16;256]={:?};\npub static SEEDS:[i32;64]={:?};\n",
            physics::field(16000., 16.),
            seeds
        ),
    )
    .unwrap();
}

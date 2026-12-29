use ir68_3d::compact::tracks;
use std::fs::{read, write};
fn main() {
    // Le segment Amiga commence à 0x70068. Les 21 fiches de vol suivent les deux logos.
    let hunk = read("../d3/obj/7fde76691c945d3a").unwrap();
    let mut ids = Vec::new();
    let mut trace = String::from("scene;modele;x;y;z\n");
    for i in 0..21 {
        let at = 0x747bc - 0x70068 + 336 * i;
        let s = ir68_3d::director::Scene::read(&hunk[at..]).unwrap();
        ids.push(u8::try_from(s.model).unwrap());
        trace += &format!(
            "{};{};{};{};{}\n",
            i + 2,
            s.model,
            s.pos[0],
            s.pos[1],
            s.pos[2]
        );
    }
    assert_eq!(&ids[..4], &[17, 18, 19, 20]);
    let table = &hunk[0x77160 - 0x70068..];
    let word = |i: usize| u16::from_be_bytes([table[i], table[i + 1]]) as usize;
    let mut plans = Vec::new();
    for (&id, speed) in ids[..4].iter().zip([2, 2, 4, 1]) {
        let slot = 2 * id as usize;
        let base = word(slot);
        let code = &table[base + word(base)..word(slot + 2)];
        let (rate, n) = ir68_3d::calculus::compile(code, speed).unwrap();
        println!("Modèle {id}, {n} calculs par pas, avance {rate}");
        plans.extend_from_slice(&[id, 0]);
        plans.extend_from_slice(&rate.to_be_bytes());
    }
    write("plans45.bin", plans).unwrap();
    write("scenes45.csv", trace).unwrap();
    let input = read("tracks.bin").unwrap();
    let (rows, dict) = tracks(&input);
    assert_eq!(rows.len(), 133);
    write("orbit44.rs",format!(r#"
static ROWS44:[u16;133]={rows:?};
static TRACKS:Aligned<{n}>=Aligned(*include_bytes!(concat!(env!("SER5DIR"),"/orbite/tracks44.bin")));
"#,n=dict.len())).unwrap();
    write("tracks44.bin", &dict).unwrap();
}

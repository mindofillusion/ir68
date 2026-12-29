use ir68_3d::orbit::ellipse;
use std::io::{BufWriter, Write};
fn main() {
    let s = std::fs::read_to_string("orbite/axes.txt").unwrap();
    let mut out = BufWriter::new(std::fs::File::create("orbite/tracks.bin").unwrap());
    for row in s.lines() {
        let v: Vec<f64> = row.split_whitespace().map(|x| x.parse().unwrap()).collect();
        for t in 0..256 {
            let (x, y, z) = ellipse(v[0], v[1], v[2], std::f64::consts::TAU * (t as f64) / 256.);
            let sx = 160 + (x - 0.085 * y).round() as i32;
            let sy = 119 + (0.47 * y + 0.20 * z - 0.055 * x).round() as i32;
            assert!((8..312).contains(&sx) && (48..192).contains(&sy));
            for w in [((8 - sy) << 7) | 1, (sx - 8) << 7] {
                out.write_all(&(w as u16).to_be_bytes()).unwrap();
            }
        }
    }

    let mut warp = BufWriter::new(std::fs::File::create("orbite/warp.bin").unwrap());
    for n in 0..128 {
        let a=4*(n&63);
        let x=ir68_3d::flight::sn(a+64)*15;
        let y=ir68_3d::flight::sn(a)*15;
        for v in [x,y,(37*n)&127] {
            warp.write_all(&(v as i16).to_be_bytes()).unwrap();
        }
    }
}

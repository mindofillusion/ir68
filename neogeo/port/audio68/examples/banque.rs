use audio68::score::{bank, page, Pan, Sample, Step};
use std::fs::write;
fn main() {
    let mut music = Vec::new();
    use audio68::score::{layers, Layer};
    let mut extended = Vec::new();
    for b in 0..2 {
        let roots = [[48u8, 45, 41, 43], [45, 48, 50, 43]][b];
        let figure = [
            [0u8, 7, 12, 16, 19, 12, 7, 12],
            [12, 0, 7, 12, 15, 19, 10, 7],
        ][b];
        let steps: [Step; 32] = core::array::from_fn(|i| {
            let root = roots[i / 8];
            Step {
                lead: if i % 8 == 5 {
                    0
                } else {
                    root + figure[i % 8] + 12
                },
                bass: if i % 4 == 3 { 0 } else { root },
                fm: if i % 2 == 0 {
                    root + figure[(i + 2) % 8]
                } else {
                    0
                },
                drums: [5, 0, 8, 4, 6, 0, 8, 16, 5, 0, 8, 4, 6, 0, 9, 32][i % 16],
            }
        });
        let extra = core::array::from_fn(|i| {
            let root = roots[i / 8];
            let third = if root == 45 || root == 50 { 3 } else { 4 };
            Layer {
                chord: if i % 4 == 0 {
                    [root, root + third, root + 7, root + 14]
                } else {
                    [0; 4]
                },
                left: if i % 4 == 1 { steps[i - 1].fm + 12 } else { 0 },
                right: if i % 4 == 2 { steps[i - 2].fm + 12 } else { 0 },
                vibrato: if b == 1 { 4 } else { 0 },
                envelope: if i >= 16 { 10 } else { 0 },
                groove: if b == 0 {
                    0
                } else if i % 2 == 0 {
                    1
                } else {
                    -1
                },
            }
        });
        extended.push(extra);
        music.extend_from_slice(&page(&steps, b as u8));
    }
    write("layers.bin", layers(&extended)).unwrap();
    write("music.bin", music).unwrap();
    let mut seed = 0x6829u32;
    let waves: [Vec<i16>; 7] = core::array::from_fn(|k| {
        let n = [4096, 3072, 1024, 1536, 2560, 3072, 8192][k];
        let mut phase = 0f64;
        let mut prev = 0.0;
        (0..n)
            .map(|i| {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = ((seed >> 16) as i16) as f64 / 32768.;
                let high = (noise - prev) * 0.5;
                prev = noise;
                let t = i as f64 / n as f64;
                let f = match k {
                    0 => 48. + 120. * (-18. * t).exp(),
                    1 => 192. - 70. * t,
                    4 => 390. - 80. * t,
                    5 => 288. - 64. * t,
                    _ => 230. + 960. * t + 40. * (t * 27.).sin(),
                };
                phase += std::f64::consts::TAU * f / if k == 6 { 20833.33 } else { 18518.52 };
                let y = match k {
                    0 => 0.76 * phase.sin() * (-6. * t).exp(),
                    1 => (0.6 * noise + 0.38 * phase.sin()) * (-5. * t).exp(),
                    2 => high * (-8. * t).exp(),
                    3 => high * (-4. * t).exp(),
                    4 | 5 => 0.6 * phase.sin() * (-6. * t).exp(),
                    _ => 0.65 * phase.sin() * (1. - t).powi(2) * (i as f64 / 40.).min(1.),
                };
                (y * 28000.) as i16
            })
            .collect()
    });
    use Pan::*;
    let d = core::array::from_fn(|i| Sample {
        pcm: &waves[i],
        pan: [Center, Center, Left, Right, Left, Right][i],
        level: [28, 28, 21, 21, 24, 24][i],
    });
    let v = bank(
        d,
        Sample {
            pcm: &waves[6],
            pan: Center,
            level: 200,
        },
        0x6000,
    );
    write("v1.bin", v.v).unwrap();
    write("drums.bin", v.a).unwrap();
    write("burst.bin", v.b).unwrap();
}

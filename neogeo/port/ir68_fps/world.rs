//! Plans Q8. Format UV3 en ordre vidéo, du proche au lointain.
//! Chaque entrée contient X, Y, puis la base locale big-endian.
pub const PER_THEME: usize = 96 * 128 + 32 * 256;
pub const PER_ANGLE: usize = 20 * 7;
pub const TABLE_BYTES: usize = 256 * PER_ANGLE * 4;
pub const NEAR_BASE: usize = 12288;
pub const QUAD: u32 = 1 << 31;
/// Descripteur partagé. Octet haut UV2 et six bits bas pour la classe UV3.
/// La table contient le biais Y historique +16, ramené à +8 pour UV3.
#[inline(always)]
pub fn near(desc: u16, uv: u16, pose: u32) -> (u16, u16, u16) {
    let x = (pose >> 8) as u16;
    let y = pose as u16;
    if pose & QUAD == 0 {
        return (pair::<true>(desc & 0xff00, uv, x, y), 150, 150);
    }
    let a = (uv >> 8).wrapping_add(x);
    let b = uv.wrapping_add(y).wrapping_sub(8);
    let p = ((a & 128) >> 7) | ((b & 128) >> 6);
    let tile = NEAR_BASE as u16 | ((desc & 63) << 7) | (a & 112) | ((b & 112) >> 3);
    (tile, 151 + p, 155 + p)
}

pub const FOCAL: usize = 208;

/// Le premier couple de chaque colonne est le seul en 16 × 8.
#[inline(always)]
pub fn pair<const NEAR: bool>(base: u16, uv: u16, x: u16, y: u16) -> u16 {
    let a = (uv >> 8).wrapping_add(x);
    let b = uv.wrapping_add(y);
    let u = if NEAR { a & 240 } else { (a & 224) >> 1 };
    base | u | ((b & 224) >> 4)
}

#[inline(always)]
pub fn pose(x: u16, y: u16, angle: u16, theme: u16) -> u32 {
    ((theme as u32) << 24)
        | (((angle & 255) as u32) << 16)
        | (((x & 255) as u32) << 8)
        | (y & 255) as u32
}

#[cfg(not(target_arch = "m68k"))]
pub mod bake {
    use super::*;
    use core::f64::consts::TAU;
    use std::{vec, vec::Vec};

    const ROWS: [(usize, usize); 7] = [(4, 1), (8, 1), (12, 1), (16, 1), (8, 3), (16, 2), (16, 2)];
    type Field = [(f64, f64); 256];
    const K: usize = 4;
    fn project(u: f64, v: f64, a: f64) -> (f64, f64) {
        let (s, c) = a.sin_cos();
        let k = 32.0 / v;
        (
            (c * FOCAL as f64 + s * u) * k,
            (s * FOCAL as f64 - c * u) * k,
        )
    }
    fn field(u: f64, v: f64, a: f64) -> Field {
        let o = project(u, v, a);
        core::array::from_fn(|i| {
            let p = project(u + (i % 16) as f64 - 7.5, v + (i / 16) as f64 - 7.5, a);
            (p.0 - o.0, p.1 - o.1)
        })
    }
    fn templates(row: usize, fine: bool) -> Vec<Field> {
        let (views, zones) = if row == 6 && fine { (16, 4) } else { ROWS[row] };
        (0..views * zones)
            .map(|id| {
                let u = ((id / views) as f64 + 0.5) * 320.0 / zones as f64 - 160.0;
                let a = (id % views) as f64 * TAU / views as f64;
                field(u, 8.0 + 16.0 * row as f64, a).map(|(x, y)| (x.floor(), y.floor()))
            })
            .collect()
    }
    fn base(row: usize, id: usize) -> usize {
        let first: usize = ROWS[..row].iter().map(|(v, z)| v * z * 128).sum();
        first + id * if row == 6 { 256 } else { 128 }
    }
    // Pondération double aux raccords. Même unité pour la variation temporelle.
    fn cost(a: &Field, b: &Field) -> f64 {
        let mut sum = 0.;
        for i in 0..256 {
            let x = a[i].0 - b[i].0;
            let y = a[i].1 - b[i].1;
            let w = if i < 16 || i >= 240 || i % 16 == 0 || i % 16 == 15 {
                2.
            } else {
                1.
            };
            sum += w * (x * x + y * y);
        }
        sum
    }

    // Meilleur cycle parmi quatre candidats par angle. La dernière arête
    // relie 255 à 0. Aucun état de l'image précédente dans la cartouche.
    fn path(u: f64, v: f64, shapes: &[Field]) -> [usize; 256] {
        let mut ids = [[0; K]; 256];
        let mut spatial = [[0.; K]; 256];
        let mut edges = vec![[[0.; K]; K]; 256];
        let mut errors = Vec::with_capacity(256);
        for angle in 0..256 {
            let ideal = field(u, v, angle as f64 * TAU / 256.);
            let mut rank: Vec<_> = shapes
                .iter()
                .enumerate()
                .map(|(id, s)| (cost(&ideal, s), id))
                .collect();
            rank.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let residual: [Field; K] = core::array::from_fn(|j| {
                let (score, id) = rank[j];
                spatial[angle][j] = score;
                ids[angle][j] = id;
                core::array::from_fn(|i| {
                    (shapes[id][i].0 - ideal[i].0, shapes[id][i].1 - ideal[i].1)
                })
            });
            errors.push(residual);
        }
        for a in 0..256 {
            for i in 0..K {
                for j in 0..K {
                    edges[a][i][j] = 0.5 * cost(&errors[(a + 255) % 256][i], &errors[a][j]);
                }
            }
        }
        let mut best = f64::INFINITY;
        let mut result = [0; 256];
        for first in 0..K {
            let mut prev = [f64::INFINITY; K];
            let mut back = [[0; K]; 256];
            prev[first] = spatial[0][first];
            for a in 1..256 {
                let mut next = [f64::INFINITY; K];
                for j in 0..K {
                    for i in 0..K {
                        let score = prev[i] + edges[a][i][j] + spatial[a][j];
                        if score < next[j] {
                            next[j] = score;
                            back[a][j] = i;
                        }
                    }
                }
                prev = next;
            }
            for last in 0..K {
                let score = prev[last] + edges[0][last][first];
                if score < best {
                    best = score;
                    let mut j = last;
                    for a in (0..256).rev() {
                        result[a] = ids[a][j];
                        j = back[a][j];
                    }
                }
            }
        }
        result
    }
    pub fn table() -> Vec<u8> {
        let mut bytes = vec![0; TABLE_BYTES];
        for row in 0..7 {
            let shapes = templates(row, false);
            let fine = if row == 6 {
                templates(6, true)
            } else {
                Vec::new()
            };
            let v = 8. + 16. * row as f64;
            for x in 0..20 {
                let u = 16. * x as f64 - 152.;
                let choices = path(u, v, &shapes);
                let zone = x / 5;
                let local = if row == 6 {
                    path(u, v, &fine[zone * 16..zone * 16 + 16])
                } else {
                    [0; 256]
                };
                for (a, id) in choices.into_iter().enumerate() {
                    let k = 4 * (a * PER_ANGLE + x * 7 + 6 - row);
                    let (dx, dy) = project(u, v, a as f64 * TAU / 256.);
                    bytes[k] = ((4. * dx).round() as i32 + if row == 6 { 8 } else { 16 }) as u8;
                    bytes[k + 1] = ((4. * dy).round() as i32 + 16) as u8;
                    let desc = base(row, id) | if row == 6 { zone * 16 + local[a] } else { 0 };
                    bytes[k + 2..k + 4].copy_from_slice(&(desc as u16).to_be_bytes());
                }
            }
        }
        bytes
    }
    pub fn tiles(quad: bool, mut emit: impl FnMut(usize, [usize; 256])) {
        for row in 0..7 {
            let step = if row == 6 { 4 } else { 8 };
            let fine = quad && row == 6;
            for (id, delta) in templates(row, quad).iter().enumerate() {
                for phase in 0..(if fine { 64 } else { 512 / step }) {
                    for plane in 0..2 {
                        let pixels = core::array::from_fn(|i| {
                            let (dx, dy) = delta[if plane == 0 { i ^ 240 } else { i }];
                            let x = (dx as i32 + ((phase >> 3) * step) as i32) & 63;
                            let y =
                                (dy as i32 + ((phase & 7) * if fine { 4 } else { 8 }) as i32) & 63;
                            (x + 64 * y) as usize
                        });
                        let start = if fine {
                            NEAR_BASE + id * 128
                        } else {
                            base(row, id)
                        };
                        emit(start + phase * 2 + plane, pixels);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage() {
        for quad in [false, true] {
            let mut seen = [false; PER_THEME];
            bake::tiles(quad, |i, p| {
                assert!(!seen[i]);
                seen[i] = true;
                assert!(p.iter().all(|v| *v < 4096));
            });
            assert!(seen.iter().all(|v| *v));
        }
    }
    #[test]
    fn layout_and_wrap() {
        let t = bake::table();
        assert_eq!(t.len(), 143360);
        for (i, p) in t.chunks_exact(4).enumerate() {
            let uv = u16::from_be_bytes([p[0], p[1]]);
            let desc = u16::from_be_bytes([p[2], p[3]]);
            let near = i % 7 == 0;
            let b = if near {
                assert_eq!((desc as usize & 63) / 16, (i / 7 % 20) / 5);
                let (t, h, f) = super::near(desc, uv, QUAD);
                assert!((12288..20480).contains(&t) && t % 2 == 0);
                assert!((151..=154).contains(&h) && f == h + 4);
                assert_eq!(
                    super::near(desc, uv, 0).0,
                    pair::<true>(desc & 0xff00, uv, 0, 0)
                );
                desc & 0xff00
            } else {
                desc
            };
            assert_eq!(b >= 12288, near);
            assert_eq!(b % if near { 256 } else { 128 }, 0);
            let at = |x, y| {
                if near {
                    pair::<true>(b, uv, x, y)
                } else {
                    pair::<false>(b, uv, x, y)
                }
            };
            for x in [0, 15, 16, 31, 32, 255, 16383] {
                let n = at(x, 255);
                assert_eq!(n & 1, 0);
                assert!((n as usize) + 1 < PER_THEME);
                assert_eq!(n, at(x + 256, 511));
                assert_eq!(n ^ at(x + 128, 255), if near { 128 } else { 64 });
                assert_eq!(n ^ at(x, 127), 8);
            }
        }
        assert_eq!(pair::<true>(0, 0, 16, 0), 16);
        assert_eq!(pair::<false>(0, 0, 16, 0), 0);
    }
}

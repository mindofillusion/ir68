//! Globe orthographique à 24 bandes. Un tour fait 256 unités.
//! La texture est échantillonnée selon la longitude à l'équateur.
//! Chaque colonne s'étire entre les deux bords du disque, une approximation
//! des hautes latitudes adaptée aux zooms matériels indépendants.
use crate::flight::{bound, mul, sn};
#[repr(C)]
pub struct Globe {
    pub zoom: [u16; 24],
    pub y: [u16; 24],
    pub x: [u16; 24],
    pub material: [[u16; 2]; 24],
}
impl Globe {
    /// Le rayon projeté est limité à 64 pixels. Les palettes 35..66
    /// contiennent quatre climats avec huit niveaux de lumière rasante.
    #[inline(always)]
    pub fn project(&mut self, cx: i32, cy: i32, r: i32, phase: i32, biome: i32) {
        let radius = bound(r, 32, 64);
        const ANGLES: [i16; 25] = [
            -64, -59, -53, -48, -43, -37, -32, -27, -21, -16, -11, -5, 0, 5, 11, 16, 21, 27, 32,
            37, 43, 48, 53, 59, 64,
        ];
        for i in 0..24 {
            // 128 pas angulaires répartis sur la face visible.
            let a = ANGLES[i] as i32;
            let b = ANGLES[i + 1] as i32;
            let t = (a + b) >> 1;
            let left = cx + ((mul(sn(a), radius) + 128) >> 8);
            let right = cx + ((mul(sn(b), radius) + 128) >> 8);
            let half = (mul(sn(t + 64), radius) + 128) >> 8;
            let w = right - left;
            self.zoom[i] = ((w << 8) - 257 + (half << 2)) as u16;
            self.x[i] = (left << 7) as u16;
            self.y[i] = if w == 0 {
                0
            } else {
                (((half - cy) << 7) | 8) as u16
            };
            let light = bound((sn(t + 88) + 32) >> 5, 0, 7);
            self.material[i] = [
                (((t + phase) & 255) << 3) as u16,
                ((35 + ((biome & 3) << 3) + light) << 8) as u16,
            ];
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sphere() {
        let mut g = Globe {
            zoom: [0; 24],
            x: [0; 24],
            y: [0; 24],
            material: [[0; 2]; 24],
        };
        for r in 32..=64 {
            g.project(160, 112, r, 255, r & 3);
            let mut u = 160 - r;
            for k in 0..24 {
                if g.y[k] != 0 {
                    assert_eq!(g.x[k] as i32, u << 7);
                    let w = 1 + (g.zoom[k] >> 8);
                    assert!(w <= 16);
                    u += w as i32;
                }
                assert!(g.material[k][0] < 2048);
            }
            assert_eq!(u, 160 + r);
        }
    }
}

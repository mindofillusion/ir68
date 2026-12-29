//! Caméras sur rail à pas fixe pour les scènes de vol. Toutes les valeurs
//! de la caméra au sol sont en huitièmes de mètre, coordonnées relatives à la coque.
//! L'ordre des plans provient des descripteurs Amiga. Les courbes sont propres à IR68.
use crate::flight::{bound, mul};
/// Une entrée de mise en scène, lue sur l'hôte. Axe de vue Q15, position native.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scene {
    pub axes: [i16; 9],
    pub pos: [i32; 3],
    pub model: u16,
}
impl Scene {
    /// Lit les champs nécessaires de la structure Frontier 1.00r1 à l'offset indiqué.
    /// L'index de modèle est encodé en octets, il doit être pair.
    pub fn read(data: &[u8]) -> Option<Self> {
        let block = data.get(..0x150)?;
        let word = |i: usize| u16::from_be_bytes([block[i], block[i + 1]]);
        let index = word(0x5a);
        if index & 1 != 0 {
            return None;
        }
        let mut axes = [0; 9];
        for (i, v) in axes.iter_mut().enumerate() {
            *v = word(i * 2) as i16;
        }
        let mut pos = [0; 3];
        for (i, v) in pos.iter_mut().enumerate() {
            let j = 20 + i * 4;
            *v = ((word(j) as i32) << 16) | i32::from(word(j + 2));
        }
        Some(Self {
            axes,
            pos,
            model: index >> 1,
        })
    }
}
/// Interpolation cubique 3t²−2t³, t en Q8, bornée aux deux extrémités.
#[inline(always)]
pub fn ease(t: i32) -> i32 {
    let x = bound(t, 0, 256);
    x + ((mul(mul(x, 256 - x) >> 4, 2 * x - 256) + 2048) >> 12)
}
/// Interpolation signée pour les coordonnées d'écran et les distances courtes.
#[inline(always)]
pub fn mix(a: i32, b: i32, q: i32) -> i32 {
    a + ((mul(b - a, q) + 128) >> 8)
}
/// Les quatre plans couvrent survol, rotation, plongée puis contact.
pub const FINAL: i32 = 640;
/// Déplacement latéral, hauteur et recul de la caméra. La vue de pilotage
/// classique est (0,144,320). La fonction ne modifie jamais la simulation.
#[inline(always)]
pub fn chase(t: i32) -> (i32, i32, i32) {
    if t < 256 {
        let q = ease(t);
        (mix(-42, 48, q), mix(212, 122, q), mix(592, 328, q))
    } else if t < 640 {
        let q = ease(t - 320);
        (mix(48, -56, q), mix(122, 194, q), mix(328, 496, q))
    } else {
        let q = ease(t - 640);
        (mix(-56, 0, q), mix(194, 132, q), mix(496, 320, q))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bornes() {
        assert_eq!(ease(-1), 0);
        assert_eq!(ease(256), 256);
        for i in 0..257 {
            assert!((0..=256).contains(&ease(i)));
            assert!(ease(i) >= ease(i - 1));
        }
    }
    #[test]
    fn optique() {
        let mut p = chase(0);
        for i in 0..1500 {
            let a = chase(i);
            assert!((a.0 - p.0).abs() <= 3 && (a.1 - p.1).abs() <= 3 && (a.2 - p.2).abs() <= 5);
            assert!((320..=592).contains(&a.2));
            p = a;
        }
    }
    #[test]
    fn lecture() {
        let mut data = [0u8; 336];
        data[91] = 40;
        data[20..24].copy_from_slice(&(-115200i32).to_be_bytes());
        assert_eq!(Scene::read(&data).unwrap().pos[0], -115200);
        assert_eq!(Scene::read(&data).unwrap().model, 20);
        data[91] = 41;
        assert!(Scene::read(&data).is_none());
        assert!(Scene::read(&data[..90]).is_none());
    }
}

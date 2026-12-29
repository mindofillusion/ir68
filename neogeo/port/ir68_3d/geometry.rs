//! Calculs entiers sur vecteurs, sans allocation. Matrices par lignes.
//!
//! Les produits utilisent des mots signés et les sommes rebouclent sur 32 bits.
//! Les conversions Q15 tronquent après la somme, sans saturation.
//!
//! ```
//! use ir68_3d::geometry::{transform_q15, lerp_q8, inside_ball};
//! let m = [[0, 0, 16384], [0, 16384, 0], [-16384, 0, 0]];
//! let mut p = [0; 3];
//! transform_q15(&m, &[8, 2, 4], &mut p);
//! assert_eq!(p, [2, 1, -4]);
//! assert!(inside_ball(&p, 5));
//! lerp_q8(&[0; 3], &[8, 2, 4], 128, &mut p);
//! assert_eq!(p, [4, 1, 2]);
//! ```
use crate::{Matrix, V};

#[inline(always)]
fn product(x: i16, y: i16) -> i32 {
    (x as i32) * (y as i32)
}

#[inline(always)]
fn axis(a: V, b: V) -> i16 {
    (product(a[0], b[0])
        .wrapping_add(product(a[1], b[1]))
        .wrapping_add(product(a[2], b[2])) >> 15) as i16
}

/// Rotation ou transformation linéaire en Q15. Le vecteur conserve son unité.
#[no_mangle]
pub extern "C" fn transform_q15(m: &Matrix, v: &V, out: &mut V) {
    *out = [axis(m[0], *v), axis(m[1], *v), axis(m[2], *v)];
}

/// Produit matriciel A × B. Pour les vecteurs colonnes B agit en premier.
#[no_mangle]
pub extern "C" fn compose_q15(a: &Matrix, b: &Matrix, out: &mut Matrix) {
    let line = |r| [
        axis(r, [b[0][0], b[1][0], b[2][0]]),
        axis(r, [b[0][1], b[1][1], b[2][1]]),
        axis(r, [b[0][2], b[1][2], b[2][2]]),
    ];
    *out = [line(a[0]), line(a[1]), line(a[2])];
}

/// Collision ponctuelle avec une sphère centrée à l'origine. La surface
/// compte comme impact. Un rayon négatif est traité par sa valeur absolue.
/// La somme non signée est exacte même pour trois coordonnées à -32768.
#[inline(always)]
pub fn inside_ball(delta: &V, radius: i16) -> bool {
    ball_mask(delta, radius) != 0
}

/// Même test sous forme de masque 32 bits pour le code d'arcade.
/// Renvoie -1 pour un impact et 0 pour un point extérieur.
#[no_mangle]
pub extern "C" fn ball_mask(delta: &V, radius: i16) -> i32 {
    let square = |x| product(x, x) as u32;
    -((square(delta[0]) + square(delta[1]) + square(delta[2]) <= square(radius)) as i32)
}

/// Interpolation vectorielle de A à B pour 0 ≤ t ≤ 256, extrémités incluses.
/// Les poids sont appliqués séparément pour éviter un écart sur 17 bits.
/// En dehors du domaine les poids rebouclent en i16. Pas d'écrêtage.
#[no_mangle]
pub extern "C" fn lerp_q8(a: &V, b: &V, t: i16, out: &mut V) {
    let w = 256i16.wrapping_sub(t);
    let mix = |x, y| (product(x, w).wrapping_add(product(y, t)) >> 8) as i16;
    *out = [mix(a[0], b[0]), mix(a[1], b[1]), mix(a[2], b[2])];
}

/// Deux rotations miroir, données organisées en colonnes comme dans
/// visibility::pair. Chaque entrée est une coordonnée i8 multipliée par 256.
/// Troncature de la composante X avant la correction du second sommet.
/// Les trois premières sorties désignent le point direct, les trois suivantes
/// son miroir. Exposant nul uniquement.
#[no_mangle]
pub extern "C" fn mirror_q15(m: &Matrix, v: &V, out: &mut [i16; 6]) {
    let both = |x, y, z| {
        let dx = product(x, v[0]);
        let total = dx.wrapping_add(product(y, v[1])).wrapping_add(product(z, v[2]));
        let first = (total >> 23) as i16;
        (first, first.wrapping_sub(2 * ((dx >> 23) as i16)))
    };
    let a = both(m[0][0], m[1][0], m[2][0]);
    let b = both(m[0][1], m[1][1], m[2][1]);
    let c = both(m[0][2], m[1][2], m[2][2]);
    *out = [a.0, b.0, c.0, a.1, b.1, c.1];
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compatible() {
        let v = [-32768, 0, 32767];
        let m = [[32767; 3], [-32768; 3], [0, -8192, 4096]];
        let mut out = [0; 3];
        transform_q15(&m, &v, &mut out);
        assert_eq!(out, crate::high(crate::rows(m, v)));
        let mut composed = [[0; 3]; 3];
        compose_q15(&m, &m, &mut composed);
        for col in 0..3 {
            let b = [m[0][col], m[1][col], m[2][col]];
            transform_q15(&m, &b, &mut out);
            assert_eq!(out, [composed[0][col], composed[1][col], composed[2][col]]);
        }
    }
    #[test]
    fn boundary() {
        assert!(inside_ball(&[3, 4, 0], 5));
        assert_eq!(ball_mask(&[3, 4, 0], -5), -1);
        assert!(!inside_ball(&[3, 4, 1], 5));
        assert!(!inside_ball(&[-32768; 3], -32768));
        assert!(inside_ball(&[-32768, 0, 0], -32768));
    }
    #[test]
    fn endpoints() {
        let a = [-32768, 32767, 1];
        let b = [32767, -32768, -1];
        let mut out = [0; 3];
        for (t, expected) in [(0, a), (256, b), (128, [-1, -1, 0])] {
            lerp_q8(&a, &b, t, &mut out);
            assert_eq!(out, expected);
        }
    }
    #[test]
    fn mirrored() {
        let m = [[32767, 0, 0], [0, 32767, 0], [0, 0, 32767]];
        let mut out = [0; 6];
        for x in -128i8..=127 {
            let [a,b] = crate::visibility::pair([x, 6, -8], m);
            mirror_q15(&m, &[(x as i16) << 8, 1536, -2048], &mut out);
            assert_eq!(out, [a[0], a[1], a[2], b[0], b[1], b[2]]);
        }
    }
}


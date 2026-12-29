//! IR68 40. Collision continue d'un projectile et d'une sphère en mouvement.
//! Passer les extrémités dans le repère de la cible à chaque instant.
//! Domaine entier par axe ±1023, déplacement relatif ≤64, rayon 0..255.
//!
//! # Exemple
//! ```
//! use ir68_3d::collision::{sweep, intercept};
//! assert!(sweep([-12, 3, 0], [12, 3, 0], 3));
//! assert!(!sweep([-12, 4, 0], [12, 4, 0], 3));
//! let (t, cible) = intercept([0, 0, 60], [3, 0, 0], 5, 30).unwrap();
//! assert_eq!((t, cible), (15, [45, 0, 60]));
//! ```
use crate::flight::{bound, mul};
use crate::physics::Vec3;
/// Intervalle de temps de collision possible sur un segment. Les cas de
/// tangence et de départ à l'intérieur comptent comme impacts.
#[inline(never)]
pub fn sweep(a: Vec3, b: Vec3, r: i32) -> bool {
    if !(0..=255).contains(&r) {
        return false;
    }
    let mut aa = 0;
    let mut ab = 0;
    let mut bb = 0;
    for i in 0..3 {
        if !(-1023..=1023).contains(&a[i]) || !(-1023..=1023).contains(&b[i]) {
            return false;
        }
        let v = b[i] - a[i];
        if v.abs() > 64 {
            return false;
        }
        aa += mul(a[i], a[i]);
        ab += mul(a[i], v);
        bb += mul(v, v);
    }
    let rr = mul(r, r);
    if aa <= rr {
        return true;
    }
    if ab >= 0 {
        return false;
    }
    if -ab >= bb {
        return mul(b[0], b[0]) + mul(b[1], b[1]) + mul(b[2], b[2]) <= rr;
    }
    // Ici |ab| < bb ≤ 12288. Au-delà d'un déplacement du bord, aucun impact.
    let extra = aa - rr;
    if extra > bb {
        return false;
    }
    mul(extra, bb) <= mul(ab, ab)
}
/// Premier pas d'interception d'une cible à vitesse constante.
/// Direction à donner au projectile = position prédite au pas renvoyé.
/// Vitesse 1..128, horizon ≤120, positions ±2048, vitesse cible ±64 par axe.
#[inline(always)]
pub fn intercept(mut p: Vec3, v: Vec3, speed: i32, horizon: i32) -> Option<(i32, Vec3)> {
    if !(1..=128).contains(&speed) || !(1..=120).contains(&horizon) {
        return None;
    }
    let mut t = 0;
    while t < horizon {
        t += 1;
        let d = mul(speed, t);
        {
            p[0] += v[0];
        }
        {
            p[1] += v[1];
        }
        {
            p[2] += v[2];
        }
        if mul(p[0], p[0]) + mul(p[1], p[1]) + mul(p[2], p[2]) <= mul(d, d) {
            return Some((t, p));
        }
    }
    None
}
/// Une batterie tire un seul obus à la fois. Appeler avec les positions
/// relative précédente et courante, en unités de la scène.
#[inline(never)]
pub fn cannon(z: &mut i32, fire: bool, old: Vec3, new: Vec3, r: i32) -> bool {
    if *z == 0 {
        if !fire {
            return false;
        }
        *z = 1
    }
    let a = [old[0], old[1], old[2] - *z];
    *z += 32;
    let b = [new[0], new[1], new[2] - *z];
    if sweep(a, b, r) {
        *z = 0;
        return true;
    }
    *z = bound(*z, 0, 544);
    if *z >= 544 {
        *z = 0
    }
    false
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edge() {
        assert!(sweep([-24, 5, 0], [24, 5, 0], 5));
        assert!(!sweep([-24, 6, 0], [24, 6, 0], 5));
        assert!(sweep([0; 3], [0; 3], 0));
        assert!(!sweep([9, 0, 0], [11, 0, 0], 8));
        assert!(sweep([22, 0, 0], [8, 0, 0], 8))
    }
    #[test]
    fn crossing() {
        let mut z = 0;
        assert!(cannon(&mut z, true, [-10, 0, 17], [10, 0, 17], 1));
        assert_eq!(z, 0)
    }
    #[test]
    fn lead() {
        assert_eq!(
            intercept([0, 0, 60], [3, 0, 0], 5, 30),
            Some((15, [45, 0, 60]))
        );
        assert!(intercept([0, 0, 60], [0, 0, 6], 5, 30).is_none())
    }
    #[test]
    fn compare() {
        for x in -18..=18 {
            for y in -12..=12 {
                for u in -6..=6 {
                    for v in -6..=6 {
                        let (a, b) = (x as f64, y as f64);
                        let (c, d) = (u as f64, v as f64);
                        let t = if u == 0 && v == 0 {
                            0.
                        } else {
                            (-(a * c + b * d) / (c * c + d * d)).clamp(0., 1.)
                        };
                        assert_eq!(
                            sweep([x, y, 0], [x + u, y + v, 0], 5),
                            (a + c * t).powi(2) + (b + d * t).powi(2) <= 25.00000001
                        );
                    }
                }
            }
        }
    }
}

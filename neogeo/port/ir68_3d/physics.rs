//! IR68 39. Vol inertiel dans un repère local. Angles en tours/256.
//! Une position vaut 256 pas de grille par unité. La vitesse s'exprime par pas.
//! Les composantes après changement de repère doivent tenir sur 16 bits signés.
//!
//! # Exemple
//! ```
//! use ir68_3d::physics::{world, local, field, gravity, step};
//! let angles = [64, 0, 0];
//! let a = world([0, 0, 4], angles);
//! assert_eq!(local(a, angles), [0, 0, 4]);
//! let mut p = [72 * 256, 0, 0];
//! let mut v = [0, 0, 228];
//! let g = gravity(p, &field(16000.0, 16.0));
//! step(&mut p, &mut v, g);
//! assert!(v[0] < 0);
//! ```
use crate::flight::{bound, mul, sn};
pub type Vec3 = [i32; 3];
#[inline(never)]
fn spin(x: i32, y: i32, a: i32) -> (i32, i32) {
    let c = sn(a.wrapping_add(64));
    let s = sn(a);
    (
        (mul(x, c) - mul(y, s) + 128) >> 8,
        (mul(x, s) + mul(y, c) + 128) >> 8,
    )
}
/// Roulis, tangage, puis lacet. L'axe longitudinal est +Z.
#[inline(always)]
pub fn world([x, y, z]: Vec3, [yaw, pitch, roll]: Vec3) -> Vec3 {
    let (x, y) = spin(x, y, roll);
    let (z, y) = spin(z, y, pitch);
    let (z, x) = spin(z, x, yaw);
    [x, y, z]
}
/// Inverse de world, à l'arrondi près. Soustraire l'origine avant l'appel.
#[inline(always)]
pub fn local([x, y, z]: Vec3, [yaw, pitch, roll]: Vec3) -> Vec3 {
    let (z, x) = spin(z, x, yaw.wrapping_neg());
    let (z, y) = spin(z, y, pitch.wrapping_neg());
    let (x, y) = spin(x, y, roll.wrapping_neg());
    [x, y, z]
}
/// Table de champ central adouci. Rayon r en unités, paramètre mu en Q8.
/// Générer hors console. Chaque entrée donne le coefficient Q14 à multiplier
/// par le déplacement en unités. L'adoucissement évite la singularité centrale.
#[cfg(not(target_arch = "m68k"))]
#[inline(never)]
pub fn field(mu: f64, soft: f64) -> [i16; 256] {
    assert!(mu >= 0.0 && soft >= 1.0);
    core::array::from_fn(|r| {
        (16384. * mu / ((r * r) as f64 + soft * soft).powf(1.5))
            .round()
            .clamp(0., 32767.) as i16
    })
}
#[inline(never)]
fn root(n: i32) -> i32 {
    static START: [i32; 4] = [0, 128, 128, 128];
    let mut v = unsafe { core::ptr::read_volatile(START.as_ptr().add(((n >> 14) & 3) as usize)) };
    macro_rules! bit {
        ($b:expr) => {{
            let a = v + $b;
            if mul(a, a) <= n {
                v = a;
            }
        }};
    }
    bit!(64);
    bit!(32);
    bit!(16);
    bit!(8);
    bit!(4);
    bit!(2);
    bit!(1);
    v
}
/// Accélération vers l'origine, domaine de la table limité à un rayon de 255.
/// Hors de ce rayon, aucune force. Positions autorisées entre −127 et +127 unités par axe.
#[inline(always)]
pub fn gravity(p: Vec3, table: &[i16; 256]) -> Vec3 {
    let [x, y, z] = [p[0] >> 8, p[1] >> 8, p[2] >> 8];
    let n = mul(x, x) + mul(y, y) + mul(z, z);
    if n > 65025 {
        return [0; 3];
    }
    let k = table[(root(n) & 255) as usize] as i32;
    let a = |v| (-mul(v, k) + 8192) >> 14;
    [a(x), a(y), a(z)]
}
/// Euler semi-implicite. Un changement de repère conserve la vitesse relative.
/// L'appelant maîtrise les bornes du secteur et son changement d'origine.
#[inline(never)]
pub fn step(p: &mut Vec3, v: &mut Vec3, a: Vec3) {
    {
        v[0] = v[0].wrapping_add(a[0]);
        p[0] = p[0].wrapping_add(v[0]);
    }
    {
        v[1] = v[1].wrapping_add(a[1]);
        p[1] = p[1].wrapping_add(v[1]);
    }
    {
        v[2] = v[2].wrapping_add(a[2]);
        p[2] = p[2].wrapping_add(v[2]);
    }
}
#[inline(always)]
pub fn relative(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
/// Variante pour un secteur de démonstration limité à 120 unités.
#[inline(never)]
pub fn confine(p: &mut Vec3, v: &mut Vec3) {
    for i in 0..3 {
        v[i] = bound(v[i], -768, 768);
        if p[i].abs() >= 30720 {
            v[i] = 0;
            p[i] = bound(p[i], -30720, 30720);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn turns() {
        assert_eq!(world([0, 0, 8], [64, 0, 0]), [8, 0, 0]);
        assert_eq!(world([2, 0, 0], [0, 0, 64]), [0, 2, 0]);
        for a in 0..256 {
            let r = [a, 3 * a, 7 * a];
            let v = [13, 32, -71];
            let q = local(world(v, r), r);
            assert!((0..3).all(|i| (q[i] - v[i]).abs() < 4))
        }
    }
    #[test]
    fn force() {
        let t = field(8000., 20.);
        assert_eq!(gravity([0; 3], &t), [0; 3]);
        assert!(gravity([40 << 8, 0, 0], &t)[0] < gravity([80 << 8, 0, 0], &t)[0]);
        assert_eq!(
            gravity([80 << 8, 0, 0], &t)[0],
            -gravity([-80 << 8, 0, 0], &t)[0]
        )
    }
    #[test]
    fn drift() {
        let mut p = [0; 3];
        let mut v = [2, -3, 4];
        for _ in 0..8 {
            step(&mut p, &mut v, [0; 3]);
        }
        assert_eq!(p, [16, -24, 32]);
        assert_eq!(relative(p, [2; 3]), [14, -26, 30]);
    }
}

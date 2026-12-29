//! Matrice objet → écran, lumière et liste d'affichage matérielle Neo Geo.
//! Chaque coefficient est signé Q8. Un tour vaut 256 unités.
#[cfg(target_arch = "m68k")]
use crate::flight::bound;
use crate::flight::{mul, sn};
#[inline(always)]
fn q(a: i32, b: i32) -> i32 {
    (mul(a, b) + 128) >> 8
}
/// Renvoie trois lignes Q8. La deuxième croît vers le bas de l’écran.
/// Le lacet précède le tangage et le roulis. Les trois angles sont périodiques.
/// Sur la cible, appeler draw puis render46 après la logique du jeu.
/// flush46 copie la liste au prochain retour vertical, avant le pilote vidéo.
/// Les changements de position seuls conservent les formes projetées.
#[inline(always)]
pub fn axes(yaw: i32, pitch: i32, roll: i32) -> [[i32; 3]; 3] {
    let (s, c) = (sn(yaw), sn(yaw + 64));
    let (t, d) = (sn(pitch), sn(pitch + 64));
    let (r, e) = (sn(roll), sn(roll + 64));
    let a = q(s, t);
    let b = q(c, t);
    [
        [q(c, e) - q(a, r), -q(d, r), q(s, e) + q(b, r)],
        [-q(c, r) - q(a, e), -q(d, e), q(b, e) - q(s, r)],
        [-q(s, d), t, q(c, d)],
    ]
}
/// # Safety
/// Réserver 0x108000..0x108fff et installer spans46.s. Deux objets par trame.
/// Ne pas partager les sprites 241..368 avec une autre couche active.
#[inline(always)]
#[cfg(target_arch = "m68k")]
pub unsafe fn draw(id: i32, x: i32, y: i32, size: i32, yaw: i32, pitch: i32, roll: i32) {
    object(0x108300, 75, id, x, y, size, yaw, pitch, roll);
}
/// # Safety
/// Ajouter le second corps, derrière le premier, après draw. Effacer les mots 75 et 77 au début de la trame.
#[cfg(target_arch = "m68k")]
#[inline(never)]
pub unsafe fn escort(id: i32, x: i32, y: i32, size: i32, yaw: i32, pitch: i32, roll: i32) {
    object(
        0x108f00,
        77,
        bound(id, 0, 4),
        x,
        y,
        bound(size, 3, 8),
        yaw,
        pitch,
        roll,
    );
}
#[cfg(target_arch = "m68k")]
#[inline(never)]
unsafe fn object(
    address: usize,
    flag: usize,
    id: i32,
    x: i32,
    y: i32,
    size: i32,
    yaw: i32,
    pitch: i32,
    roll: i32,
) {
    let m = axes(yaw, pitch, roll);
    let p = address as *mut i16;
    let put = |i: usize, v: i32| core::ptr::write_volatile(p.add(i), v as i16);
    put(0, bound(id, 0, 10) * 2);
    put(1, x << 7);
    put(2, ((48 - y) << 7) | 1);
    put(3, mul(bound(size, 3, 16), 10));
    macro_rules! column {
        ($i:literal) => {{
            let i = $i;
            put(4 + i, m[0][i]);
            put(7 + i, m[1][i]);
            put(10 + i, m[2][i]);
            put(13 + i, (-m[0][i] - m[1][i] + m[2][i]) >> 1);
        }};
    }
    column!(0);
    column!(1);
    column!(2);
    ir68_3d::video::word(flag, 1);
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rotations() {
        for yaw in 0..256 {
            for pitch in [-64, -16, 0, 17, 64] {
                let a = axes(yaw, pitch, yaw + 13);
                for i in 0..3 {
                    for j in i..3 {
                        let dot: i32 = (0..3).map(|k| a[i][k] * a[j][k]).sum();
                        assert!((dot - if i == j { 65536 } else { 0 }).abs() < 1600);
                    }
                }
            }
        }
    }
}

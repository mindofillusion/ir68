//! Projection du secteur, gestion des coordonnées et trajet en perspective.
//! La couche FIX couvre 40 colonnes de 32 cases, en mémoire colonne par colonne.
use crate::flight::{bound, mul, sn};
use core::ptr::write_volatile;
#[inline(always)]
pub fn axis(x: i32, keys: i32, minus: i32, plus: i32) -> i32 {
    let mut v = x;
    if keys & minus != 0 {
        v -= 1
    }
    if keys & plus != 0 {
        v += 1
    }
    bound(v, 0, 8191)
}
#[inline(always)]
pub fn chart_point(packed: u16) -> (i32, i32) {
    (
        160 + 2 * (packed as i8 as i32),
        120 - ((packed as i16 as i32) >> 8),
    )
}
#[inline(always)]
pub fn streak(i: i32, t: i32) -> (i32, i32) {
    let a = i << 2;
    let phase = (mul(i, 37) + (t << 2)) & 127;
    const RADIUS: [i16; 128] = {
        let mut a = [0i16; 128];
        let mut j = 0;
        while j < 128 {
            a[j] = (12 + ((j * j) >> 6)) as i16;
            j += 1;
        }
        a
    };
    let r = RADIUS[phase as usize] as i32;
    (160 + (mul(sn(a + 64), r) >> 8), 108 + (mul(sn(a), r) >> 8))
}
/// # Safety
/// Réserver un bloc de 2*n mots sur le 68000, i dans 0..n.
#[inline(always)]
pub unsafe fn point(dst: *mut u16, n: usize, i: usize, x: i32, y: i32) {
    write_volatile(dst.add(i), ((-(y - 8) << 7) | 1) as u16);
    write_volatile(dst.add(n + i), ((x - 8) << 7) as u16);
}
/// # Safety
/// Adresser les 1280 mots du tampon à 0x104000, x dans 0..40 et y dans 0..32.
#[inline(always)]
pub unsafe fn tile(x: usize, y: usize, v: i32) {
    write_volatile((0x104000 as *mut u16).add((x << 5) + y), v as u16)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds() {
        assert_eq!(axis(0, 4, 4, 8), 0);
        assert_eq!(axis(8191, 8, 4, 8), 8191);
        assert_eq!(axis(8, 12, 4, 8), 8);
        assert_eq!(axis(5, 1, 2, 1), 6);
    }
    #[test]
    fn origin() {
        assert_eq!(chart_point(0), (160, 120));
        assert_eq!(chart_point(0xc0c0), (32, 184));
        assert_eq!(chart_point(0x3f3f), (286, 57));
    }
    #[test]
    fn stream() {
        for i in 0..64 {
            for t in 0..96 {
                let (x, y) = streak(i, t);
                assert_eq!(streak(i, t + 32), (x, y));
                assert!((-110..430).contains(&x) && (-162..378).contains(&y));
            }
        }
    }
    #[test]
    fn scb() {
        let mut buf = [0u16; 126];
        unsafe {
            point(buf.as_mut_ptr(), 63, 62, 160, 120);
        }
        assert_eq!(buf[62], 0xc801);
        assert_eq!(buf[125], 152 << 7);
    }
}

//! IR68 41. Relief périodique reproductible, altitude et densité de brume.
//! Coordonnées en unités entières, motif de 1024 × 1024. Graines 0 à 255.
//!
//! # Exemple
//! ```
//! use ir68_3d::surface::{height, haze};
//! let sol = height(11, 72, 10);
//! assert_eq!(sol, height(11, 1096, 10));
//! let altitude = sol + 25;
//! assert!(haze(altitude, 420) <= haze(sol, 420));
//! ```
use crate::flight::{bound, mul};
#[inline(never)]
fn sample(x: i32, y: i32, s: i32) -> i32 {
    let a = (x + mul(y, 157) + (s << 4)) & 4095;
    let n = mul(a ^ 173, (a << 2) + 3451);
    ((n ^ (n >> 8) ^ (n >> 14)) & 255) - 128
}
#[inline(never)]
fn octave(x: i32, y: i32, s: i32, shift: i32) -> i32 {
    let mask = 1023 >> shift;
    let u = x >> shift;
    let v = y >> shift;
    let k = (1 << shift) - 1;
    let l = |a, b, t| a + (mul(b - a, t & k) >> shift);
    let row = |j| {
        l(
            sample(u & mask, j & mask, s),
            sample((u + 1) & mask, j & mask, s),
            x,
        )
    };
    l(row(v), row(v + 1), y)
}
/// Hauteur comprise entre 0 et 127, quatre octaves. Interroger localement sur
/// 68000 ou calculer une bande complète pendant la construction de la ROM.
#[inline(never)]
pub fn height(seed: i32, x: i32, y: i32) -> i32 {
    let s = seed & 255;
    let x = x & 1023;
    let y = y & 1023;
    let a = octave(x, y, s, 6);
    let b = octave(x, y, s + 1, 5);
    let c = octave(x, y, s + 2, 4);
    let d = octave(x, y, s + 3, 3);
    bound(60 + ((a + (b >> 1) + (c >> 2) + (d >> 3)) >> 2), 0, 127)
}
/// 0 = ciel clair, 15 = brume opaque. La brume décroît avec l'altitude.
#[inline(never)]
pub fn haze(alt: i32, range: i32) -> i32 {
    bound(
        (mul(128 - bound(alt, 0, 128), bound(range, 0, 512))) >> 12,
        0,
        15,
    )
}
/// Lumière diffuse issue de la pente locale pour préparer les palettes.
#[inline(never)]
pub fn light(left: i32, right: i32, sun: i32) -> i32 {
    bound(7 + (mul(left - right, bound(sun, -32, 32)) >> 5), 1, 14)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seam() {
        for i in -1024..1024 {
            let a = height(7, i, 12);
            assert_eq!(a, height(7, i + 1024, 1036));
            assert!((0..128).contains(&a))
        }
    }
    #[test]
    fn air() {
        assert_eq!(haze(128, 500), 0);
        assert_eq!(haze(0, 512), 15);
        assert_eq!(light(25, 10, 32), 14)
    }
}

/// Projette trois coupes de terrain de 20 facettes au prochain appel de ridge47.
/// # Safety
/// Réserver 0x109000..0x109117 et les sprites 153..212 à la scène de survol.
#[cfg(target_arch="m68k")]
#[inline(always)]
pub unsafe fn camera(seed:i32,x:i32,z:i32,h:i32,roll:i32) {
    let dst=0x109000 as *mut i16;
    let put=|i,v:i32| core::ptr::write_volatile(dst.add(i),v as i16);
    put(0,1+(seed&3));put(1,x&1023);put(2,z&1023);put(3,h);put(4,roll);
}

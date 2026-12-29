//! Arithmétique bornée pour coordonnées, compteurs et conversions vidéo.
//! Accessible aussi par `ir68_2d::fixed::saturation`.
//!
//! ```
//! use ir68_3d::fixed::saturation::{pixel_q8, q15, i32_to_u8, sub_u16};
//! assert_eq!(pixel_q8(-1), -1);
//! assert_eq!(pixel_q8(i32::MAX), i16::MAX);
//! assert_eq!(q15(i16::MIN, i16::MIN), i16::MAX);
//! assert_eq!(i32_to_u8(300), 255);
//! assert_eq!(sub_u16(6, 8), 0);
//! ```

/// Ramène une coordonnée entière à l'intervalle de -32 768 à 32 767.
#[inline(always)]
pub fn i32_to_i16(x: i32) -> i16 {
    x.clamp(-32768, 32767) as i16
}

/// Ramène un compteur signé à l'intervalle de 0 à 65 535.
#[inline(always)]
pub fn i32_to_u16(x: i32) -> u16 {
    x.clamp(0, 65535) as u16
}

/// Ramène une composante signée à l'intervalle de 0 à 255.
#[inline(always)]
pub fn i32_to_u8(x: i32) -> u8 {
    x.clamp(0, 255) as u8
}

/// Sature les valeurs négatives à zéro et les valeurs supérieures à 255 à 255.
#[inline(always)]
pub fn i16_to_u8(x: i16) -> u8 {
    x.clamp(0, 255) as u8
}

/// Limite un mot non signé à 255 avant conversion.
#[inline(always)]
pub fn u16_to_u8(x: u16) -> u8 {
    x.min(255) as u8
}

/// Limite un compteur non signé à 65 535 avant conversion.
#[inline(always)]
pub fn u32_to_u16(x: u32) -> u16 {
    x.min(65535) as u16
}

/// Accumule une dépense sur un mot, avec un plafond de 65 535.
#[inline(always)]
pub const fn add_u16(a: u16, b: u16) -> u16 {
    a.saturating_add(b)
}

/// Calcule la réserve restante, nulle en cas de dépassement.
#[inline(always)]
pub const fn sub_u16(a: u16, b: u16) -> u16 {
    a.saturating_sub(b)
}

/// Applique une variation dans la même unité que la coordonnée.
#[inline(always)]
pub const fn add_i32(a: i32, b: i32) -> i32 {
    a.saturating_add(b)
}

/// Calcule un écart signé borné, même entre les extrémités de l'espace.
#[inline(always)]
pub const fn sub_i32(a: i32, b: i32) -> i32 {
    a.saturating_sub(b)
}

/// Coordonnée Q8 vers le pixel inférieur, puis saturation sur un mot signé.
#[inline(always)]
pub fn pixel_q8(value: i32) -> i16 {
    i32_to_i16(value >> 8)
}

/// Produit Q15 arrondi vers le bas puis saturé. Le carré de -1 en Q15
/// donne 32 767, tandis que [super::ir68_q15] conserve le rebouclage.
#[inline(always)]
pub fn q15(a: i16, b: i16) -> i16 {
    i32_to_i16((i32::from(a) * i32::from(b)) >> 15)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_domain() {
        for x in 0..=u16::MAX {
            assert_eq!(u16_to_u8(x), u8::try_from(x).unwrap_or(255));
            let s = x as i16;
            let expected = u8::try_from(s).unwrap_or(if s < 0 { 0 } else { 255 });
            assert_eq!(i16_to_u8(s), expected);
            assert_eq!(i32_to_u8(s as i32), expected);
            assert_eq!(i32_to_u16(s as i32), s.max(0) as u16);
            assert_eq!(u32_to_u16(x as u32), x);
            assert_eq!(i32_to_i16(s as i32), s);
            assert_eq!(q15(s, i16::MIN), s.saturating_neg());
        }
    }

    #[test]
    fn endpoints() {
        assert_eq!(i32_to_i16(-32769), -32768);
        assert_eq!(i32_to_i16(32768), 32767);
        assert_eq!(i32_to_u16(i32::MAX), 65535);
        assert_eq!(i32_to_u8(i32::MIN), 0);
        assert_eq!(u32_to_u16(u32::MAX), 65535);
        assert_eq!(add_u16(65530, 20), 65535);
        assert_eq!(sub_u16(0, 1), 0);
        assert_eq!(add_i32(i32::MIN, -1), i32::MIN);
        assert_eq!(sub_i32(i32::MAX, -1), i32::MAX);
        assert_eq!(pixel_q8(-257), -2);
        assert_eq!(pixel_q8(i32::MIN), -32768);
        assert_eq!(q15(-1, 1), -1);
    }
}

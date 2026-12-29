//! Fonctions courtes, exportées séparément pour le compilateur MC68000.
//! Les opérations de somme et de différence sont modulo 2^32.
//!
//! ```
//! use ir68_3d::fixed::{ir68_q15, ir68_dot2};
//! assert_eq!(ir68_q15(1, -1), -1);
//! assert_eq!(ir68_dot2(2, 4, 3, -2), 2);
//! ```

pub mod saturation;

/// Produit exact de deux mots signés.
#[no_mangle]
pub extern "C" fn ir68_wide(x: i16, y: i16) -> i32 {
    x as i32 * y as i32
}

/// Produit en virgule fixe avec troncature arithmétique. Le retour sur
/// 16 bits reboucle, notamment pour le carré de -32768 en Q15.
#[inline(always)]
pub fn mul_shift<const SHIFT: u32>(x: i16, y: i16) -> i16 {
    assert!(SHIFT < 32);
    ((x as i32 * y as i32) >> SHIFT) as i16
}

macro_rules! fixed {
    ($name:ident, $bits:expr) => {
        #[doc = concat!("Produit signé, décalage de ", stringify!($bits), " bits.")]
        #[no_mangle]
        pub extern "C" fn $name(x: i16, y: i16) -> i16 {
            mul_shift::<$bits>(x, y)
        }
    };
}
fixed!(ir68_q8, 8);
fixed!(ir68_q15, 15);
fixed!(ir68_q16, 16);
fixed!(ir68_q17, 17);
fixed!(ir68_q19, 19);

/// Produit scalaire à deux composantes, arguments x, u, y, v.
#[no_mangle]
pub extern "C" fn ir68_dot2(x: i16, u: i16, y: i16, v: i16) -> i32 {
    (x as i32 * u as i32).wrapping_add(y as i32 * v as i32)
}

/// Déterminant de deux points, arguments x, y, u, v.
#[no_mangle]
pub extern "C" fn ir68_det2(x: i16, y: i16, u: i16, v: i16) -> i32 {
    (x as i32 * v as i32).wrapping_sub(y as i32 * u as i32)
}

/// Carré de la longueur d'un vecteur 2D, exact jusqu'à 2^31 inclus.
/// Pour deux composantes Q8, le résultat est en Q16. Comparer à un
/// seuil au carré évite la racine carrée et préserve les petites vitesses.
///
/// ```
/// use ir68_3d::fixed::squared_len;
/// assert_eq!(squared_len(3 * 256, 4 * 256), 25 << 16);
/// assert_eq!(squared_len(i16::MIN, i16::MIN), 0x8000_0000);
/// ```
#[inline(always)]
pub const fn squared_len(x: i16, y: i16) -> u32 {
    let (a, b) = (x as i32, y as i32);
    (a * a) as u32 + (b * b) as u32
}

/// Différence des carrés. Le signe indique l'axe de plus grande amplitude.
/// La plage ±2^30 tient dans i32, même pour la composante -32768.
#[inline(always)]
pub const fn squared_balance(x: i16, y: i16) -> i32 {
    let (a, b) = (x as i32, y as i32);
    a * a - b * b
}

/// Partie haute signée du produit. Le résultat est étendu sur 32 bits.
/// Le décalage arrondit vers moins l'infini, y compris pour -1.
#[inline(always)]
pub const fn mul_high(x: i16, y: i16) -> i32 {
    (x as i32 * y as i32) >> 16
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn products_at_edges() {
        for x in [i16::MIN, -32767, -1, 0, 1, 32767] {
            for y in [i16::MIN, -32767, -1, 0, 1, 32767] {
                let (a,b) = (i64::from(x), i64::from(y));
                assert_eq!(i64::from(squared_len(x,y)), a*a + b*b);
                assert_eq!(i64::from(squared_balance(x,y)), a*a - b*b);
                assert_eq!(i64::from(mul_high(x,y)), (a*b) >> 16);
            }
        }
    }
    #[test]
    fn signs() {
        assert_eq!(ir68_q15(-32768, -32768), -32768);
        assert_eq!(ir68_q17(-1, 1), -1);
        assert_eq!(ir68_wide(-32768, -32768), 1 << 30);
        assert_eq!(mul_shift::<31>(-1, 1), -1);
    }
    #[test]
    fn geometry() {
        assert_eq!(ir68_dot2(-32768, -32768, -32768, -32768), i32::MIN);
        assert_eq!(ir68_det2(2, 1, 3, 5), 7);
    }
}


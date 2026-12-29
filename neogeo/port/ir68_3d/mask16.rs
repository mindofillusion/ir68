//! Masques de seize positions, numérotées depuis le bit de poids faible.
//! Les fonctions acceptent le mot nul et ne lisent aucun port matériel.
//!
//! ```
//! use ir68_3d::mask16::{added, count, distance, take_first};
//! let previous = 0x0003;
//! let current = 0x8006;
//! let mut pending = added(previous, current);
//! assert_eq!(count(pending), 2);
//! assert_eq!(distance(previous, current), 3);
//! assert_eq!(take_first(&mut pending), Some(2));
//! assert_eq!(take_first(&mut pending), Some(15));
//! assert_eq!(take_first(&mut pending), None);
//! ```

/// Indice du premier bit actif en partant du poids faible. Renvoie 16 si vide.
#[inline(always)]
pub const fn first(bits: u16) -> u16 {
    bits.trailing_zeros() as u16
}

/// Nombre de zéros avant le premier bit actif en partant du poids fort.
/// Pour un plan de seize pixels dont le bit 15 est à gauche, donne la première
/// colonne visible, ou 16 si la ligne est vide.
#[inline(always)]
pub const fn leading(bits: u16) -> u16 {
    bits.leading_zeros() as u16
}

/// Nombre de positions actives, entre 0 et 16 inclus.
#[inline(always)]
pub const fn count(bits: u16) -> u16 {
    bits.count_ones() as u16
}

/// Distance de Hamming entre deux motifs de seize bits.
#[inline(always)]
pub const fn distance(a: u16, b: u16) -> u16 {
    count(a ^ b)
}

/// Isole le bit de poids faible actif. Renvoie zéro si le masque est vide.
#[inline(always)]
pub const fn lowest(bits: u16) -> u16 {
    bits & bits.wrapping_neg()
}

/// Efface le bit de poids faible actif, sans effet sur un masque vide.
#[inline(always)]
pub const fn without_lowest(bits: u16) -> u16 {
    bits & bits.wrapping_sub(1)
}

/// Retire et renvoie la première position active. Permet de vider une file
/// de seize positions distinctes dans l'ordre croissant.
#[inline]
pub fn take_first(bits: &mut u16) -> Option<u16> {
    if *bits == 0 {
        return None;
    }
    let position = first(*bits);
    *bits = without_lowest(*bits);
    Some(position)
}

/// Positions passées de zéro à un. Inverser les arguments pour les disparitions.
#[inline(always)]
pub const fn added(previous: u16, current: u16) -> u16 {
    current & !previous
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_masks() {
        for bits in 0..=u16::MAX {
            let mut pending = bits;
            let mut n = 0;
            let mut left = 16;
            let mut right = 16;
            for index in 0..16 {
                let one = 1u16 << index;
                if bits & one != 0 {
                    right = right.min(index);
                    left = 15 - index;
                    n += 1;
                    assert_eq!(lowest(pending), one);
                    assert_eq!(take_first(&mut pending), Some(index));
                }
            }
            assert_eq!(first(bits), right);
            assert_eq!(leading(bits), left);
            assert_eq!(count(bits), n);
            assert_eq!(pending, 0);
            assert_eq!(take_first(&mut pending), None);
            assert_eq!(lowest(bits) ^ without_lowest(bits), bits);
        }
    }

    #[test]
    fn transitions() {
        for x in 0..=u16::MAX {
            for y in [0, 0xffff, 0x5555, 0x8001, x, !x] {
                assert_eq!(added(x, y), y ^ (x & y));
                assert_eq!(count(added(x, y)) + count(added(y, x)), distance(x, y));
            }
        }
    }
}

//! Deux vues indépendantes de 5 × 16 pixels dans une tuile sprite Neo Geo.
//!
//! Au réglage horizontal 4, le LSPC lit les colonnes 2, 4, 8, 12 et 14.
//! Le retournement horizontal sélectionne les colonnes complémentaires
//! 13, 11, 7, 3 et 1. Le réglage vertical reste libre. Un retournement
//! change de vue, il ne produit donc pas un miroir du premier dessin.

/// Valeur à placer dans les bits 8 à 11 de SCB2.
pub const HORIZONTAL: u16 = 4;
/// Bit de retournement horizontal du mot d'attributs SCB1.
pub const HFLIP: u16 = 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum View {
    First,
    Second,
}

impl View {
    /// Conserve la palette, la banque, l'animation et le retournement vertical.
    #[inline(always)]
    pub const fn attributes(self, original: u16) -> u16 {
        match self {
            Self::First => original & !HFLIP,
            Self::Second => original | HFLIP,
        }
    }
}

/// Mot SCB2. Le paramètre vertical est le code matériel de 0 à 255.
#[inline(always)]
pub const fn zoom(vertical: u8) -> u16 {
    (HORIZONTAL << 8) | vertical as u16
}

/// Images rangées par ligne, 5 indices de palette par ligne. Le second
/// dessin est fourni dans son sens de lecture normal. Les pixels inutilisés
/// restent transparents. Renvoie None pour tout indice supérieur à 15.
#[cfg(not(target_arch = "m68k"))]
pub fn pair(first: &[u8; 80], second: &[u8; 80]) -> Option<[u8; 128]> {
    const TAPS: [usize; 5] = [2, 4, 8, 12, 14];
    let mut tile = [0; 256];
    for y in 0..16 {
        for (i, &x) in TAPS.iter().enumerate() {
            tile[16 * y + x] = first[5 * y + i];
            tile[16 * y + 15 - x] = second[5 * y + i];
        }
    }
    crate::tiles::sprite(&tile)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_fields() {
        for w in 0..=u16::MAX {
            assert_eq!(View::First.attributes(w), w & 0xfffe);
            assert_eq!(View::Second.attributes(w), w | 1);
        }
        for y in 0..=255 {
            assert_eq!(zoom(y), 0x400 + y as u16);
        }
    }

    fn pixel(t: &[u8; 128], x: usize, y: usize) -> u8 {
        let offset = 4 * y + if x < 8 { 64 } else { 0 };
        [0, 2, 1, 3].iter().enumerate().fold(0, |v, (bit, plane)| {
            v | (((t[offset + plane] >> (x % 8)) & 1) << bit)
        })
    }

    #[test]
    fn all_positions_and_colors() {
        for shift in 0..16 {
            let a = core::array::from_fn(|i| (i as u8 + shift) & 15);
            let b = core::array::from_fn(|i| (3 * i as u8 + shift) & 15);
            let t = pair(&a, &b).unwrap();
            for y in 0..16 {
                for (i, x) in [2, 4, 8, 12, 14].into_iter().enumerate() {
                    assert_eq!(pixel(&t, x, y), a[5 * y + i]);
                    assert_eq!(pixel(&t, 15 - x, y), b[5 * y + i]);
                }
                for x in [0, 5, 6, 9, 10, 15] {
                    assert_eq!(pixel(&t, x, y), 0);
                }
            }
        }
        for i in 0..80 {
            let mut bad = [0; 80];
            bad[i] = 16;
            assert!(pair(&bad, &[0; 80]).is_none());
            assert!(pair(&[0; 80], &bad).is_none());
        }
    }
}


/// Bande centrée de 32 tuiles. La moitié basse commence à la ligne 0,
/// la moitié haute finit à 511. Les deux lignes de débordement de L0
/// (255 et 256) doivent rester transparentes, notamment pendant la chute.
#[inline]
pub const fn centered_row(line: u16) -> Option<u8> {
    match line {
        0..=254 => Some(32 + (line / 8) as u8),
        257..=511 => Some(((line - 256) / 8) as u8),
        _ => None,
    }
}

/// Construit les mots SCB2 et SCB3 pour une paroi de 256 unités.
/// La distance est la profondeur perpendiculaire Q8. Le déplacement
/// de l'œil est positif vers le sol, en unités de la même grille.
/// Utilisé à la construction pour éviter une division par rayon.
#[cfg(not(target_arch = "m68k"))]
pub fn centered_wall(focal: u16, depth: u16, horizon: i16, drop: i16) -> Option<(u16, u16)> {
    if depth == 0 || focal == 0 || !(-128..=128).contains(&drop) {
        return None;
    }
    let z = i32::from(depth);
    let half = ((128 * i32::from(focal) + z / 2) / z).clamp(1, 255);
    let offset = half * i32::from(drop);
    let shift = (offset + 64 * offset.signum()) / 128;
    let pos = (shift - i32::from(horizon)) & 511;
    Some((zoom((half - 1) as u8), ((pos as u16) << 7) | 32))
}

#[cfg(test)]
mod close_tests {
    use super::*;
    #[test]
    fn horizon_and_limits() {
        assert_eq!(centered_row(511), Some(31));
        assert_eq!(centered_row(0), Some(32));
        for n in 0..255 {
            assert_eq!(centered_row(n).unwrap() + centered_row(511 - n).unwrap(), 63);
        }
        for n in [255, 256, 512] { assert_eq!(centered_row(n), None); }
        assert_eq!(centered_wall(219, 0, 100, 0), None);
        assert_eq!(centered_wall(219, 135, 100, 0), Some((0x4cf, (412 << 7) | 32)));
    }
    #[test]
    fn scale_and_fall() {
        for z in 1..256 {
            let (reg, y) = centered_wall(219, z, 100, 0).unwrap();
            let h = i32::from((reg & 255) + 1);
            if z >= 110 { assert!(2 * (h * i32::from(z) - 28032).abs() <= i32::from(z)); }
            for d in 0..=72 {
                let (r, a) = centered_wall(219, z, 100, d).unwrap();
                let (_, b) = centered_wall(219, z, 100, -d).unwrap();
                assert_eq!(reg, r);
                assert_eq!(a & 63, 32);
                assert_eq!(a.wrapping_add(b), y.wrapping_mul(2));
            }
        }
    }
}

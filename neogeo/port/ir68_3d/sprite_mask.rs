//! Occultation exacte d'une ligne de sprites, de l'avant vers le fond.
//! Seuls les pixels opaques effectivement émis alimentent la couverture.
//! Un bit 0 (trou, découpe ou bande rejetée) ne cache jamais un autre objet.
//! Une bande entière peut être omise si aucun de ses pixels ne contribue
//! sur toutes les lignes. Repartir avec une ligne vide à chaque Y.

#[derive(Default)]
pub struct SpriteLine {
    words: [u16; 20],
}

impl SpriteLine {
    /// Bit de poids faible à gauche, après retournement et réduction.
    /// Renvoie les pixels encore visibles dans le repère local de la bande.
    #[inline]
    pub fn add(&mut self, x: i16, opaque: u16) -> u16 {
        if opaque == 0 || !(-15..320).contains(&x) {
            return 0;
        }
        if x < 0 {
            let shift = -x;
            let bits = opaque >> shift;
            let fresh = bits & !self.words[0];
            self.words[0] |= bits;
            return fresh << shift;
        }
        let i = (x >> 4) as usize;
        let shift = x & 15;
        let low = opaque << shift;
        let mut fresh = (low & !self.words[i]) >> shift;
        self.words[i] |= low;
        if shift != 0 && i < 19 {
            let high = opaque >> (16 - shift);
            fresh |= (high & !self.words[i + 1]) << (16 - shift);
            self.words[i + 1] |= high;
        }
        fresh
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn holes_and_multiple_sprites() {
        let mut line = SpriteLine::default();
        assert_eq!(line.add(9, 0xf00f), 0xf00f);
        assert_eq!(line.add(13, 0x7f), 0x7f);
        assert_eq!(line.add(9, 0xffff), 0x0800);
        assert_eq!(line.add(9, 0xffff), 0);
        assert_eq!(line.add(-15, 0xffff), 0x8000);
        assert_eq!(line.add(319, 0xffff), 1);
    }
    #[test]
    fn agrees_with_pixel_reference() {
        for origin in -32..350 {
            let mut line = SpriteLine::default();
            let mut pixels = [false; 320];
            for (dx, mask) in [(0, 0x0ff0), (-5, 0xa977), (6, 0x5bad), (0, 0xffff)] {
                let x = origin + dx;
                let mut expected = 0;
                for bit in 0..16 {
                    let i = (x + bit) as usize;
                    if i < 320 && mask & (1 << bit) != 0 && !pixels[i] {
                        expected |= 1 << bit;
                        pixels[i] = true;
                    }
                }
                assert_eq!(line.add(x, mask), expected);
            }
        }
    }
}

/// Intervalle de bandes adjacentes, extrémité droite exclue.
/// Chaque bande comporte 16 colonnes et 256 lignes avant réduction.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpaqueRun {
    pub first: u8,
    pub end: u8,
    pub radius: u8,
}

/// Préparation sur hôte pour huit bandes. Un trou exclut toute la bande
/// de la tranche considérée. La préférence pour une marge verticale de
/// 20 lignes n'intervient que dans le classement des rectangles valides.
pub fn opaque_run(mut row: impl FnMut(u8, u8) -> u16) -> OpaqueRun {
    let mut best = (0u16, 0, 0, 0);
    for radius in [48u8, 64, 80] {
        let mut start = 0;
        for i in 0..8 {
            if (128 - radius..128 + radius).all(|y| row(i, y) == u16::MAX) {
                let score = u16::from(i + 1 - start) * u16::from(radius - 20);
                best = best.max((score, radius, start, i + 1));
            } else {
                start = i + 1;
            }
        }
    }
    OpaqueRun { first: best.2, end: best.3, radius: best.1 }
}

#[cfg(test)]
mod certificate_tests {
    use super::*;
    #[test]
    fn holes_split_or_shrink() {
        assert_eq!(opaque_run(|_, _| 0), OpaqueRun::default());
        let r = opaque_run(|i, y| if i == 2 && y == 127 { 0xfffe } else { 0xffff });
        assert_eq!((r.first, r.end, r.radius), (3, 8, 80));
        let r = opaque_run(|_, y| if y == 50 { 0x7fff } else { 0xffff });
        assert_eq!(r.radius, 64);
    }
}

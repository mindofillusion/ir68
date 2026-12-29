//! Descripteurs de tuile SCB1 communs aux moteurs 2D et 3D.
//! Ces deux mots sont prêts à transmettre au pilote, sans accès à la VRAM.
//!
//! ```
//! use ir68_3d::scb1::Tile;
//! let tile = Tile::new(0x5_1234, 9, true, false).unwrap();
//! assert_eq!(tile.words(), [0x1234, 0x0951]);
//! let reflected = tile.with_palette(2).with_flips(false, true);
//! assert_eq!(reflected.words(), [0x1234, 0x0252]);
//! assert_eq!(Tile::from_words(reflected.words()), Some(reflected));
//! ```

/// Tuile statique. Le premier mot contient les 16 bits bas de l'identifiant.
/// Le second contient la palette, les trois bits hauts et les deux miroirs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tile([u16; 2]);

impl Tile {
    /// Premier identifiant hors du format utilisé par le moteur.
    pub const LIMIT: u32 = 1 << 19;

    /// Construit une tuile avec un identifiant sur 19 bits et une palette sur 8 bits.
    pub const fn new(id: u32, palette: u8, flip_x: bool, flip_y: bool) -> Option<Self> {
        if id >= Self::LIMIT {
            return None;
        }
        Some(Self([
            id as u16,
            ((palette as u16) << 8)
                | (((id >> 16) as u16) << 4)
                | ((flip_y as u16) << 1)
                | flip_x as u16,
        ]))
    }

    /// Relit exactement le sous-ensemble produit par [Tile::new].
    /// Les attributs hors de ce format (bits 7, 3 et 2) sont refusés.
    pub const fn from_words(words: [u16; 2]) -> Option<Self> {
        if words[1] & 0x008c != 0 {
            return None;
        }
        Some(Self(words))
    }

    /// Renvoie l'identifiant complet, y compris les bits 16 à 18.
    pub const fn id(self) -> u32 {
        self.0[0] as u32 | (((self.0[1] & 0x70) as u32) << 12)
    }

    /// Indice de la palette.
    pub const fn palette(self) -> u8 {
        (self.0[1] >> 8) as u8
    }

    /// Miroirs horizontal puis vertical.
    pub const fn flips(self) -> (bool, bool) {
        (self.0[1] & 1 != 0, self.0[1] & 2 != 0)
    }

    /// Change uniquement la palette, par exemple pour un clignotement.
    pub const fn with_palette(self, palette: u8) -> Self {
        Self([self.0[0], (self.0[1] & 0xff) | ((palette as u16) << 8)])
    }

    /// Remplace les deux miroirs et conserve la palette et l'identifiant.
    pub const fn with_flips(self, x: bool, y: bool) -> Self {
        Self([self.0[0], (self.0[1] & !3) | x as u16 | ((y as u16) << 1)])
    }

    /// Copie les deux mots dans l'ordre de transmission.
    pub const fn words(self) -> [u16; 2] {
        self.0
    }

    /// Emprunte les deux mots, notamment pour comparer deux poses.
    pub const fn as_words(&self) -> &[u16; 2] {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ids() {
        for id in 0..Tile::LIMIT {
            let tile = Tile::new(id, 255, true, false).unwrap();
            assert_eq!(tile.id(), id);
            assert_eq!(tile.with_palette(0).with_flips(false, true).id(), id);
        }
        assert_eq!(Tile::new(Tile::LIMIT, 0, false, false), None);
    }

    #[test]
    fn all_attributes() {
        for flags in 0..=u16::MAX {
            let words = [0x1234, flags];
            let Some(tile) = Tile::from_words(words) else {
                assert_ne!(flags & 0x8c, 0);
                continue;
            };
            let (x, y) = tile.flips();
            assert_eq!(Tile::new(tile.id(), tile.palette(), x, y), Some(tile));
            assert_eq!(tile.as_words(), &words);
            assert_eq!(tile.with_palette(0x55).words()[1], (flags & 255) | 0x5500);
            assert_eq!(tile.with_flips(true, false).words()[1], (flags & !3) | 1);
        }
    }
}

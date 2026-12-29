//! Réutiliser une forme de tuile malgré les changements de couleur ou d'orientation.
//!
//! Conversion hors ligne, sans perte sur les identifiants de couleur.
//! Le fond transparent porte le numéro zéro. La conversion précise vers
//! le format couleur de la machine reste à la charge de l'appelant.
//!
//! ```
//! use ir68_3d::motif::Tile;
//! let mut left = [0; 256];
//! let mut right = [0; 256];
//! left[0] = 51;
//! right[15] = 7;
//! let a = Tile::canonical(&left).unwrap();
//! let b = Tile::canonical(&right).unwrap();
//! assert_eq!(a.layers[0].planes, b.layers[0].planes);
//! assert_eq!(a.flip ^ b.flip, 1);
//! assert_eq!(a.color_at(0, 0), Some(51));
//! assert_eq!(b.color_at(15, 0), Some(7));
//! ```
use crate::tiles::sprite;

/// Une forme 4 bits. Le premier élément de la palette vaut toujours zéro.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Layer {
    pub planes: [u8; 128],
    pub palette: [u32; 16],
}

impl Layer {
    fn index(&self, x: usize, y: usize) -> usize {
        let start = (if x < 8 { 64 } else { 0 }) + y * 4;
        let mut color = 0;
        for (shift, offset) in [0, 2, 1, 3].into_iter().enumerate() {
            color |= (((self.planes[start + offset] >> (x & 7)) & 1) as usize) << shift;
        }
        color
    }
}

/// Une ou deux couches 16×16, même miroir pour les deux.
/// Les deux masques sont disjoints. Une couche vide peut être omise.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tile {
    pub layers: [Layer; 2],
    /// Bit zéro pour le miroir horizontal, bit un pour le vertical.
    pub flip: u8,
    /// Nombre de couleurs hors fond, de zéro à trente.
    pub colors: u8,
}

impl Tile {
    /// Conserver l'orientation d'origine. Les couleurs sont numérotées
    /// par ordre de rencontre de gauche à droite, du haut vers le bas.
    pub fn direct(source: &[u32; 256]) -> Option<Self> {
        Self::encode(source, 1)
    }

    /// Retenir le plus petit motif parmi les quatre orientations après
    /// renumérotation. Refuser toute 31e couleur opaque sans troncature.
    pub fn canonical(source: &[u32; 256]) -> Option<Self> {
        Self::encode(source, 4)
    }

    fn encode(source: &[u32; 256], limit: u8) -> Option<Self> {
        let mut best = [255; 256];
        let mut table = [0; 31];
        let mut flip = 0;
        let mut colors = 0;
        for orientation in 0..limit {
            let xor = [0, 15, 240, 255][orientation as usize];
            let mut ids = [0; 31];
            let mut n = 0;
            let mut pattern = [0; 256];
            for (i, code) in pattern.iter_mut().enumerate() {
                let key = source[i ^ xor];
                if key != 0 {
                    let mut j = 1;
                    while j <= n && ids[j] != key { j += 1; }
                    if j == ids.len() { return None; }
                    if j > n { ids[j] = key; n = j; }
                    *code = j as u8;
                }
            }
            if pattern < best {
                best = pattern;
                table = ids;
                flip = orientation;
                colors = n as u8;
            }
        }
        let layers = core::array::from_fn(|layer| {
            let base = layer * 15;
            let mut palette = [0; 16];
            palette[1..].copy_from_slice(&table[base + 1..base + 16]);
            let codes = best.map(|id| {
                let k = id.wrapping_sub(base as u8);
                if k <= 15 { k } else { 0 }
            });
            Layer { planes: sprite(&codes).unwrap(), palette }
        });
        Some(Self { layers, flip, colors })
    }

    /// Relire les plans en appliquant les miroirs. Coordonnée hors tuile
    /// ou orientation invalide donne None. Le fond renvoie Some(0).
    pub fn color_at(&self, x: usize, y: usize) -> Option<u32> {
        if x >= 16 || y >= 16 || self.flip > 3 { return None; }
        let x = if self.flip & 1 != 0 { 15 - x } else { x };
        let y = if self.flip & 2 != 0 { 15 - y } else { y };
        for layer in self.layers.iter().rev() {
            let k = layer.index(x, y);
            if k != 0 { return Some(layer.palette[k]); }
        }
        Some(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn boundaries() {
        for n in 0..=31 {
            let mut p = [0; 256];
            for i in 0..n { p[i] = 1 + i as u32; }
            for encoded in [Tile::direct(&p), Tile::canonical(&p)] {
                if n == 31 { assert!(encoded.is_none()); continue; }
                let t = encoded.unwrap();
                assert_eq!(t.colors as usize, n);
                assert_eq!(t.layers[1].planes == [0; 128], n <= 15);
                for i in 0..256 { assert_eq!(t.color_at(i % 16, i / 16), Some(p[i])); }
                assert_eq!(t.color_at(16, 0), None);
            }
        }
    }
    #[test]
    fn mirrors() {
        let p: [u32; 256] = core::array::from_fn(|i| ((i * 43 + i / 3) % 29) as u32);
        let a = Tile::canonical(&p).unwrap();
        for xor in [0, 15, 240, 255] {
            let q = core::array::from_fn(|i| p[i ^ xor] * 7001);
            let b = Tile::canonical(&q).unwrap();
            for j in 0..2 { assert_eq!(a.layers[j].planes, b.layers[j].planes); }
            for i in 0..256 { assert_eq!(b.color_at(i % 16, i / 16), Some(q[i])); }
        }
    }
}

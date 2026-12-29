//! Préparation de tableaux en RAM, sans allocation ni accès aux ports vidéo.
//!
//! Les longueurs sont connues à la compilation. Un tableau vide ne provoque
//! aucun accès. L'arithmétique sur les mots est effectuée modulo 65 536.
//! Le même module est accessible via `ir68_2d::word_table`.
//!
//! ```
//! use ir68_3d::word_table::{expand, offset, sum};
//! let mut tiles = [0; 256];
//! tiles[7] = 15;
//! tiles[255] = 42;
//! let mut row = [0; 3];
//! expand(&[255, 7, 7], &tiles, &mut row);
//! offset(&mut row, 0x100);
//! assert_eq!(row, [298, 271, 271]);
//! assert_eq!(sum(&row), 840);
//! ```

/// Remplace chaque indice par le mot correspondant, dans l'ordre des indices.
/// Les 256 entrées rendent tout indice `u8` valide, y compris 0 et 255.
#[inline(always)]
pub fn expand<const N: usize>(indices: &[u8; N], table: &[u16; 256], out: &mut [u16; N]) {
    let mut i = 0;
    while i < N {
        out[i] = table[indices[i] as usize];
        i += 1;
    }
}

/// Ajoute une base à chaque mot, sur place. Pour soustraire une base `b`,
/// passer `b.wrapping_neg()`. La retenue traverse les éventuels champs de bits.
/// Appliquer cette opération avant d'ajouter des attributs de tuile.
#[inline(always)]
pub fn offset<const N: usize>(words: &mut [u16; N], base: u16) {
    let mut i = 0;
    while i < N {
        words[i] = words[i].wrapping_add(base);
        i += 1;
    }
}

/// Additionne les mots modulo 65 536. Renvoie zéro pour un tableau vide.
#[inline(always)]
pub fn sum<const N: usize>(words: &[u16; N]) -> u16 {
    let mut total = 0u16;
    let mut i = 0;
    while i < N {
        total = total.wrapping_add(words[i]);
        i += 1;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_single() {
        let mut empty = [];
        expand(&[], &[1; 256], &mut empty);
        offset(&mut empty, 1);
        assert_eq!(sum(&empty), 0);
        let mut one = [0xffff];
        offset(&mut one, 1);
        assert_eq!(one, [0]);
    }

    #[test]
    fn wrap_and_restore() {
        let mut words = [0xffff, 0, 0x8000, 0x7fff, 2];
        assert_eq!(sum(&words), 0);
        offset(&mut words, 0x8001);
        assert_eq!(words, [0x8000, 0x8001, 1, 0, 0x8003]);
        offset(&mut words, 0x8001u16.wrapping_neg());
        assert_eq!(words, [0xffff, 0, 0x8000, 0x7fff, 2]);
    }

    #[test]
    fn full_table_in_reverse() {
        let table = core::array::from_fn(|i| (i as u16) * 257);
        let indices: [u8; 256] = core::array::from_fn(|i| 255 - i as u8);
        let mut words = [0; 256];
        expand(&indices, &table, &mut words);
        for (i, &word) in words.iter().enumerate() {
            assert_eq!(word, table[255 - i]);
        }
    }
}

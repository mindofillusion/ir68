//! Dictionnaire exact de blocs de tuiles Neo Geo sur une page de 65 536 tuiles.
//! L'hôte produit les plans C et un numéro de tuile absolu (mot bas) par bloc.
//! Le pilote porte les bits de page dans l'attribut SCB1 de toute la série.
extern crate std;
use std::{collections::HashMap, vec::Vec};

pub const TILE: usize = 128;
pub const PAGE: usize = 1 << 16;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    BadBlock,
    BadPage,
    Full,
}

pub struct Packed {
    pub planes: Vec<u8>,
    pub words: Vec<u8>,
    pub attribute: u16,
}

/// Conserve l'ordre de première apparition et compare tous les octets.
/// Un bloc peut être une tuile, une colonne ou un panorama complet.
/// Aucun bloc ni dictionnaire ne peut franchir la limite d'une page.
pub fn pack(source: &[u8], tiles: usize, first: usize) -> Result<Packed, Error> {
    let stride = tiles.checked_mul(TILE).ok_or(Error::BadBlock)?;
    if stride == 0 || source.is_empty() || source.len() % stride != 0 {
        return Err(Error::BadBlock);
    }
    if first >= 16 * PAGE {
        return Err(Error::BadPage);
    }
    let start = first % PAGE;
    let mut ids = HashMap::<&[u8], u16>::new();
    let mut planes = Vec::new();
    let mut words = Vec::with_capacity(source.len() / stride * 2);
    for block in source.chunks_exact(stride) {
        let index = if let Some(&known) = ids.get(block) {
            known
        } else {
            let at = start + planes.len() / TILE;
            if tiles > PAGE - at {
                return Err(Error::Full);
            }
            ids.insert(block, at as u16);
            planes.extend_from_slice(block);
            at as u16
        };
        words.extend_from_slice(&index.to_be_bytes());
    }
    Ok(Packed {
        planes,
        words,
        attribute: ((first / PAGE) as u16) << 4,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_last_column() {
        let mut bytes = [0u8; 6 * TILE];
        bytes[4 * TILE - 1] = 1;
        let p = pack(&bytes, 2, 2 * PAGE - 4).unwrap();
        assert_eq!(p.attribute, 16);
        assert_eq!(p.words, [255, 252, 255, 254, 255, 252]);
        assert_eq!(p.planes, &bytes[..4 * TILE]);
        assert!(matches!(pack(&bytes, 2, PAGE - 3), Err(Error::Full)));
    }
    #[test]
    fn reject_invalid_layouts() {
        assert!(matches!(pack(&[0; TILE], 0, 0), Err(Error::BadBlock)));
        assert!(matches!(
            pack(&[0; TILE], usize::MAX, 0),
            Err(Error::BadBlock)
        ));
        assert!(matches!(pack(&[0; TILE + 1], 1, 0), Err(Error::BadBlock)));
        assert!(matches!(pack(&[], 1, 0), Err(Error::BadBlock)));
        assert!(matches!(
            pack(&[0; TILE], 1, 16 * PAGE),
            Err(Error::BadPage)
        ));
    }
}

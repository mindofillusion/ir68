//! Raccordement des mots de tuile à un tableau compact en RAM, sur SER5.
#![no_std]

use ir68_2d::sprite::Tile;

/// Mot d'identifiant puis mot d'attributs dans l'ordre mémoire du 68000.
/// La sentinelle a tous ses bits positionnés, hors du format statique.
#[no_mangle]
pub extern "C" fn recolor(pair: u32, palette: u8, mirrors: u8) -> u32 {
    let Some(tile) = Tile::from_words([(pair >> 16) as u16, pair as u16]) else {
        return u32::MAX;
    };
    let updated = tile.with_palette(palette).with_flips(mirrors & 1 != 0, mirrors & 2 != 0);
    let [id, attributes] = updated.words();
    ((id as u32) << 16) | attributes as u32
}

/// Retourne l'identifiant sur 19 bits ou la sentinelle hors plage.
#[no_mangle]
pub extern "C" fn tile_number(pair: u32) -> u32 {
    match Tile::from_words([(pair >> 16) as u16, pair as u16]) {
        Some(tile) => tile.id(),
        None => u32::MAX,
    }
}

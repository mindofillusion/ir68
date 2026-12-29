//! Exemple de liaison IR68. Les offsets des images restent identiques quand
//! la banque de tuiles est déplacée. Les adresses sont exprimées en octets.
#![no_std]
use ir68_2d::rom24::{Address, Table};

const FRAMES: Table<4> = Table::from_words([0, 0x80, 0x100, 0x80]);

/// Renvoie une adresse de tuile ou la sentinelle hors du bus 24 bits.
#[no_mangle]
pub extern "C" fn tile_address(base: u32, frame: u16) -> u32 {
    Address::new(base)
        .and_then(|start| FRAMES.get(start, frame as usize))
        .map_or(u32::MAX, Address::raw)
}

// Points d'entrée minimaux pour l'éditeur de liens de la console.
// Cet exemple ne pilote ni la vidéo ni les entrées de la machine.
#[no_mangle]
pub extern "C" fn ir68_init() {}

#[no_mangle]
pub extern "C" fn ir68_frame() {}

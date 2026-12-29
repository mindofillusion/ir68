//! Entrées de contrôle pour le banc MC68000 sur SER5.
#![no_std]

use ir68_2d::word_table;

#[no_mangle]
pub extern "C" fn row_offset(words: &mut [u16; 128], base: u16) {
    word_table::offset(words, base);
}

#[no_mangle]
pub extern "C" fn row_sum(words: &[u16; 64]) -> u16 {
    word_table::sum(words)
}

#[no_mangle]
pub extern "C" fn row_expand(indices: &[u8; 256], table: &[u16; 256], out: &mut [u16; 256]) {
    word_table::expand(indices, table, out);
}

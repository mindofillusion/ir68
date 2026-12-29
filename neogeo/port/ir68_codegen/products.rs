//! Fonctions ABI C pour le banc des produits signés. Aucun accès matériel.
#![no_std]
use ir68_2d::fixed;

#[no_mangle]
pub extern "C" fn speed2(x: i16, y: i16) -> u32 {
    fixed::squared_len(x, y)
}

#[no_mangle]
pub extern "C" fn balance(x: i16, y: i16) -> i32 {
    fixed::squared_balance(x, y)
}

#[no_mangle]
pub extern "C" fn high(x: i16, y: i16) -> i32 {
    fixed::mul_high(x, y)
}

#[no_mangle]
pub extern "C" fn q10(x: i16, y: i16) -> i16 {
    fixed::mul_shift::<10>(x, y)
}

#[no_mangle]
pub extern "C" fn q15(x: i16, y: i16) -> i16 {
    fixed::mul_shift::<15>(x, y)
}

#[no_mangle]
pub extern "C" fn common(x: i16, y: i16, z: i16) -> i32 {
    (x as i32 * y as i32).wrapping_sub(x as i32 * z as i32)
}

#[no_mangle]
pub extern "C" fn square(x: i16) -> i32 {
    x as i32 * x as i32
}

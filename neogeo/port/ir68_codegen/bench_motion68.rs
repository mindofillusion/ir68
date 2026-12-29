//! Mesure de la progression et de l'interpolation sur le banc MC68000.
#![no_std]

use ir68_motion::{between, phase};

#[no_mangle]
pub extern "C" fn blend(lo: i16, hi: i16, f: u16) -> i16 {
    between(lo, hi, f)
}

#[no_mangle]
pub extern "C" fn position(d: u32) -> u16 {
    phase::<832>(d)
}

#[no_mangle]
pub extern "C" fn small(d: u32) -> u16 {
    phase::<13>(d)
}

#[no_mangle]
pub extern "C" fn large(d: u32) -> u16 {
    phase::<16383>(d)
}

#[no_mangle]
pub extern "C" fn fractional(d: u32) -> u32 {
    ir68_motion::phase_q8::<832>(d)
}

#[no_mangle]
pub extern "C" fn height(keys: &[i16; 13], d: u32) -> i16 {
    ir68_motion::sample(keys, d)
}

#[no_mangle]
pub extern "C" fn long_track(keys: &[i16; 16381], d: u32) -> i16 {
    ir68_motion::sample(keys, d)
}

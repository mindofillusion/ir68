//! Interpolation cubique du pilotage et des courbes de piste.
#![no_std]

#[no_mangle]
pub extern "C" fn lane_weight(f: u16) -> u16 {
    ir68_guide::ease_q8(f)
}

#[no_mangle]
pub extern "C" fn bend_weight(f: u16) -> u16 {
    ir68_race::ease_q10(f)
}

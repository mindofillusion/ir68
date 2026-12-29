//! Exercice de l'ABI externe de Phase::between sur le MC68000.
#![no_std]
use ir68_2d::view::Phase;

#[no_mangle]
pub fn ir68_phase_sum(x: i32, y: i32) -> i32 {
    let point = Phase::LIVE.between([0, 0], [x, y]);
    point[0].wrapping_add(point[1])
}

#[no_mangle]
pub fn ir68_phase_pair(x: i32, y: i32) -> i32 {
    let a = Phase::LIVE.between([0, 0], [x, y]);
    let b = Phase::LIVE.between([1, 1], [a[1], a[0]]);
    b[0].wrapping_sub(b[1])
}

#[no_mangle]
pub fn ir68_phase_array(x: i32, y: i32) -> [i32; 2] {
    let a = Phase::LIVE.between([1, 1], [x, y]);
    [a[1].wrapping_add(1), a[0].wrapping_sub(1)]
}

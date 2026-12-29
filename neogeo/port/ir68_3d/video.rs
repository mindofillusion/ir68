//! Pilote à descripteurs pour le plan FIX et les chaînes de sprites Neo Geo.
//! # Safety
//! Réserver la RAM 0x102000..0x102210. Appeler avec tools/video.py et ses groupes installés.
use crate::flight::mul;
use core::ptr::write_volatile;
#[inline(always)]
pub unsafe fn word(i: usize, v: i32) {
    write_volatile((0x102000 as *mut u16).add(i), v as u16);
}
#[inline(always)]
pub unsafe fn group(i: usize, x: i32, y: i32, size: i32, h: i32) {
    let addr = i * 3;
    word(addr, (-y << 7) | h);
    word(addr + 1, x << 7);
    word(addr + 2, ((size - 1) << 8) | ((size << 4) - 1));
}
#[inline(always)]
pub unsafe fn label(mut i: usize, t: &[u8], c: i32) {
    for &b in t {
        word(128 + i, b as i32 + c);
        i += 1;
    }
}
#[inline(always)]
pub unsafe fn num(mut i: usize, mut n: i32, c: i32) {
    let h = mul(n, 5243) >> 19;
    n -= mul(h, 100);
    word(128 + i, c + 48 + h);
    i += 1;
    let digit = mul(n, 3277) >> 15;
    n -= mul(digit, 10);
    word(128 + i, c + 48 + digit);
    word(129 + i, c + 48 + n);
}

#[inline(always)]
pub unsafe fn brackets(tx: i32, ty: i32, zoom: i32) {
    let l = (tx - (zoom << 2)) << 7;
    let r = (tx + (zoom << 2) - 16) << 7;
    let v = mul(zoom, 3);
    let up = (-(ty - v) << 7) | 1;
    let dn = (-(ty + v - 16) << 7) | 1;
    word(30, up);
    word(31, up);
    word(32, dn);
    word(33, dn);
    word(34, l);
    word(35, r);
    word(36, l);
    word(37, r);
}

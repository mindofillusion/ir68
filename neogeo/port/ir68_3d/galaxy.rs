//! Partie de la carte galactique de Frontier 1.00r1. Les tables viennent du HUNK de la version fournie.
use core::ptr::write_volatile;
const DATA: &[u8; 17820] = include_bytes!(concat!(env!("SER5DIR"), "/d3/secteurs.bin"));
#[inline(always)]
unsafe fn byte(i: usize) -> u8 {
    *DATA.get_unchecked(i)
}
#[inline(always)]
unsafe fn get(i: usize) -> u16 {
    ((byte(i) as u16) << 8) | byte(i + 1) as u16
}
#[inline(never)]
fn index(x: usize, y: usize) -> usize {
    1306 + ((y >> 6) << 7) + (x >> 6)
}
#[inline(never)]
unsafe fn perturb(r: usize) -> u16 {
    get(1050 + (r & 254))
}
#[inline(never)]
unsafe fn density(x: u16, y: u16) -> u16 {
    if x >= 8192 || y >= 8192 {
        return 0;
    }
    let i = index(x as usize, y as usize);
    let fx = ((x & 63) << 9) as i16;
    let fy = ((y & 63) << 9) as i16;
    let xy = (crate::p(fx, fy) >> 15) as i16;
    let a = byte(i) as i16;
    let b = byte(i + 1) as i16 - a;
    let c = byte(i + 128) as i16 - a;
    let d = byte(i + 129) as i16 - a - b - c;
    let base =
        (((a as i32) << 16) + 2 * (crate::p(b, fx) + crate::p(c, fy) + crate::p(d, xy))) >> 8;
    let r = ((fx as u16).wrapping_add(base as u16) ^ (xy as u16)) >> 4;
    let factor = perturb(r as usize);
    ((base as u32 * factor as u32) >> 16) as u16
}
#[inline(never)]
fn advance(a: &mut u32, b: &mut u32) {
    let sum = b.wrapping_add(*a);
    *a = a.rotate_left(3).wrapping_add(sum);
    *b = sum.rotate_left(5);
}
#[inline(never)]
unsafe fn listed(i: usize, dst: *mut u16) -> u16 {
    let lo = get(954 + 2 * i) as usize;
    let hi = get(956 + 2 * i) as usize;
    let mut k = lo;
    while k < hi {
        let a = 0 + 2 * k;
        write_volatile(dst.add(3 * ((k - lo) >> 1)), get(a));
        write_volatile(dst.add(3 * ((k - lo) >> 1) + 1), get(a + 2));
        write_volatile(dst.add(3 * ((k - lo) >> 1) + 2), get(468 + k));
        k += 2;
    }
    ((hi - lo) >> 1) as u16
}
/// # Safety
/// dst doit contenir au moins 62 enregistrements de trois mots et être aligné. base reçoit le premier index de nom ou 65535.
#[inline(never)]
pub unsafe fn sector(x: u16, y: u16, dst: *mut u16, base: *mut u16) -> u16 {
    write_volatile(base, 65535);
    let mut i = 0usize;
    while i < 47 {
        let j = 766 + 4 * i;
        if get(j) == x && get(j + 2) == y {
            write_volatile(base, get(954 + 2 * i) >> 1);
            return listed(i, dst);
        }
        i += 1;
    }
    let mut n = density(x, y) >> 10;
    if n == 0 {
        return 0;
    }
    if n >= 63 {
        n = 62
    }
    let mut a = ((x as u32) << 16) | y as u32;
    let mut b = a.rotate_left(16);
    advance(&mut a, &mut b);
    advance(&mut a, &mut b);
    advance(&mut a, &mut b);
    let mut j = 0u16;
    while j < n {
        advance(&mut a, &mut b);
        let hi = 0x900 | ((a >> 16) as u16 & 255);
        let w = ((a as i16) >> 1) as u16;
        let lo = (w & 0xff00) | (((w as i8) >> 1) as u8 as u16);
        let v = byte(702 + (b & 31) as usize);
        let u = byte(734 + ((b >> 16) & 31) as usize);
        let at = dst.add(3 * j as usize);
        write_volatile(at, hi);
        write_volatile(at.add(1), lo);
        write_volatile(at.add(2), (v as u16) << 8 | u as u16);
        j += 1;
    }
    n
}

/// Version optimisée pour la cible. Même contrat de sortie que sector.
/// # Safety
/// dst contient 186 mots, base pointe sur un mot distinct, tous alignés.
#[inline(always)]
pub unsafe fn sector_fast(x: u16, y: u16, dst: *mut u16, base: *mut u16) -> u16 {
    #[cfg(target_arch = "m68k")]
    {
        extern "C" {
            fn ir68_sector(xy: u32, dst: *mut u16, base: *mut u16) -> u32;
        }
        ir68_sector(((x as u32) << 16) | y as u32, dst, base) as u16
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        sector(x, y, dst, base)
    }
}

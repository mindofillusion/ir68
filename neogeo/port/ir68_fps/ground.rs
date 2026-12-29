//! UV4. Les deux plans ont des bases indépendantes dans les banques C.
use core::ptr::write_volatile;
use ir68_fps::world::PER_ANGLE;
#[inline(always)]
unsafe fn put(v: u16) {
    write_volatile(0x3c0002 as *mut u16, v);
}
/// # Safety
/// Table et descripteurs UV4 grand-boutistes, 20 colonnes et pas vidéo 1.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn ir68_fps_ground140(
    table: &[u16; PER_ANGLE * 2],
    pose: u32,
    slots: &[u16; 8],
    first: u32,
) {
    let mut col = 0;
    while col < 20 {
        let p = table.as_ptr().add(col * 14);
        write_volatile(0x3c0000 as *mut u16, ((first as u16) + col as u16) << 6);
        macro_rules! read {
            ($n:expr) => {{
                let uv = u16::from_be(p.add(2 * $n).read());
                let b = u16::from_be(p.add(2 * $n + 1).read());
                let x = (uv >> 8).wrapping_add((pose >> 8) as u16);
                let y = uv.wrapping_add(pose as u16);
                if $n == 0 {
                    b | (x & 240) | ((y >> 4) & 15)
                } else {
                    b | ((x & 224) >> 2) | ((y & 224) >> 5)
                }
            }};
        }
        macro_rules! emit {
            ($n:expr,$i:expr) => {{
                put(u16::from_be(slots[$n]).wrapping_add($i));
                put(u16::from_be(slots[$n + 1]));
            }};
        }
        let g = read!(0);
        let top = if (pose >> 24) == 7 {
            ((g & 0x3f00) >> 2) | ((g & 112) >> 1) | (g & 7)
        } else {
            g
        };
        emit!(0, top);
        let f = read!(1);
        emit!(4, f);
        let e = read!(2);
        emit!(4, e);
        let d = read!(3);
        emit!(4, d);
        let c = read!(4);
        emit!(4, c);
        let b = read!(5);
        emit!(4, b);
        let a = read!(6);
        emit!(4, a);
        emit!(6, a);
        emit!(6, b);
        emit!(6, c);
        emit!(6, d);
        emit!(6, e);
        emit!(6, f);
        emit!(2, g);
        col += 1;
    }
}

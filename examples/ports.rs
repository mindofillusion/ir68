#![no_std]
#[repr(C)]
pub struct Rival {
    pub flags: u16,
    pub distance: u16,
    pub lateral: i16,
    pub state: [u16; 3],
}

#[inline(always)]
pub fn project<const N: usize>(
    cars: &[Rival; N],
    origin: u16,
    reach: u16,
    mut enqueue: impl FnMut(u16, i16, u16),
) {
    for car in cars {
        let delta = car.distance.wrapping_sub(origin);
        if delta < reach {
            enqueue(delta, car.lateral, 53);
        }
    }
}

#[no_mangle]
pub extern "C" fn visible(
    cars: &[Rival; 18],
    origin: u16,
    reach: u16,
    offer: extern "C" fn(u16, i16, u16),
) {
    project(cars, origin, reach, |z, x, art| offer(z, x, art));
}

#[allow(dead_code)] mod raster {
//! Register values, in units of one raster line or one M68000 cycle.
#[inline(always)]
pub fn in_window(mode: u16, first: u16, stop: u16) -> bool {
    let line = (mode >> 7).wrapping_sub(248) & 511;
    line >= first && line < stop
}

/// Largest saving that preserves the phase of a busy wait. A two-cycle
/// delay cannot be synthesized from a 4-cycle NOP and a 6-cycle EXG.
pub fn phase_gain(available: u32, period: u32) -> Option<u32> {
    if available & 1 != 0 || period < 4 || period & 1 != 0 {
        return None;
    }
    let gain = available - available % period;
    if available - gain == 2 {
        gain.checked_sub(period)
    } else {
        Some(gain)
    }
}

#[inline(always)]
pub fn glyph<const BASE: u16, const STRIDE: u16>(index: u16) -> u16 {
    BASE.wrapping_add(index.wrapping_mul(STRIDE))
}

#[inline(always)]
pub fn vertical<const TOP: u16, const HEIGHT: u16>(origin: u16) -> u16 {
    (origin.wrapping_add(TOP).wrapping_neg() << 7) | (HEIGHT & 127)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn raster_bits() {
        for mode in 0..=u16::MAX {
            let beam = (mode >> 7) as i32 - 248;
            assert_eq!(in_window(mode, 194, 210), (194..210).contains(&beam));
            assert_eq!(
                vertical::<24, 1>(mode),
                (((512i32 - 24 - mode as i32) * 128) as u16) | 1
            );
        }
    }
    #[test]
    fn schedule() {
        assert_eq!(phase_gain(17620, 26), Some(17602));
        assert_eq!(phase_gain(2, 26), None);
        assert_eq!(phase_gain(28, 26), Some(0));
        assert_eq!(phase_gain(312, 26), Some(312));
        assert_eq!(phase_gain(11, 26), None);
        assert_eq!(phase_gain(12, 0), None);
    }
}

}
#[no_mangle]
pub extern "C" fn dial_y(origin: u16) -> u16 {
    raster::vertical::<24, 1>(origin)
}
#[no_mangle]
pub extern "C" fn dial_art(rest: u16) -> u16 {
    raster::glyph::<1729, 3>(rest)
}
#[no_mangle]
pub extern "C" fn list_window(mode: u16) -> bool {
    raster::in_window(mode, 194, 210)
}
#[no_mangle]
pub extern "C" fn dial_window(mode: u16) -> bool {
    raster::in_window(mode, 236, 249)
}
#[no_mangle]
pub extern "C" fn reserve_window(mode: u16) -> bool {
    raster::in_window(mode, 194, 198)
}
#[no_mangle]
pub extern "C" fn congested_window(mode: u16) -> bool {
    raster::in_window(mode, 198, 220)
}
#[no_mangle]
pub extern "C" fn hold_window(mode: u16) -> bool {
    raster::in_window(mode, 242, 264)
}

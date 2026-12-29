//! Amplitude d'un axe de 8 bits au-delà d'une zone morte symétrique.
//! La droite et la gauche sont calibrées séparément. 256 correspond à la butée.
const fn gains() -> [i16; 256] {
    let mut t = [0; 256];
    let mut n = 3;
    while n < 256 {
        t[n] = ((65536 + n / 2) / n) as i16;
        n += 1;
    }
    t
}
const GAIN: &[i16; 256] = &gains();

#[inline(always)]
fn product(x: i32, y: i32) -> i32 {
    #[cfg(target_arch = "m68k")]
    unsafe {
        extern "C" {
            fn ir68_mul16(x: i32, y: i32) -> i32;
        }
        ir68_mul16(x, y)
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        x * y
    }
}
/// Fonction monotone sans division sur le chemin de lecture.
/// Une demi-course entièrement dans la zone morte reste inactive.
#[inline(always)]
pub fn magnitude(raw: u8, center: u8, dead: u8) -> i32 {
    let x = raw as i32;
    let c = center as i32;
    let d = dead as i32;
    let (a, n) = if x < c {
        (c - x - d, c - d)
    } else {
        (x - c - d, 255 - c - d)
    };
    if a <= 0 {
        return 0;
    }
    if a >= n {
        return 256;
    }
    if n == 2 {
        return 128;
    }
    let g = GAIN[(n & 255) as usize] as i32;
    let q = (product(a, g) + 128) >> 8;
    if q > 255 {
        255
    } else {
        q
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn calibration_complete() {
        for center in 0..=255u8 {
            for dead in 0..=63u8 {
                let mut prev = 256;
                for x in 0..=255u8 {
                    let v = magnitude(x, center, dead);
                    let a = (x as i32 - center as i32).abs() - dead as i32;
                    let n = (if x < center { center } else { 255 - center }) as i32 - dead as i32;
                    let exact = if a <= 0 { 0 } else { (a * 256 + n / 2) / n };
                    assert!((0..=256).contains(&v) && (v - exact).abs() <= 1);
                    assert!(if x <= center { v <= prev } else { v >= prev });
                    if a <= 0 {
                        assert_eq!(v, 0)
                    }
                    if a > 0 && a == n {
                        assert_eq!(v, 256)
                    }
                    prev = v;
                }
            }
        }
    }
}

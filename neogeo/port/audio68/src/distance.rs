//! Atténuation radiale en coordonnées Q8. Le calcul à la compilation prépare
//! les rayons en unités 1/1024, le 68000 ne compare que des distances au carré.
#[derive(Clone, Copy)]
pub struct Curve<const N: usize> {
    bounds: [u32; N],
}

impl<const N: usize> Curve<N> {
    /// La référence vaut 63 - floor(64 * distance / range).
    /// Les seuils de volume sont strictement décroissants, entre 63 et 1.
    /// La coupure est exclusive. Le premier palier porte le numéro zéro.
    pub const fn linear63(range: u16, cutoff: u16, minimum: [u8; N]) -> Self {
        assert!(N > 0 && N < 256 && range > 0 && cutoff <= range);
        let mut bounds = [0; N];
        let mut prev = 64;
        let mut i = 0;
        while i < N {
            let v = minimum[i];
            assert!(v > 0 && v < prev);
            let d = ((64 - v) as u32 * range as u32 + 63) / 64;
            let cap = if d < cutoff as u32 { d } else { cutoff as u32 };
            bounds[i] = cap * cap;
            prev = v;
            i += 1;
        }
        Self { bounds }
    }

    /// Renvoie N en cas de silence. Une case vaut 256 dans chaque axe.
    /// Les écarts dépassant 16383 unités Q8 sont au-delà de la portée maximale.
    #[inline(always)]
    pub fn band(&self, listener: (u16, u16), source: (u16, u16)) -> u8 {
        let dx = source.0.abs_diff(listener.0);
        let dy = source.1.abs_diff(listener.1);
        if dx > 16383 || dy > 16383 { return N as u8; }
        let sq = dx as u32 * dx as u32 + dy as u32 * dy as u32;
        if sq > u32::MAX / 16 { return N as u8; }
        let distance2 = sq << 4;
        let mut i = 0;
        while i < N {
            if distance2 < self.bounds[i] { break; }
            i += 1;
        }
        i as u8
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn original_distance() {
        let levels = [54, 39, 27, 18, 10, 1];
        for r in [7000, 8000, 10000] {
            let c = Curve::linear63(r, r - 10, levels);
            for x in 0..=2600u16 {
                for y in [0u16, 1, 38, 72, 141, 384, 512, 2047, 2500] {
                    let dist = ((x as u32 * x as u32 + y as u32 * y as u32)*16).isqrt();
                    let v = if dist >= r as u32 - 10 { 0 } else { 63 - dist * 64 / r as u32 };
                    let band = levels.iter().position(|&n| v >= n as u32).unwrap_or(6);
                    assert_eq!(c.band((0,y), (x,0)), band as u8);
                    assert_eq!(c.band((x,0), (0,y)), band as u8);
                }
            }
        }
    }
    #[test]
    fn extremes() {
        let c = Curve::linear63(65535,65535,[1]);
        assert_eq!(c.band((65535,65535),(65535,65535)),0);
        assert_eq!(c.band((0,0),(65535,0)),1);
        assert_eq!(c.band((0,0),(16383,16383)),1);
        assert_eq!(c.band((0,0),(16127,0)),0);
        let cut = Curve::linear63(6400, 256, [63,1]);
        assert_eq!(cut.band((0,0),(63,0)),1);
        assert_eq!(cut.band((0,0),(64,0)),2);
    }
    #[test]
    #[should_panic]
    fn bad_order() {
        let _ = Curve::linear63(10000,9990,[3,4]);
    }
}

/// Niveau ADPCM-A le plus proche du rapport demandé. Le volume commun du
/// YM2610 est au maximum. Le silence doit être traité en amont de la file.
pub const fn level63(full: u8, target: u8) -> u8 {
    assert!(full <= 31 && target > 0 && target <= 63);
    const fn amplitude(level:u8)->u16 { ((level & 7) as u16 + 8) << (level >> 3) }
    let wanted = amplitude(full) * target as u16;
    let mut best = 0;
    let mut error = u16::MAX;
    let mut i = 0;
    while i <= full {
        let diff = (amplitude(i)*63).abs_diff(wanted);
        if diff < error { best = i; error = diff; }
        i += 1;
    }
    best
}
#[test]
fn monotone_gain() {
    for base in 0..=31 {
        assert_eq!(level63(base,63),base);
        for n in 2..=63 {
            assert!(level63(base,n-1)<=level63(base,n));
        }
    }
}

//! Réduction des déterminants d'une arête pour les divisions 68000.

/// Décalage minimal qui fait tenir un majorant non signé dans un mot.
pub const fn shift16(bound: u32) -> u32 {
    16u32.saturating_sub(bound.leading_zeros())
}

/// Calcule un décalage commun exact pour tous les produits vectoriels
/// dx*y - dy*x de cette arête, dans la limite absolue `bound`.
/// Un échec impose de traiter chaque rayon avec sa précision propre.
pub const fn exact_shift(dx: i16, dy: i16, bound: u32) -> Option<u32> {
    let n = shift16(bound);
    let mask = (1u32 << n) - 1;
    if ((dx as u32 | dy as u32) & mask) == 0 {
        Some(n)
    } else {
        None
    }
}

/// Pour un déterminant de 24 bits, indexer par les huit bits de poids fort.
/// Pour réduire simultanément deux opérandes, indexer par leur OU binaire.
pub const fn shifts24() -> [u8; 256] {
    let mut out = [0; 256];
    let mut k = 0;
    while k < 256 {
        out[k] = shift16((k as u32) << 16) as u8;
        k += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thresholds() {
        for k in 0..16 {
            let b = 65536u32 << k;
            assert_eq!(shift16(b - 1), k);
            assert_eq!(shift16(b), k + 1);
        }
        assert_eq!(shift16(0), 0);
        assert_eq!(shift16(u32::MAX), 16);
        let t = shifts24();
        for (i, &v) in t.iter().enumerate() {
            assert_eq!(v as u32, shift16((i as u32) << 16 | 65535));
        }
    }

    #[test]
    fn guarantee() {
        assert_eq!(exact_shift(7, -9, 65535), Some(0));
        assert_eq!(exact_shift(128, -32, 0x1fffff), Some(5));
        assert_eq!(exact_shift(128, -32, 0x200000), None);
        assert_eq!(exact_shift(i16::MIN, 0, u32::MAX), None);
        for dx in [-128i16, -24, 0, 40, 112] {
            for dy in [-96i16, -16, 8, 24] {
                let bound = 2047 * (dx.unsigned_abs() as u32 + dy.unsigned_abs() as u32);
                if let Some(k) = exact_shift(dx, dy, bound) {
                    for x in -2047i32..=2047 {
                        let cross = (dx as i32 * 2047 - dy as i32 * x).unsigned_abs();
                        assert_eq!((cross >> k) << k, cross);
                        assert!(cross >> k <= 65535);
                    }
                }
            }
        }
    }
}

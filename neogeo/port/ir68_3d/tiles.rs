//! Conversion des plans indexés hors ligne. Les pixels sont rangés ligne par ligne.
//! Index 0 transparent. Toute couleur hors des seize entrées provoque un refus.
pub fn sprite(pixels: &[u8; 256]) -> Option<[u8; 128]> {
    let mut out = [0u8; 128];
    for (i, &c) in pixels.iter().enumerate() {
        if c >= 16 {
            return None;
        }
        let x = i & 15;
        let y = i >> 4;
        let base = if x < 8 { 64 } else { 0 } + y * 4;
        for (plane, k) in [0, 2, 1, 3].iter().enumerate() {
            out[base + k] |= ((c >> plane) & 1) << (x & 7);
        }
    }
    Some(out)
}
pub fn fix(pixels: &[u8; 64]) -> Option<[u8; 32]> {
    let mut out = [0u8; 32];
    for (i, &c) in pixels.iter().enumerate() {
        if c >= 16 {
            return None;
        }
        let x = i & 7;
        out[[16, 24, 0, 8][x >> 1] + (i >> 3)] |= c << ((x & 1) * 4);
    }
    Some(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn planes() {
        let mut p = [0; 256];
        p[0] = 1;
        p[1] = 2;
        p[8] = 4;
        p[255] = 8;
        let r = sprite(&p).unwrap();
        assert_eq!([r[64], r[66], r[1], r[63]], [1, 2, 1, 128]);
    }
    #[test]
    fn halfbytes() {
        let mut p = [0; 64];
        p[0] = 1;
        p[1] = 10;
        p[63] = 14;
        let r = fix(&p).unwrap();
        assert_eq!(r[16], 0xa1);
        assert_eq!(r[15], 0xe0);
    }
    #[test]
    fn invalid() {
        assert!(sprite(&[16; 256]).is_none());
        assert!(fix(&[255; 64]).is_none());
    }
}

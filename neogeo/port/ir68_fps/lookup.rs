//! Tables ROM pour les sprites projetés et les masques de visibilité.
/// Le générateur d'images et la cartouche emploient le même ordre de tailles.
pub const SIZES: [usize; 15] = [8, 12, 16, 20, 24, 28, 32, 40, 48, 56, 64, 80, 96, 112, 128];

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub struct Frame {
    pub offset: u16,
    pub pixels: u8,
    pub tiles: u8,
}

/// Variantes carrées jointives. En cas d'égalité, prendre la plus grande.
pub const fn atlas<const N: usize>(sizes: &[usize]) -> [Frame; N] {
    assert!(!sizes.is_empty());
    let mut out = [Frame {
        offset: 0,
        pixels: 0,
        tiles: 0,
    }; N];
    let mut start = 0;
    let mut offset = 0;
    let mut i = 0;
    while i < sizes.len() {
        let w = sizes[i];
        assert!(w > 0 && w <= 255 && offset <= 65535);
        let side = (w + 15) / 16;
        let mut stop = N;
        if i + 1 < sizes.len() {
            assert!(sizes[i + 1] > w && sizes[i + 1] <= 255);
            let cut = (w + sizes[i + 1] + 1) / 2;
            if cut < stop {
                stop = cut;
            }
        }
        while start < stop {
            out[start] = Frame {
                offset: offset as u16,
                pixels: w as u8,
                tiles: side as u8,
            };
            start += 1;
        }
        offset += side * side;
        i += 1;
    }
    out
}

/// Case horizontale pour chaque pixel de l'écran. Calcul uniquement à la compilation.
pub const fn bands<const W: usize>(count: usize) -> [u8; W] {
    assert!(W > 0 && W <= 65535 && count > 0 && count <= 256);
    let mut table = [0; W];
    let mut i = 0;
    while i < W {
        table[i] = (i * count / W) as u8;
        i += 1;
    }
    table
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_atlas() {
        let a = atlas::<129>(&SIZES);
        for size in 0..=512usize {
            let frame = a[size.min(128)];
            let w = *SIZES
                .iter()
                .rev()
                .min_by_key(|v| size.abs_diff(**v))
                .unwrap();
            let offset: usize = SIZES
                .iter()
                .take_while(|&&v| v < w)
                .map(|v| ((v + 15) / 16).pow(2))
                .sum();
            assert_eq!(
                frame,
                Frame {
                    offset: offset as u16,
                    pixels: w as u8,
                    tiles: ((w + 15) / 16) as u8
                }
            );
        }
        assert_eq!(atlas::<15>(&[9, 12])[10].pixels, 9);
        assert_eq!(atlas::<15>(&[9, 12])[11].pixels, 12);
    }
    #[test]
    fn bands_for_game() {
        for (x, b) in bands::<320>(64).iter().enumerate() {
            assert_eq!(*b as usize, (x * 6554) >> 15);
        }
    }
}

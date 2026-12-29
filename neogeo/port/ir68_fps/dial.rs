//! Instruments sur la couche FIX. Le générateur prépare les aiguilles hors ligne.
//! Le jeu n'écrit que les colonnes d'une orientation qui vient de changer.
#[derive(Clone, Copy, Debug)]
pub struct Dial {
    start: u16,
    count: u16,
    width: u16,
    height: u16,
}
impl Dial {
    /// Le nombre d'images est une puissance de deux sur un tour de 256 unités.
    pub const fn new(start: u16, count: u16, width: u16, height: u16) -> Self {
        assert!(count.is_power_of_two() && count <= 256);
        assert!(width > 0 && width <= 40 && height > 0 && height <= 28);
        assert!(start as u32 + count as u32 * width as u32 * height as u32 <= 4096);
        Self {
            start,
            count,
            width,
            height,
        }
    }
    /// Première tuile FIX du cadran pour la position angulaire la plus proche.
    #[inline(always)]
    pub const fn tile(self, angle: u16) -> u16 {
        let units = 256 / self.count;
        let n = (angle.wrapping_add(units / 2) & 255) / units;
        self.start + n * self.width * self.height
    }
    pub const fn end(self) -> u16 {
        self.start + self.count * self.width * self.height
    }
}
/// Aiguille sans antialiasage dans une image de palette. Les deux extrémités
/// sont incluses. Une erreur de dimensions ne modifie aucun pixel.
pub fn needle(pixels: &mut [u8], width: usize, base: (u8, u8), tip: (u8, u8), ink: u8) -> bool {
    if width == 0
        || pixels.len() % width != 0
        || base.0.max(tip.0) as usize >= width
        || base.1.max(tip.1) as usize >= pixels.len() / width
    {
        return false;
    }
    let (mut x, mut y) = (base.0 as i16, base.1 as i16);
    let (u, v) = (tip.0 as i16, tip.1 as i16);
    let (dx, dy) = ((u - x).abs(), -(v - y).abs());
    let mut error = dx + dy;
    loop {
        pixels[y as usize * width + x as usize] = ink;
        if x == u && y == v {
            break;
        }
        let twice = 2 * error;
        if twice >= dy {
            error += dy;
            x += if x < u { 1 } else { -1 };
        }
        if twice <= dx {
            error += dx;
            y += if y < v { 1 } else { -1 };
        }
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn index() {
        let d = Dial::new(256, 64, 4, 4);
        for a in 0..=u16::MAX {
            let i = ((a as usize + 2) / 4) % 64;
            assert_eq!(d.tile(a), 256 + 16 * i as u16);
        }
        assert_eq!(d.end(), 1280);
    }
    #[test]
    #[should_panic]
    fn no_overlap() {
        let _ = Dial::new(4000, 16, 4, 4);
    }
    #[test]
    fn eight_octants() {
        for y in 0..27u8 {
            for x in 0..32u8 {
                let mut a = [0u8; 32 * 27];
                assert!(needle(&mut a, 32, (16, 13), (x, y), 1));
                assert_eq!(a[16 + 13 * 32], 1);
                assert_eq!(a[x as usize + y as usize * 32], 1);
                assert_eq!(
                    a.iter().filter(|v| **v == 1).count(),
                    1 + x.abs_diff(16).max(y.abs_diff(13)) as usize
                );
            }
        }
    }
    #[test]
    fn no_write_on_invalid() {
        let mut a = [0; 27 * 32];
        for w in [0, 31, 32] {
            assert!(!needle(&mut a, w, (16, 13), (30, 27), 1));
        }
        assert!(a.iter().all(|v| *v == 0));
    }
}

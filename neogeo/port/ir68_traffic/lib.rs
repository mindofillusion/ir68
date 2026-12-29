#![no_std]
//! Convois périodiques et implantation de décors sur une voie en perspective.
//! La simulation utilise des unités de monde. Le temps est compté en ticks.

/// Distance devant la caméra, modulo 1024. Une vitesse négative arrive de face.
/// La période divise 65536, donc les compteurs u16 peuvent reboucler.
#[inline(always)]
pub fn gap(camera: u16, tick: u16, origin: u16, speed: i16) -> u16 {
    origin
        .wrapping_add(tick.wrapping_mul(speed as u16))
        .wrapping_sub(camera)
        & 1023
}

/// Indice de détail pour 16 tailles croissantes. Pas de division à l'exécution.
#[inline(always)]
pub fn detail(z: u16) -> u16 {
    const fn table() -> [u8; 256] {
        let mut a = [0; 256];
        let mut i = 0;
        while i < 256 {
            let z = 4 * i + 2;
            let size = (1120 + z / 2) / z;
            a[i] = if size > 16 {
                15
            } else if size > 0 {
                (size - 1) as u8
            } else {
                0
            };
            i += 1;
        }
        a
    }
    const D: [u8; 256] = table();
    D[((z >> 2).min(255)) as usize] as u16
}

/// Plan vertical perpendiculaire à une route. Origine au milieu de la chaussée.
/// Les deux premières composantes sont les coordonnées de l'axe en Q9.
/// La profondeur et la hauteur du sol sont en unités entières.
#[derive(Clone, Copy)]
pub struct CrossSection {
    pub axis: [i32; 2],
    pub floor: i16,
    pub z: u16,
}
impl CrossSection {
    /// Point caméra Q9 à une distance latérale signée, hauteur positive vers le haut.
    pub fn point(self, lateral: i16, height: i16) -> [i32; 3] {
        [
            self.axis[0] + 512 * i32::from(lateral),
            self.axis[1] + 512 * (i32::from(height) - i32::from(self.floor)),
            i32::from(self.z) * 512,
        ]
    }
}
/// True si un volume borné en profondeur intersecte la zone rendue.
/// Renvoie les deux profondeurs visibles, sans projeter derrière la caméra.
pub fn clip(camera: u16, front: u16, length: u16, near: u16, far: u16) -> Option<(u16, u16)> {
    let start = i32::from(front) - i32::from(camera);
    let a = start.max(i32::from(near));
    let b = (start + i32::from(length)).min(i32::from(far));
    if near > 0 && a < b {
        Some((a as u16, b as u16))
    } else {
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrap() {
        for t in 0u16..=65535 {
            for s in [-5i16, 4] {
                let x = gap(t, t, 321, s);
                let next = gap(t.wrapping_add(1), t.wrapping_add(1), 321, s);
                assert_eq!(next, (x as i16 + s - 1).rem_euclid(1024) as u16);
            }
        }
    }
    #[test]
    fn spacing() {
        for i in 0..1024 {
            assert_eq!(gap(i, 35, 576, 4), gap(i, 35, 64, 4) ^ 512);
        }
    }
    #[test]
    fn sizes() {
        assert_eq!(detail(0), 15);
        for z in 1..=65535 {
            assert!(detail(z) <= detail(z - 1));
        }
        assert_eq!(detail(1023), 0);
    }
    #[test]
    fn depth() {
        assert_eq!(clip(900, 920, 60, 24, 128), Some((24, 80)));
        assert_eq!(clip(952, 920, 60, 24, 128), Some((24, 28)));
        assert_eq!(clip(956, 920, 60, 24, 128), None);
        assert_eq!(clip(900, 920, 60, 0, 128), None);
        assert_eq!(clip(65000, 65535, 65535, 24, 1000), Some((535, 1000)));
    }
    #[test]
    fn foot() {
        let section = CrossSection {
            axis: [0, 5120],
            floor: 29,
            z: 96,
        };
        assert_eq!(section.point(34, 0), [34 * 512, -19 * 512, 96 * 512]);
    }
}

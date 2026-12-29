#![no_std]
//! Course sur un tube. Axe Y vers le haut, Z vers l'avant. Les angles
//! sont en tours/64 depuis le sol, positifs vers la droite. Coordonnées Q9.
//! Une unité de monde vaut 0,5 m. Le décor et les objets partagent la courbe.
const SIN: [i16; 64] = [
    0, 25, 50, 74, 98, 121, 142, 162, 181, 198, 213, 226, 237, 245, 251, 255, 256, 255, 251, 245,
    237, 226, 213, 198, 181, 162, 142, 121, 98, 74, 50, 25, 0, -25, -50, -74, -98, -121, -142,
    -162, -181, -198, -213, -226, -237, -245, -251, -255, -256, -255, -251, -245, -237, -226, -213,
    -198, -181, -162, -142, -121, -98, -74, -50, -25,
];
#[inline(always)]
pub fn sin(a: i16) -> i16 {
    SIN[(a & 63) as usize]
}
/// Bascule continue vers la route plane. 0 = tube, 16 = terrain découvert.
#[inline(always)]
pub fn opening(p: u16) -> i16 {
    let n = (p & 255) as i16;
    if n < 164 {
        0
    } else if n < 180 {
        n - 164
    } else if n < 228 {
        16
    } else if n < 244 {
        244 - n
    } else {
        0
    }
}
/// Paramètres de la section en 1/128. Utiliser avec des angles de -16 à 16.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub yaw: i16,
    pub pitch: i16,
    pub flat: i16,
    pub section: u16,
}
impl View {
    #[inline(always)]
    pub fn at(p: u16) -> Self {
        let t = p as i16;
        let f = opening(p);
        let y = sin(t >> 1) + (sin((t >> 2) - 6) >> 1);
        let h = sin((t >> 1) - 9);
        let mut yaw = ((y >> 2) * (16 - f)) >> 4;
        let mut pitch = ((h >> 3) * (16 - f)) >> 4;
        let k = p & 255;
        if k >= 128 && k < 180 {
            yaw = if k < 144 {
                (144 - k) as i16 * 2
            } else if k < 156 {
                (k - 144) as i16 * 6
            } else {
                (180 - k) as i16 * 3
            };
            pitch = if k < 144 {
                (144 - k) as i16
            } else if k < 156 {
                -((k - 144) as i16 >> 1)
            } else {
                -((180 - k) as i16 >> 2)
            };
        }
        if p & 256 != 0 {
            yaw = -yaw;
        }
        Self {
            yaw,
            pitch,
            flat: f,
            section: k,
        }
    }
    /// Décalage de l'axe en Q9. Le rayon de courbure se stabilise au loin.
    #[inline(always)]
    pub fn axis(self, z: u16) -> [i32; 2] {
        let k = CURVE[(z.min(2047)) as usize] as i32;
        let mut h = 5120;
        if self.section >= 128 && self.section < 180 {
            let u = self.section;
            let f = if u < 144 {
                u - 128
            } else if u < 160 {
                160 - u
            } else {
                0
            };
            h += CREST[z.min(2047) as usize] as i32 * f as i32;
        }
        [self.yaw as i32 * k, h + self.pitch as i32 * k]
    }
    /// Centre d'un mobile, à distance radiale r (0..46), profondeur 32..2047.
    #[inline(always)]
    pub fn point(self, a: i16, z: u16, r: i16) -> [i32; 3] {
        let [cx, cy] = self.axis(z);
        let dx = sin(a) * 2;
        let dy = sin(a + 16) * 2;
        let x = dx * r;
        let y = dy * r;
        let fy = (r - 8) * 512;
        let v = y.min(fy);
        let screen_y = v + (((fy as i32 - v as i32) * self.flat as i32 >> 4) as i16);
        [cx + x as i32, cy - screen_y as i32, (z as i32) << 9]
    }
}
const fn curve() -> [i16; 2048] {
    let mut c = [0; 2048];
    let mut i = 96;
    while i < 2048 {
        c[i] = (4 * (i - 96) * (i - 96) / i) as i16;
        i += 1;
    }
    c
}
const fn crest() -> [i16; 2048] {
    let mut a = [0; 2048];
    let mut i = 96;
    while i < 2048 {
        a[i] = if i < 208 {
            ((i - 96) * 5) as i16
        } else if i < 660 {
            560 - (i as i16 - 208) * 2
        } else {
            -344
        };
        i += 1;
    }
    a
}
const CREST: [i16; 2048] = crest();
/// Le véhicule reste horizontal sur le méplat central du tube.
#[inline(always)]
pub fn roll(a: i16, flat: i16) -> i16 {
    const R: [i8; 33] = [
        -16, -16, -15, -14, -12, -11, -9, -8, -6, -5, -3, -1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 3, 5,
        6, 8, 9, 11, 12, 14, 15, 16, 16,
    ];
    (R[((a + 16) & 63).min(32) as usize] as i16 * (16 - flat)) >> 4
}
const CURVE: [i16; 2048] = curve();
/// Niveau de détail 1..12 d'un objet dont le diamètre vaut 12 unités.
#[inline(always)]
pub fn scale(z: u16) -> u16 {
    const fn sizes() -> [u8; 128] {
        let mut a = [12; 128];
        let mut i = 11;
        while i < 128 {
            a[i] = (1152 / (i * 8 + 4)) as u8;
            i += 1;
        }
        a
    }
    const S: [u8; 128] = sizes();
    S[((z >> 3).min(127)) as usize] as u16
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wall() {
        let v = View::at(0);
        assert_eq!(v.point(-16, 96, 36), [-18432, 5120, 49152]);
        assert_eq!(v.point(16, 96, 36)[0], 18432);
    }
    #[test]
    fn plane() {
        let v = View::at(192);
        for a in -16..=16 {
            assert_eq!(v.point(a, 84, 46)[1], -28 * 512);
        }
    }
    #[test]
    fn join() {
        for i in 0..512 {
            assert!((opening(i) - opening(i + 1)).abs() <= 1);
            for a in -16..=16 {
                for z in [73, 96, 200, 600, 840] {
                    let [x, y, d] = View::at(i).point(a, z, 42);
                    assert!(x.abs() < d && y.abs() < d);
                }
            }
        }
    }
    #[test]
    fn lod() {
        for i in 1..2047 {
            assert!(scale(i) >= scale(i + 1) && scale(i + 1) > 0);
        }
    }
}

/// Convoi roulant. Les positions et les collisions utilisent la même distance relative.
#[inline(always)]
pub fn traffic(d: u32) -> u32 {
    let p = d & 262143;
    if p < 147456 || p >= 196608 {
        return d;
    }
    if p < 163840 {
        return d - (p - 147456) + ((p - 147456) >> 3);
    }
    if p < 178176 {
        return d - 14336;
    }
    if p < 192512 {
        return d - (192512 - p);
    }
    d
}

#[test]
fn continuous_traffic() {
    for d in 1..524289 {
        let a = traffic(d - 1);
        let b = traffic(d);
        assert!(b >= a && b - a <= 2 && b <= d);
    }
}
#[test]
fn mirror() {
    for p in 0..256 {
        let a = View::at(p);
        let b = View::at(p + 256);
        assert_eq!(a.yaw, -b.yaw);
        assert_eq!(a.pitch, b.pitch);
        for k in -16..=16 {
            assert_eq!(roll(k, 0), -roll(-k, 0));
        }
    }
}

//! Approche en coordonnées cartésiennes Q8. Pas fixe, une unité de distance = un mètre.
//! La vitesse est exprimée en 1/256 de mètre par pas. Pas de flottants côté console.
use crate::flight::{bound, mul};
pub const AIR: i32 = 0;
pub const LANDED: i32 = 1;
pub const GEAR: i32 = 2;
pub const OUTSIDE: i32 = 3;
pub const HARD: i32 = 4;
#[derive(Clone, Copy, Debug)]
pub struct Vehicle {
    pub x: i32,
    pub h: i32,
    pub distance: i32,
    pub vx: i32,
    pub vy: i32,
    pub speed: i32,
    pub gear: i32,
    pub deploy: i32,
    pub auto: i32,
    pub result: i32,
}
#[inline(always)]
fn step(v: i32, target: i32, d: i32) -> i32 {
    v + bound(target - v, -d, d)
}
#[inline(always)]
fn stick(keys: i32, positive: i32, negative: i32, limit: i32) -> i32 {
    if keys & positive != 0 {
        limit
    } else if keys & negative != 0 {
        -limit
    } else {
        0
    }
}
impl Vehicle {
    pub const fn start() -> Self {
        Self {
            x: -2304,
            h: 5120,
            distance: 46080,
            vx: 0,
            vy: 0,
            speed: 44,
            gear: 0,
            deploy: 0,
            auto: 1,
            result: AIR,
        }
    }
    #[inline(always)]
    pub fn contact(&self) -> i32 {
        if self.h > 0 {
            return AIR;
        }
        if self.gear != 32 {
            return GEAR;
        }
        if self.x < -1024 || self.x > 1024 || self.distance < -1280 || self.distance > 1280 {
            return OUTSIDE;
        }
        if self.vy < -9 || self.speed > 16 || self.speed < -16 || self.vx > 8 || self.vx < -8 {
            return HARD;
        }
        LANDED
    }
    /// A et B agissent sur la poussée. La manette agit sur les axes X et Y.
    /// Une intervention directe reprend la main. D réengage le guidage.
    #[inline(always)]
    pub fn tick(&mut self, keys: i32, edges: i32) {
        self.tick_scaled(keys, edges, 256, 256);
    }
    /// Entrées proportionnelles. Les commandes discrètes correspondent à 256.
    #[inline(always)]
    pub fn tick_scaled(&mut self, keys: i32, edges: i32, horizontal: i32, vertical: i32) {
        if self.result != AIR {
            return;
        }
        if edges & 128 != 0 {
            self.auto ^= 1;
        }
        if keys & 63 != 0 || edges & 64 != 0 {
            self.auto = 0;
        }
        if edges & 64 != 0 {
            self.deploy ^= 32;
        }
        if self.auto != 0 {
            let thrust = bound(self.distance >> 5, -26, 56);
            self.speed = step(self.speed, thrust, 2);
            self.vx = step(self.vx, bound((32 - self.x) >> 6, -10, 10), 1);
            let aim = if self.distance < 1280 {
                -256
            } else {
                bound((self.distance >> 3) - 512, 400, 5120)
            };
            self.vy = step(self.vy, bound((aim - self.h) >> 4, -8, 8), 1);
            if self.distance < 15872 {
                self.deploy = 32;
            }
        } else {
            self.vx = step(
                self.vx,
                stick(keys, 8, 4, crate::flight::speed_limit(horizontal, 22)),
                1,
            );
            self.vy = step(
                self.vy,
                stick(keys, 1, 2, crate::flight::speed_limit(vertical, 18)),
                1,
            );
            self.speed = bound(self.speed + stick(keys, 16, 32, 1), -44, 88);
        }
        self.gear = step(self.gear, self.deploy, 1);
        self.x = bound(self.x + self.vx, -3072, 3072);
        self.h = bound(self.h + self.vy, 0, 6144);
        self.distance = bound(self.distance - self.speed, -1536, 58368);
        self.result = self.contact();
    }
}
/// Projection d'un point dans la base de caméra. Z positif, axe Y vers le bas.
/// Pour la caméra de poursuite, focale de 160 pixels et profondeur de 24 à 511 m.
#[derive(Clone, Copy)]
pub struct Lens {
    pub scale: i32,
}
const fn factors() -> [i16; 4096] {
    let mut t = [0; 4096];
    let mut k = 192;
    while k < 4096 {
        t[k] = ((327680 + k / 2) / k) as i16;
        k += 1;
    }
    t
}
pub(crate) const FOCAL: &[i16; 4096] = &factors();
impl Lens {
    /// Profondeur en huitièmes de mètre, bornée à 24..511,875 m.
    #[inline(always)]
    pub fn at8(z: i32) -> Self {
        let i = bound(z, 192, 4095) as usize;
        Self {
            scale: FOCAL[i & 4095] as i32,
        }
    }
    #[inline(always)]
    pub fn px8(self, q: i32) -> i32 {
        (mul(q, self.scale) + 1024) >> 11
    }

    #[inline(always)]
    pub fn at(z: i32) -> Self {
        Self::at8(bound(z, 24, 511) << 3)
    }

    #[inline(always)]
    pub fn pixels(self, offset: i32) -> i32 {
        (mul(offset, self.scale) + 128) >> 8
    }
    #[inline(always)]
    pub fn size(self) -> i32 {
        bound((self.scale + 32) >> 6, 1, 16)
    }
}
/// Index du profil en C-ROM. La pente Q8 est quantifiée au 1/64.
#[inline(always)]
pub fn strip(dx: i32, dy: i32) -> i32 {
    // La table couvre dx = -64..63 et dy = 32..95. Saturer le dernier
    // profil car -64/32 peut donner une pente de module 512.
    let x = bound(dx, -64, 63);
    let y = bound(dy, 32, 95);
    let s = unsafe { crate::edge::edge_inner(x, y) };
    8192 + (bound((s.abs() + 2) >> 2, 0, 127) << 7)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe() {
        let mut p = Vehicle::start();
        for _ in 0..1400 {
            p.tick(0, 0);
        }
        assert_eq!(p.result, LANDED, "{:?}", p);
    }
    #[test]
    fn faults() {
        let mut p = Vehicle::start();
        p.h = 0;
        assert_eq!(p.contact(), GEAR);
        p.gear = 32;
        assert_eq!(p.contact(), OUTSIDE);
        p.x = 0;
        p.distance = 0;
        assert_eq!(p.contact(), HARD);
        p.speed = 0;
        p.vy = -9;
        assert_eq!(p.contact(), LANDED);
        p.vy = -10;
        assert_eq!(p.contact(), HARD);
    }
    #[test]
    fn projection() {
        for z in 24..=511 {
            for x in -72..=72 {
                let e = (Lens::at(z).pixels(x) * z - 160 * x).abs();
                assert!(e <= z);
            }
        }
    }
    #[test]
    fn subpixels() {
        for z in 192..4096 {
            for x in [-384, -27, 0, 50, 336] {
                let e = (Lens::at8(z).px8(x) * z - 160 * x).abs();
                assert!(e <= z);
            }
        }
    }
    #[test]
    fn recover() {
        for h in [1, 32, 5120, 6144] {
            for d in [-1536, 0, 26000, 58368] {
                let mut p = Vehicle::start();
                p.h = h;
                p.distance = d;
                for _ in 0..1800 {
                    p.tick(0, 0);
                }
                if h == 6144 && d > 0 {
                    assert_eq!(p.result, LANDED);
                }
                assert_ne!(p.result, 0);
            }
        }
    }
}

#[test]
fn profils_valides() {
    for dx in -100..=100_i32 {
        for dy in 0..=120_i32 {
            let s = (dx.clamp(-64, 63) * 256 / dy.clamp(32, 95)).abs();
            let id = strip(dx, dy);
            assert_eq!(id, 8192 + 128 * ((s + 2) / 4).min(127));
            assert!(id >= 8192 && id + 79 < 24576);
        }
    }
}

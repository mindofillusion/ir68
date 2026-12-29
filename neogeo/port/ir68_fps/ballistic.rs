//! Projectiles Q8 à direction fixe. Aucune allocation et aucune conversion en pixels.
use crate::{distance, index, open, Map};

/// Vecteur arrondi vers zéro. Le pas est borné par axe, les deux points sont
/// dans la grille. Les coordonnées identiques produisent (0,0).
#[inline(always)]
pub fn velocity(from: (u16, u16), to: (u16, u16), fast: bool) -> (i16, i16) {
    if from.0 >= 16384 || from.1 >= 16384 || to.0 >= 16384 || to.1 >= 16384 {
        return (0, 0);
    }
    let d = distance(from, to);
    let mut steps = 1;
    let stride = if fast { 96 } else { 64 };
    let mut span = stride;
    while span < d {
        span += stride;
        steps += 1;
    }
    // Quotient borné à 96. Aucune routine externe de division sur la cible.
    #[inline(always)]
    fn component(delta: i16, steps: u16) -> i16 {
        let mut v = delta.unsigned_abs();
        let mut bit = 64;
        let mut value = steps << 6;
        let mut q = 0;
        while bit != 0 {
            if v >= value {
                v -= value;
                q += bit;
            }
            bit >>= 1;
            value >>= 1;
        }
        if delta < 0 {
            -q
        } else {
            q
        }
    }
    (
        component(to.0 as i16 - from.0 as i16, steps),
        component(to.1 as i16 - from.1 as i16, steps),
    )
}

/// Le trait s'arrête sur le premier bord fermé. Sur une diagonale qui franchit
/// deux bords dans le même pas, l'ordre de passage dépend des produits croisés.
/// Si le coin est exact, les deux itinéraires doivent être libres.
#[inline(always)]
pub fn travel(map: &Map, x: u16, y: u16, dx: i16, dy: i16) -> Option<(u16, u16)> {
    let a = x.wrapping_add(dx as u16);
    let b = y.wrapping_add(dy as u16);
    if x >= 16384
        || y >= 16384
        || a >= 16384
        || b >= 16384
        || dx.unsigned_abs() > 127
        || dy.unsigned_abs() > 127
    {
        return None;
    }
    let cell = unsafe { map.get_unchecked(index(x, y)) };
    let cx = (x ^ a) >= 256;
    let cy = (y ^ b) >= 256;
    let h = if dx < 0 { 3 } else { 1 };
    let v = if dy < 0 { 2 } else { 0 };
    if cx && cy {
        let fx = if dx < 0 { x & 255 } else { 256 - (x & 255) };
        let fy = if dy < 0 { y & 255 } else { 256 - (y & 255) };
        let tx = fx * dy.unsigned_abs();
        let ty = fy * dx.unsigned_abs();
        if tx <= ty && (!open(cell[h]) || !open(unsafe { map.get_unchecked(index(a, y)) }[v])) {
            return None;
        }
        if ty <= tx && (!open(cell[v]) || !open(unsafe { map.get_unchecked(index(x, b)) }[h])) {
            return None;
        }
    } else if cx && !open(cell[h]) || cy && !open(cell[v]) {
        return None;
    }
    Some((a, b))
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Shot {
    pub x: u16,
    pub y: u16,
    pub dx: i16,
    pub dy: i16,
    pub kind: u8,
    pub life: u8,
}
impl Shot {
    pub const EMPTY: Self = Self {
        x: 0,
        y: 0,
        dx: 0,
        dy: 0,
        kind: 0,
        life: 0,
    };
    /// Les coordonnées restent à la dernière position valide en cas d'obstacle.
    /// Le dernier pas reste testable même si la durée est alors nulle.
    #[inline(always)]
    pub fn step(&mut self, map: &Map) -> bool {
        if self.life == 0 {
            return false;
        }
        if let Some((x, y)) = travel(map, self.x, self.y, self.dx, self.dy) {
            self.x = x;
            self.y = y;
            self.life -= 1;
            true
        } else {
            self.life = 0;
            false
        }
    }
    #[inline(always)]
    pub fn overlaps(&self, x: u16, y: u16, width: u16) -> bool {
        x.abs_diff(self.x) < width && y.abs_diff(self.y) < width
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wall_order() {
        let mut m = [[0; 8]; 4096];
        m[0][1] = 14;
        assert_eq!(travel(&m, 220, 220, 64, 64), None);
        assert_eq!(travel(&m, 220, 240, 64, 64), Some((284, 304)));
        m[64][1] = 14;
        assert_eq!(travel(&m, 220, 240, 64, 64), None);
        assert_eq!(travel(&m, 32, 220, -40, 30), None);
    }
    #[test]
    fn all_octants() {
        for x in -18..=18i16 {
            for y in -18..=18i16 {
                let target = ((4096 + x * 111) as u16, (4096 + y * 111) as u16);
                for fast in [true, false] {
                    let (dx, dy) = velocity((4096, 4096), target, fast);
                    assert!(dx.abs() <= 96 && dy.abs() <= 96);
                    if x != 0 || y != 0 {
                        assert_ne!((dx, dy), (0, 0));
                    }
                }
            }
        }
    }
    #[test]
    fn last_step() {
        let mut s = Shot {
            x: 220,
            y: 64,
            dx: 60,
            dy: 0,
            life: 1,
            kind: 1,
        };
        let m = [[0; 8]; 4096];
        assert!(s.step(&m));
        assert!(s.overlaps(300, 64, 21));
        assert!(!s.overlaps(300, 64, 20));
        assert!(!s.step(&m));
    }
}

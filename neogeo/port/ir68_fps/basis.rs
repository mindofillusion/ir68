//! Rotation planaire Q12. Chaque produit est arrondi vers moins l'infini
//! avant addition. Un seul retour 32 bits limite les passages par la pile.
use ir68_3d::fixed::mul_shift;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct View {
    pub depth: i16,
    pub lateral: i16,
}

#[inline(always)]
pub fn rotate(dx: i16, dy: i16, cos: i16, sin: i16) -> View {
    let v = ir68_fps_basis(dx, dy, cos, sin);
    View {
        depth: (v >> 16) as i16,
        lateral: v as i16,
    }
}

impl View {
    #[inline(always)]
    pub fn projection(self) -> [i32; 3] {
        [(self.lateral as i32) * 208, 26624, (self.depth as i32) << 8]
    }
}

/// Point d'entrée stable pour la vérification des deux axes du 68000.
#[no_mangle]
#[inline(never)]
pub extern "C" fn ir68_fps_basis(dx: i16, dy: i16, cos: i16, sin: i16) -> u32 {
    let depth = mul_shift::<12>(dx, cos).wrapping_add(mul_shift::<12>(dy, sin));
    let lateral = mul_shift::<12>(dx, sin).wrapping_sub(mul_shift::<12>(dy, cos));
    ((depth as u32) << 16) | lateral as u16 as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separate_rounding() {
        for x in [-16383, -4097, -1, 0, 1, 4095, 16383] {
            for y in [-16383, -3, 0, 7, 16383] {
                for (c, s) in [
                    (4096, 0),
                    (0, -4096),
                    (2896, 2896),
                    (-4052, 601),
                    (-3, -4095),
                ] {
                    assert_eq!(
                        rotate(x, y, c, s).projection(),
                        super::super::camera(x, y, c, s)
                    );
                }
            }
        }
    }
}

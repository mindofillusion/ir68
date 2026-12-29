//! Retour de tir indépendant de l'IA et de l'aléa de simulation.
//! La source est exprimée dans le repère du monde au moment de la blessure.
//! Une rotation de la caméra actualise l'indicateur. Une translation n'invente
//! pas de nouvelle position pour une source qui n'est plus connue.
use ir68_3d::fixed::mul_shift;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Bearing {
    pub dx: i16,
    pub dy: i16,
}
impl Bearing {
    pub const NONE: Self = Self { dx: 0, dy: 0 };
    /// Positions Q8 bornées à 64 cases sur chaque axe, Y positif vers le nord.
    #[inline(always)]
    pub fn from_points(player: (u16, u16), origin: (u16, u16)) -> Self {
        Self {
            dx: origin.0.wrapping_sub(player.0) as i16,
            dy: origin.1.wrapping_sub(player.1) as i16,
        }
    }
    /// Pour un projectile rectiligne, la provenance est l'opposé du déplacement.
    /// Les vitesses habituelles sont petites. La multiplication par 64 réduit
    /// les erreurs d'arrondi lors du passage dans le repère de la caméra.
    #[inline(always)]
    pub fn incoming(vx: i16, vy: i16) -> Self {
        let scale = if vx.unsigned_abs() <= 255 && vy.unsigned_abs() <= 255 {
            64
        } else {
            1
        };
        Self {
            dx: vx.saturating_neg() * scale,
            dy: vy.saturating_neg() * scale,
        }
    }
    /// 0 = aucune indication, 1 = devant, 2 = avant droit, puis sens horaire.
    /// Cosinus et sinus Q12 de la caméra, comme dans le moteur de projection.
    #[inline(always)]
    pub fn sector(self, cos: i16, sin: i16) -> u16 {
        let depth = mul_shift::<12>(self.dx, cos) as i32 + mul_shift::<12>(self.dy, sin) as i32;
        let side = mul_shift::<12>(self.dx, sin) as i32 - mul_shift::<12>(self.dy, cos) as i32;
        if depth == 0 && side == 0 {
            return 0;
        }
        let a = depth.unsigned_abs();
        let b = side.unsigned_abs();
        // 106/256 est proche de tan(pi/8). Les égalités vont aux diagonales.
        if (b << 8) < 106 * a {
            if depth > 0 {
                1
            } else {
                5
            }
        } else if (a << 8) < 106 * b {
            if side > 0 {
                3
            } else {
                7
            }
        } else if depth > 0 {
            if side > 0 {
                2
            } else {
                8
            }
        } else if side > 0 {
            4
        } else {
            6
        }
    }
}

/// Indices d'un jeu de cinq réticules FIX. La confirmation d'un dégât réel
/// est prioritaire sur le départ d'un coup et sur la réserve vide.
#[inline(always)]
pub const fn shape(hit: bool, kill: bool, fired: bool, empty: bool) -> u16 {
    if kill {
        3
    } else if hit {
        2
    } else if fired {
        1
    } else if empty {
        4
    } else {
        0
    }
}

/// Douze tuiles de la couronne extérieure d'une matrice de 4 x 4.
/// Coordonnées relatives à son coin supérieur gauche. Le centre reste libre.
/// La valeur 0 désigne un secteur inactif.
pub const RING: [(u16, u16, u16); 12] = [
    (1, 0, 1),
    (2, 0, 1),
    (3, 0, 2),
    (3, 1, 3),
    (3, 2, 3),
    (3, 3, 4),
    (2, 3, 5),
    (1, 3, 5),
    (0, 3, 6),
    (0, 2, 7),
    (0, 1, 7),
    (0, 0, 8),
];
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn axes_and_reverse() {
        assert_eq!(Bearing::NONE.sector(4096, 0), 0);
        let b = Bearing::from_points((300, 100), (800, 100));
        assert_eq!(b.sector(4096, 0), 1);
        assert_eq!(b.sector(0, 4096), 3);
        assert_eq!(b.sector(-4096, 0), 5);
        assert_eq!(b.sector(0, -4096), 7);
        assert_eq!(Bearing::incoming(2, -2).sector(4096, 0), 6);
        assert_eq!(Bearing::incoming(i16::MIN, 0).sector(4096, 0), 1);
    }
    #[test]
    fn camera_turns() {
        for n in 0..256 {
            let trig =
                |a: i32| ((a as f64 * std::f64::consts::TAU / 256.).sin() * 4096.).round() as i16;
            for k in 0..8 {
                let b = Bearing {
                    dx: trig(n - k * 32 + 64),
                    dy: trig(n - k * 32),
                };
                assert_eq!(b.sector(trig(n + 64), trig(n)), k as u16 + 1);
            }
        }
    }
    #[test]
    fn boundaries() {
        for (dy, expected) in [
            (-105, 1),
            (-106, 2),
            (-107, 2),
            (105, 1),
            (106, 8),
            (107, 8),
        ] {
            assert_eq!(Bearing { dx: 256, dy }.sector(4096, 0), expected);
        }
    }
    #[test]
    fn priority() {
        for i in 0..16 {
            let expected = if i & 2 != 0 {
                3
            } else if i & 1 != 0 {
                2
            } else if i & 4 != 0 {
                1
            } else if i & 8 != 0 {
                4
            } else {
                0
            };
            assert_eq!(
                shape(i & 1 != 0, i & 2 != 0, i & 4 != 0, i & 8 != 0),
                expected
            );
        }
    }
    #[test]
    fn separate_cells() {
        let mut seen = [false; 16];
        let mut cells = [0; 9];
        for (x, y, k) in RING {
            let p = (x + 4 * y) as usize;
            assert!(!seen[p] && (x == 0 || x == 3 || y == 0 || y == 3));
            seen[p] = true;
            cells[k as usize] += 1;
        }
        assert_eq!(cells, [0, 2, 1, 2, 1, 2, 1, 2, 1]);
    }
}

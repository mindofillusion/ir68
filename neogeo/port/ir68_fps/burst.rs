//! Distribution d'une salve de trois rayons au maximum sur une liste d'objets
//! déjà projetés. Le jeu transmet les masques de murs et les candidats en
//! ordre de profondeur. Le module ne dessine rien et ne lit aucune carte.
#[repr(C)]
#[derive(Default, Debug, Clone, Copy)]
pub struct Lane {
    pub x: i16,
    /// Profondeur du mur, dans la même unité que les cibles.
    pub wall: u16,
}
#[repr(C)]
#[derive(Debug, Default, Clone, Copy)]
pub struct Burst {
    pub rays: [Lane; 3],
    /// Une cible de profondeur égale est à portée.
    pub range: u16,
    pub free: u16,
}
/// Trois bits de dispersion signés, exprimés en 1/256 de tour.
/// L'appelant fournit ses propres tirages pour rendre le rejeu déterministe.
#[inline(always)]
pub fn angle8(random: u16) -> i16 {
    ((random as i8) >> 5) as i16
}

impl Burst {
    /// Le masque est nul pour une salve vide, 1, 3 ou 7 pour une à trois balles.
    #[inline(always)]
    pub fn reset(&mut self, quantity: u16, range: u16) {
        self.free = match quantity {
            0 => 0,
            1 => 1,
            2 => 3,
            _ => 7,
        };
        self.range = range;
    }
    /// Renvoie un masque de contacts et consomme les rayons qui s'arrêtent ici.
    /// Le demi-diamètre est exclusif, les murs gagnent à profondeur égale.
    #[inline(always)]
    pub fn take(&mut self, x: i16, radius: u16, depth: u16) -> u16 {
        if depth == 0 || depth > self.range || self.free == 0 {
            return 0;
        }
        let before = self.free;
        let mut bit = 1u16;
        for lane in &self.rays {
            if before & bit != 0 && depth < lane.wall && lane.x.abs_diff(x) < radius {
                self.free ^= bit;
            }
            bit <<= 1;
        }
        before ^ self.free
    }
}
/// Jusqu'à trois coups appliqués ensemble. Aucun décompte logiciel de bits.
#[inline(always)]
pub fn count(mask: u16) -> u16 {
    (mask & 1) + ((mask >> 1) & 1) + ((mask >> 2) & 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn eight_directions() {
        for n in 0..=u16::MAX {
            let b = (n & 224) as u8 as i8;
            assert_eq!(angle8(n), (b as i16 >> 4) / 2);
        }
    }
    #[test]
    fn cover_and_split() {
        let mut s = Burst::default();
        s.reset(3, 2500);
        s.rays = [
            Lane { x: 140, wall: 401 },
            Lane { x: 160, wall: 2800 },
            Lane { x: 175, wall: 300 },
        ];
        assert_eq!(s.take(160, 20, 300), 2);
        assert_eq!(s.take(141, 20, 400), 1);
        assert_eq!(s.take(175, 4, 500), 0);
        assert_eq!(s.free, 4);
        assert_eq!(s.take(175, 8, 2501), 0);
    }
    #[test]
    fn compare_distance() {
        for n in 0..=4 {
            for x in [i16::MIN, -31001, -2, 0, 131, 160, 301, i16::MAX] {
                for r in [0, 1, 16, 128, 32768, 65535] {
                    let mut b = Burst::default();
                    b.reset(n, 2500);
                    b.rays = [
                        Lane {
                            x: i16::MIN,
                            wall: 904,
                        },
                        Lane { x: 160, wall: 908 },
                        Lane {
                            x: i16::MAX,
                            wall: 999,
                        },
                    ];
                    let expected = b
                        .rays
                        .iter()
                        .take(n as usize)
                        .filter(|lane| {
                            (lane.x as i32 - x as i32).abs() < r as i32 && lane.wall > 905
                        })
                        .count() as u16;
                    assert_eq!(count(b.take(x, r, 905)), expected);
                    assert_eq!(b.take(x, r, 906), 0);
                }
            }
        }
    }
}

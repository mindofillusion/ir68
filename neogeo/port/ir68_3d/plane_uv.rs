//! Coordonnées de plans 64 × 64 pour un rayon et son reflet.
//! Convention Q12 du rayon et Q2 de la distance. V croît vers le bas.
//! Aucun échantillon de couleur, adresse de ROM ou nombre de colonnes imposé.

/// Position de la caméra dans le repère du plan, modulo 64.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Origin(u16);

impl Origin {
    /// À calculer une fois par pose. Le reflet échange les axes du monde.
    #[inline]
    pub const fn new(x: i16, y: i16, reflected: bool) -> Self {
        let (u, v) = if reflected { (y, x) } else { (x, y) };
        Self(((u as u16) & 63) | (((v.wrapping_neg() as u16) & 63) << 8))
    }

    pub const fn bits(self) -> u16 { self.0 }
}

/// Calcul de référence, utilisable aussi pour les hauteurs hors table.
pub const fn project(ray: [i16; 2], distance: u16) -> [i32; 2] {
    let t = distance as i32;
    [(ray[0] as i32 * t) >> 14, -((ray[1] as i32 * t) >> 14)]
}

/// Adresse pour un plan dont les lignes de 64 texels sont répétées deux fois.
pub const fn direct(ray: [i16; 2], distance: u16) -> u16 {
    let [u, v] = project(ray, distance);
    ((u & 63) | ((v & 63) << 7)) as u16
}

/// Deux champs de six bits UV, chacun suivi de deux bits de correction.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Pair(u16);

impl Pair {
    /// Le reflet doit être le rayon réellement quantifié de la colonne opposée.
    /// Une paire non représentable requiert le calcul direct des deux rayons.
    pub const fn pack(ray: [i16; 2], mirror: [i16; 2], t: u16) -> Option<Self> {
        let [u, v] = project(ray, t);
        let [mu, mv] = project(mirror, t);
        let du = -mv - u;
        let dv = -mu - v;
        if du < 0 || du > 3 || dv < 0 || dv > 3 {
            return None;
        }
        Some(Self(((u & 63) | (du << 6) | ((v & 63) << 8) | (dv << 14)) as u16))
    }

    pub const fn bits(self) -> u16 { self.0 }

    /// Indice linéaire dans la texture source. Les deux additions sont
    /// bornées à 129 par octet, sans retenue vers l'axe suivant.
    pub const fn index(self, x: i16, y: i16, reflected: bool) -> u16 {
        let delta = if reflected { (self.0 >> 6) & 0x0303 } else { 0 };
        let uv = ((self.0 & 0x3f3f) + delta + Origin::new(x, y, reflected).bits()) & 0x3f3f;
        let (u, v) = (uv & 63, uv >> 8);
        if reflected {
            (v.wrapping_neg() & 63) | ((u.wrapping_neg() & 63) << 6)
        } else {
            u | (v << 6)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_both_ways() {
        for a in [-5800, -4096, -1, 0, 1, 4095, 5800] {
            for b in [-4001, -3, 0, 3, 3999] {
                for t in [0, 1, 63, 117, 16383, 16384, 32767] {
                    let r = [a, b];
                    let m = [b - 1, a + 1];
                    let pair = Pair::pack(r, m, t).unwrap();
                    for (x,y) in [(0,0), (63,63), (-1,1), (i16::MIN, i16::MAX)] {
                        for (mirror, ray) in [(false,r), (true,m)] {
                            let f = |d:i16| (i64::from(d)*i64::from(t)).div_euclid(16384);
                            let u = (i64::from(x)+f(ray[0])).rem_euclid(64);
                            let v = (-i64::from(y)-f(ray[1])).rem_euclid(64);
                            assert_eq!(pair.index(x,y,mirror), (64*v+u) as u16);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn direct_coordinates() {
        assert_eq!(direct([-1, 1], 16384), 63 * 128 + 63);
        assert_eq!(direct([0, -1], 1), 128);
        assert_eq!(direct([64, -64], 16384), 0);
    }

    #[test]
    fn refuse_lossy_pairs() {
        assert!(Pair::pack([0,0], [1,0], 16384).is_none());
        assert!(Pair::pack([0,0], [0,4], 16384).is_none());
        assert_eq!(Pair::pack([0,0], [-3,3], 16384).unwrap().bits(), 0xc0c0);
        assert!(Pair::pack([i16::MIN;2], [i16::MAX;2], u16::MAX).is_none());
    }
}

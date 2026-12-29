//! Animation d'une paire de faces. Les deux côtés gardent leur orientation.
//! Une commande explicite de la carte peut remplacer l'animation à tout moment.
use crate::neighbour;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Gate {
    pub front: u16,
    pub back: u16,
    frame: u16,
    age: u16,
}

impl Gate {
    /// Les deux indices sont des offsets en octets, et non des numéros de case.
    #[inline(always)]
    pub fn new(edge: u16) -> Option<Self> {
        if edge >= 32768 || edge & 4 != 0 {
            return None;
        }
        let other = neighbour((edge >> 3) as usize, edge & 3)?;
        Some(Self {
            front: edge,
            back: ((other as u16) << 3) | ((edge & 3) ^ 2),
            frame: 0,
            age: 0,
        })
    }
    /// Renvoie un état à écrire sur chaque face. Le dernier est toujours la position finale.
    /// Une durée nulle est assimilée à une vue. L'appelant détermine quelles faces sont solides.
    #[inline(always)]
    pub fn advance<const N: usize>(&mut self, sequence: &[u8; N], hold: u16) -> Option<(u8, bool)> {
        if self.frame as usize >= N || N > u16::MAX as usize {
            return None;
        }
        let v = sequence[self.frame as usize];
        if hold <= 1 || self.age >= hold - 1 {
            self.age = 0;
            self.frame += 1;
        } else {
            self.age += 1;
        }
        Some((v, self.frame as usize == N))
    }
    #[inline(always)]
    pub fn replace(face: u8, material: u8) -> u8 {
        (face & 193) | (material & 62)
    }
}

/// Deux volets viennent se loger de chaque côté de l'ouverture.
/// Retourne la coordonnée de texture du panneau, ou None dans le vide.
/// L'intervalle de l'ouverture est [start,end[ et son centre est partagé à parts égales.
pub fn split_panel(p: u8, start: u8, end: u8, travel: u8) -> Option<u8> {
    if p < start || p >= end {
        return Some(p);
    }
    let h = (end - start) / 2;
    let d = travel.min(h);
    if p < start + h {
        if p - start < h - d {
            Some(p + d)
        } else {
            None
        }
    } else if p - start >= h + d {
        Some(p - d)
    } else {
        None
    }
}

/// Translation d'un volet vers le haut, sans altérer le cadre.
pub fn lift_panel(p: u8, start: u8, end: u8, travel: u8) -> Option<u8> {
    if p < start || p >= end {
        Some(p)
    } else if travel >= end - p {
        None
    } else {
        Some(p + travel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pair() {
        for n in 0..32768 {
            if let Some(g) = Gate::new(n) {
                assert_eq!(Gate::new(g.back).unwrap().back, n);
                assert_eq!(g.front, n);
            }
        }
        for n in [3, 4, 7, 2, 512 * 63, 63 * 8 + 1, 32768, 65535] {
            assert!(Gate::new(n).is_none());
        }
    }
    #[test]
    fn sequence() {
        let mut g = Gate::new(0).unwrap();
        for n in 0..6 {
            assert_eq!(
                g.advance(&[34, 56, 32], 2),
                Some(([34, 56, 32][n / 2], n == 5))
            );
        }
        assert_eq!(g.advance(&[34, 56, 32], 2), None);
        assert_eq!(Gate::replace(193 | 30, 32), 193 | 32);
        assert_eq!(Gate::new(0).unwrap().advance(&[], 0), None);
    }
    #[test]
    fn panels() {
        for k in 0..=25 {
            let mut gap = 0;
            for x in 0..64 {
                let s = split_panel(x, 7, 57, k);
                assert_eq!(s.map(|i| 63 - i), split_panel(63 - x, 7, 57, k));
                gap += s.is_none() as u8;
            }
            assert_eq!(gap, k * 2);
        }
        assert_eq!(lift_panel(3, 3, 63, 59), Some(62));
        assert_eq!(lift_panel(4, 3, 63, 59), None);
        assert_eq!(lift_panel(63, 3, 63, 59), Some(63));
    }
}

#![no_std]
//! Raccords de tronçons au plan d'un portail. L'abscisse longitudinale
//! et Z ont la même unité de monde. Une borne de coupe appartient aux
//! deux tronçons comme sommet, jamais comme surface de longueur positive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub near: u16,
    pub far: u16,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub before: Option<Span>,
    pub after: Option<Span>,
}
impl Span {
    pub fn new(near: u16, far: u16) -> Option<Self> {
        if near > 0 && near < far {
            Some(Self { near, far })
        } else {
            None
        }
    }
    /// Coupe par la distance signée portail - caméra, sans débordement en amont.
    pub fn split(self, camera: u32, gate: u32) -> Cut {
        let z = gate
            .saturating_sub(camera)
            .clamp(self.near as u32, self.far as u32) as u16;
        Cut {
            before: Self::new(self.near, z),
            after: Self::new(z, self.far),
        }
    }
    /// Retourne le prochain joint fixe en parcourant la voie du fond vers la caméra.
    pub fn next(self, z: u16, step: u16) -> Option<u16> {
        if step == 0 || z <= self.near || z > self.far {
            return None;
        }
        Some((((z - 1) / step) * step).max(self.near))
    }
}
/// Raccord progressif entre deux profils. Poids Q8, pente nulle aux deux extrémités.
pub fn smooth(x: i32, begin: i32, end: i32) -> i32 {
    if x <= begin {
        return 0;
    }
    if x >= end {
        return 256;
    }
    let t = (((x as i64 - begin as i64) * 256) / (end as i64 - begin as i64)) as i32;
    (t * t * (768 - 2 * t) + 32768) >> 16
}
/// Nombre maximal de colonnes de sprites potentiellement actives sur une ligne.
/// Chaque tuple décrit une plage verticale demi-ouverte et le nombre de colonnes.
pub fn peak(lines: u16, ranges: &[(i16, i16, u16)]) -> u32 {
    (0..lines)
        .map(|y| {
            ranges
                .iter()
                .filter(|&&(a, b, _)| i32::from(a) <= i32::from(y) && i32::from(y) < i32::from(b))
                .map(|&(_, _, n)| u32::from(n))
                .sum()
        })
        .max()
        .unwrap_or(0)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage() {
        let s = Span::new(24, 1920).unwrap();
        for p in 0..8192 {
            for gate in [5760, 7808] {
                let c = s.split(p, gate);
                let mut z = s.near;
                for a in [c.before, c.after].into_iter().flatten() {
                    assert_eq!(a.near, z);
                    assert!(a.near < a.far);
                    z = a.far;
                }
                assert_eq!(z, s.far);
            }
        }
    }
    #[test]
    fn limits() {
        let s = Span::new(24, 1920).unwrap();
        assert_eq!(s.split(6000, 5760).before, None);
        assert!(Span::new(24, 24).is_none());
        assert_eq!(s.next(25, 8), Some(24));
        assert_eq!(s.next(24, 8), None);
        assert_eq!(s.next(180, 0), None);
    }
    #[test]
    fn easing() {
        assert_eq!(smooth(-1, 0, 100), 0);
        assert_eq!(smooth(50, 0, 100), 128);
        for n in -5..110 {
            assert!(smooth(n, 0, 100) <= smooth(n + 1, 0, 100));
        }
        assert_eq!(smooth(110, 0, 100), 256);
    }
    #[test]
    fn sprite_limit() {
        assert_eq!(
            peak(
                224,
                &[(0, 96, 28), (96, 192, 20), (0, 192, 20), (-72, 224, 37)]
            ),
            85
        );
        assert_eq!(
            peak(
                224,
                &[(0, 97, 28), (96, 192, 20), (0, 192, 20), (0, 224, 37)]
            ),
            105
        );
    }
}

/// Origine d'un plan dans une image plus large que la fenêtre, en pixels.
/// La course est centrée dans la marge. Un parcours inverse relit les mêmes positions.
pub fn parallax(phase: u16, last: u16, margin: u16, travel: u16, reverse: bool) -> Option<u16> {
    if last == 0 || phase > last || travel > margin { return None; }
    let t = if reverse { last - phase } else { phase };
    let offset = (u32::from(t) * u32::from(travel) + u32::from(last)/2) / u32::from(last);
    Some((margin - travel)/2 + offset as u16)
}
#[test]
fn parallax_bounds() {
    assert_eq!(parallax(1,0,128,6,false),None);
    assert_eq!(parallax(0,127,128,129,false),None);
    assert_eq!(parallax(65535,65535,65535,65535,false),Some(65535));
    for travel in [0,6,25,48,80,127] {
        let at = |t| parallax(t,127,128,travel,false).unwrap();
        assert_eq!(at(127)-at(0),travel);
        for t in 0..=127 {
            assert!(at(t)<=128);
            assert_eq!(Some(at(t)),parallax(127-t,127,128,travel,true));
            if t>0 { assert!(at(t) >= at(t-1) && at(t)-at(t-1) <= 1); }
        }
    }
}

pub mod coverage;

pub mod affine;

pub mod determinant;

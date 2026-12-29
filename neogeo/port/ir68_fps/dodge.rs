//! Simulation de déplacements candidats contre des tirs rectilignes, en Q8.
//! Le premier choix garde la priorité tant que sa trajectoire reste libre.
use crate::{ballistic::Shot, Map};

pub type Point = (u16, u16);
#[derive(Clone, Copy)]
pub struct Threat {
    pub shot: Shot,
    /// Nombre de pas de la cible avant que le projectile ne soit actif.
    pub delay: u8,
}
impl Threat {
    pub const EMPTY: Self = Self {
        shot: Shot::EMPTY,
        delay: 0,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Decision {
    pub index: usize,
    /// Pas du premier contact (1..=horizon) ou 0 si aucun.
    pub impact: u8,
    /// Dégagement minimal de centre à centre, norme du maximum.
    pub gap: u16,
}

/// Évalue les commandes dans leur ordre d'entrée. `advance` calcule la position
/// au prochain pas pour le candidat donné. Repartir du même état à chaque appel.
/// Les tirs réels ne sont jamais modifiés. `radius` est le seuil strict de contact.
/// Un trajet sûr précède tout trajet avec impact. Sinon retarder le premier contact.
/// À résultat égal, privilégier la marge, puis l'ordre des commandes.
pub fn choose<const N: usize>(
    map: &Map,
    origin: Point,
    threats: &[Threat; N],
    choices: usize,
    horizon: u8,
    radius: u16,
    mut advance: impl FnMut(usize, u8, Point) -> Point,
) -> Option<Decision> {
    if choices == 0 || origin.0 >= 16384 || origin.1 >= 16384 {
        return None;
    }
    let mut best = None;
    let mut rank = (0, 0);
    for index in 0..choices {
        let mut p = origin;
        let mut live = *threats;
        let mut gap = u16::MAX;
        let mut impact = 0;
        for t in 1..=horizon {
            p = advance(index, t, p);
            for b in &mut live {
                if t <= b.delay || b.shot.life == 0 || !b.shot.step(map) {
                    continue;
                }
                let dist = p.0.abs_diff(b.shot.x).max(p.1.abs_diff(b.shot.y));
                gap = gap.min(dist);
                if dist < radius {
                    impact = t;
                }
            }
            if impact != 0 {
                break;
            }
        }
        let score = (if impact == 0 { 256u16 } else { impact as u16 }, gap);
        if best.is_none() || score > rank {
            best = Some(Decision { index, impact, gap });
            rank = score;
        }
        if index == 0 && impact == 0 {
            break;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    fn approaching() -> Threat {
        Threat {
            shot: Shot {
                x: 640,
                y: 384,
                dx: -64,
                dy: 0,
                kind: 132,
                life: 4,
            },
            delay: 0,
        }
    }
    #[test]
    fn avoid_incoming() {
        let m = [[0; 8]; 4096];
        let b = [approaching()];
        let c = choose(&m, (384, 384), &b, 3, 5, 62, |i, _, (x, y)| {
            (x, y + i as u16 * 16)
        })
        .unwrap();
        assert_eq!((c.index, c.impact), (2, 0));
        assert_eq!(b[0].shot.life, 4);
        let c = choose(&m, (384, 384), &b, 1, 4, 62, |_, _, p| p).unwrap();
        assert_eq!(c.impact, 4);
    }
    #[test]
    fn cover_and_delay() {
        let mut m = [[0; 8]; 4096];
        let mut shot = approaching();
        m[66][3] = 14;
        assert_eq!(
            choose(&m, (384, 384), &[shot], 2, 5, 62, |_, _, p| p)
                .unwrap()
                .index,
            0
        );
        m[66][3] = 0;
        shot.delay = 2;
        assert_eq!(
            choose(&m, (384, 384), &[shot], 1, 5, 62, |_, _, p| p)
                .unwrap()
                .impact,
            0
        );
        assert_eq!(
            choose(&m, (384, 384), &[shot], 1, 6, 62, |_, _, p| p)
                .unwrap()
                .impact,
            6
        );
        assert_eq!(choose(&m, (384, 384), &[shot], 0, 6, 62, |_, _, p| p), None);
    }
    #[test]
    fn empty_and_exact_margin() {
        let m = [[0; 8]; 4096];
        assert_eq!(
            choose(&m, (0, 0), &[], 2, 0, 62, |_, _, p| p)
                .unwrap()
                .index,
            0
        );
        assert_eq!(
            choose(&m, (384, 446), &[approaching()], 1, 5, 62, |_, _, p| p)
                .unwrap()
                .impact,
            0
        );
    }
}

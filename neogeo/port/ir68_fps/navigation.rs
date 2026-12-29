//! Planification sur le PC. Les arêtes dirigées et les téléporteurs sont fournis par l'appelant.
//! Les allocations de ce module ne figurent jamais dans la ROM.
extern crate std;
use super::{neighbour, CELLS};
use core::cmp::Reverse;
use std::collections::BinaryHeap;
use std::vec::Vec;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    pub from: usize,
    pub side: u16,
    pub through: usize,
    pub to: usize,
}
pub struct Routes {
    cost: [u32; CELLS],
    prev: [Option<Step>; CELLS],
    pub reached: Vec<usize>,
}
impl Routes {
    /// La fermeture renvoie destination réelle et coût positif, ou None si le passage est interdit.
    pub fn explore(
        origin: usize,
        mut cross: impl FnMut(usize, u16, usize) -> Option<(usize, u16)>,
    ) -> Self {
        let mut routes = Self {
            cost: [u32::MAX; CELLS],
            prev: [None; CELLS],
            reached: Vec::new(),
        };
        if origin >= CELLS {
            return routes;
        }
        routes.cost[origin] = 0;
        let mut pending = BinaryHeap::from([Reverse((0u32, origin))]);
        while let Some(Reverse((value, k))) = pending.pop() {
            if value != routes.cost[k] {
                continue;
            }
            routes.reached.push(k);
            for side in 0..4 {
                let Some(through) = neighbour(k, side) else {
                    continue;
                };
                let Some((to, weight)) = cross(k, side, through) else {
                    continue;
                };
                if weight == 0 || to >= CELLS {
                    continue;
                }
                let next = value + weight as u32;
                if next < routes.cost[to] {
                    routes.cost[to] = next;
                    routes.prev[to] = Some(Step {
                        from: k,
                        side,
                        through,
                        to,
                    });
                    pending.push(Reverse((next, to)));
                }
            }
        }
        routes
    }
    pub fn cost(&self, k: usize) -> Option<u32> {
        self.cost.get(k).copied().filter(|&v| v != u32::MAX)
    }
    pub fn path(&self, mut k: usize) -> Option<Vec<Step>> {
        self.cost(k)?;
        let mut result = Vec::new();
        while let Some(step) = self.prev[k] {
            result.push(step);
            k = step.from;
        }
        result.reverse();
        Some(result)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cheaper_detour() {
        let r = Routes::explore(0, |x, _, a| Some((a, if x == 0 && a == 1 { 5 } else { 1 })));
        assert_eq!(r.cost(1), Some(3));
        assert_eq!(r.path(1).unwrap()[0].through, 64);
        assert!(r.path(0).unwrap().is_empty());
    }
    #[test]
    fn directed_portal() {
        let r = Routes::explore(63, |x, _, a| {
            if x == 63 && a == 127 {
                Some((200, 2))
            } else {
                None
            }
        });
        assert_eq!(
            r.path(200).unwrap(),
            [Step {
                from: 63,
                side: 0,
                through: 127,
                to: 200
            }]
        );
        assert!(r.path(64).is_none());
        assert!(r.path(127).is_none());
    }
    #[test]
    fn invalid_edges() {
        assert!(Routes::explore(CELLS, |_, _, _| unreachable!())
            .reached
            .is_empty());
        assert_eq!(
            Routes::explore(0, |_, _, a| Some((a * CELLS, 0)))
                .reached
                .len(),
            1
        );
    }
}

/// Cherche l'aller-retour réversible le plus court vers une case utile.
/// L'appelant détermine quelles arêtes et quelles cases admettent un retour
/// immédiat sans consommer d'objet. Les transitions spéciales sont exclues par
/// ce prédicat. Le résultat inclut le chemin inverse.
pub fn round_trip(
    origin: usize,
    limit: u16,
    edge: impl FnMut(usize, u16, usize) -> bool,
    mut target: impl FnMut(usize) -> bool,
) -> Option<Vec<Step>> {
    best_round_trip(
        origin,
        limit,
        edge,
        |k, _| if target(k) { u16::MAX } else { 0 },
    )
}

/// Choisit une destination selon le bénéfice estimé à sa distance réelle.
/// Zéro écarte une cible. En cas d'égalité, l'aller le plus court l'emporte.
/// Une valeur maximale permet d'arrêter la recherche avant la limite.
pub fn best_round_trip(
    origin: usize,
    limit: u16,
    mut edge: impl FnMut(usize, u16, usize) -> bool,
    mut score: impl FnMut(usize, u16) -> u16,
) -> Option<Vec<Step>> {
    if origin >= CELLS || limit == 0 {
        return None;
    }
    let mut queue = std::collections::VecDeque::from([(origin, 0u16)]);
    let mut prev = [None; CELLS];
    let mut best = (0, origin);
    'search: while let Some((from, depth)) = queue.pop_front() {
        if depth == limit {
            continue;
        }
        for side in 0..4 {
            let Some(to) = neighbour(from, side) else {
                continue;
            };
            if to == origin
                || prev[to].is_some()
                || !edge(from, side, to)
                || !edge(to, side ^ 2, from)
            {
                continue;
            }
            prev[to] = Some(Step {
                from,
                side,
                through: to,
                to,
            });
            let value = score(to, depth + 1);
            if value > best.0 {
                best = (value, to);
                if value == u16::MAX {
                    break 'search;
                }
            }
            queue.push_back((to, depth + 1));
        }
    }
    if best.0 == 0 {
        return None;
    }
    let mut k = best.1;
    let mut out = Vec::new();
    while k != origin {
        let step = prev[k]?;
        out.push(step);
        k = step.from;
    }
    out.reverse();
    for i in (0..out.len()).rev() {
        let step = out[i];
        out.push(Step {
            from: step.to,
            side: step.side ^ 2,
            through: step.from,
            to: step.from,
        });
    }
    Some(out)
}

#[test]
fn ranked_destinations() {
    let choose = |benefit| {
        best_round_trip(
            65,
            2,
            |_, _, _| true,
            |k, d| match k {
                66 => 10,
                67 => benefit - d,
                _ => 0,
            },
        )
        .unwrap()
    };
    assert_eq!(choose(12).len(), 2);
    let far = choose(13);
    assert_eq!(far.len(), 4);
    assert_eq!(far[1].to, 67);
    assert_eq!(far[3].to, 65);
    assert!(best_round_trip(0, 8, |_, _, _| true, |_, _| 0).is_none());
    assert!(best_round_trip(CELLS, 1, |_, _, _| true, |_, _| 42).is_none());
}
#[test]
fn reversible_only() {
    let path = round_trip(
        65,
        2,
        |a, _, b| (a, b) != (66, 65),
        |k| k == 66 || k == 67 || k == 193,
    )
    .unwrap();
    assert_eq!(path.len(), 4);
    assert_eq!(path[1].to, 193);
    assert_eq!(path[3].to, 65);
    assert!(round_trip(65, 1, |a, _, b| (a, b) != (66, 65), |k| k == 66).is_none());
    assert!(round_trip(63, 1, |_, _, _| true, |k| k == 64).is_none());
}

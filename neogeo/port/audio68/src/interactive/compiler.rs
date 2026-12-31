//! Compilation hors ligne du plan de branchement du Z80.
use std::{vec, vec::Vec};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Point(pub u8, pub u8);

#[derive(Clone, Copy, Debug)]
pub enum When {
    Default,
    State(u8),
    Trigger(u8),
}

#[derive(Clone, Copy, Debug)]
pub enum Action<'a> {
    /// Continuer au pas courant avec le masque mélodie, basse, FM, batterie.
    Tracks(u8),
    /// Rejoindre une autre position, avec un éventuel changement de pistes.
    Jump(Point, Option<u8>),
    /// Conserver les voix indiquées pendant le premier pas de destination.
    Legato(Point, u8),
    /// Une phrase de liaison [via, until), puis arrivée à to.
    Bridge {
        via: Point,
        until: Point,
        to: Point,
    },
    /// Alterner les destinations d'une sortie. Huit curseurs indépendants,
    /// numérotés de 0 à 7. De 2 à 15 entrées, répétitions autorisées.
    Cycle(u8, &'a [Point]),
    /// Intercaler une séquence puis réexaminer l'état au point de départ.
    Insert(Point, Option<u8>),
    /// Fin exclusive d'un insert. Ignorée hors insert.
    Return,
    Stop,
}

pub struct Marker<'a> {
    pub at: Point,
    pub rules: &'a [(When, Action<'a>)],
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    InvalidScore,
    InvalidTempo,
    InvalidPoint(Point),
    InvalidRule(Point),
    Duplicate(Point),
    MissingReturn(Point),
    Unreachable(Point),
    TooManyMarkers,
}

const INDEX: usize = 32 * 32;
const ROW: usize = 8 * 4;

fn index(Point(page, step): Point, pages: usize) -> Result<usize, Error> {
    if page as usize >= pages || step >= 32 {
        return Err(Error::InvalidPoint(Point(page, step)));
    }
    Ok(page as usize * 32 + step as usize)
}

// Le numéro de ligne tient sur sept bits, y compris les listes de reprises.
fn intern(out: &mut Vec<u8>, row: [u8; ROW]) -> Result<u8, Error> {
    if let Some(id) = out[INDEX..].chunks_exact(ROW).position(|r| r == row) {
        return Ok(id as u8);
    }
    let id = (out.len() - INDEX) / ROW;
    if id > 127 {
        return Err(Error::TooManyMarkers);
    }
    out.extend_from_slice(&row);
    Ok(id as u8)
}

/// Décalages pour Layer::groove. Timer B du profil à pages, registre 26h=C6h.
/// Répartit la fraction de tic par cumul entier sur la grille demandée.
/// Appliquer la même vitesse globale avec Command::Speed avant le départ.
pub fn groove(bpm: u16, steps_per_beat: u8, speed: u8, steps: usize) -> Result<Vec<i8>, Error> {
    if bpm == 0 || steps_per_beat == 0 || !(2..=15).contains(&speed) || steps > INDEX {
        return Err(Error::InvalidTempo);
    }
    let unit = 144 * 16 * 58 * bpm as u64 * steps_per_beat as u64;
    let minute = 8_000_000 * 60;
    let mut rem = unit / 2;
    (0..steps)
        .map(|_| {
            rem += minute;
            let ticks = rem / unit;
            rem %= unit;
            let offset = ticks as i64 - speed as i64;
            if !(2..=15).contains(&ticks) || !(-6..=6).contains(&offset) {
                return Err(Error::InvalidTempo);
            }
            Ok(offset as i8)
        })
        .collect()
}

// Suivre la partition brute, y compris les boucles entre pages.
fn advance(music: &[u8], pos: usize) -> usize {
    if pos % 32 == 31 {
        music[pos * 8 + 7] as usize * 32
    } else {
        pos + 1
    }
}

/// Produit markers.bin pour le music.bin exact issu de [crate::score::page].
/// 1 Kio d'index suivi de lignes de 32 octets. L'identifiant zéro est vide.
pub fn compile(music: &[u8], markers: &[Marker<'_>]) -> Result<Vec<u8>, Error> {
    let pages = music.len() / 256;
    if !(1..=32).contains(&pages)
        || music.len() % 256 != 0
        || music.chunks_exact(256).any(|p| p[255] as usize >= pages)
    {
        return Err(Error::InvalidScore);
    }
    let mut out = vec![0; INDEX + ROW];
    let mut inserts = Vec::new();
    for marker in markers {
        let at = marker.at;
        let pos = index(at, pages)?;
        if out[pos] != 0 {
            return Err(Error::Duplicate(at));
        }
        if marker.rules.is_empty() {
            return Err(Error::InvalidRule(at));
        }
        let mut row = [0; ROW];
        for &(condition, action) in marker.rules {
            let slot = match condition {
                When::Default => 0,
                When::State(n @ 0..=3) => n + 1,
                When::Trigger(n @ 1..=3) => n + 4,
                _ => return Err(Error::InvalidRule(at)),
            };
            let off = slot as usize * 4;
            if row[off] != 0 {
                return Err(Error::Duplicate(at));
            }
            let (op, target, mask) = match action {
                Action::Tracks(mask) => (1, Point(0, 0), Some(mask)),
                Action::Jump(p, mask) => (2, p, mask),
                Action::Legato(p, m @ 1..=7) => (8, p, Some(m)),
                Action::Bridge { via, until, to } => {
                    let mut pos = index(via, pages)?;
                    let end = index(until, pages)?;
                    index(to, pages)?;
                    if pos == end
                        || !(0..pages * 32).any(|_| {
                            pos = advance(music, pos);
                            pos == end
                        })
                    {
                        return Err(Error::Unreachable(until));
                    }
                    let mut spec = [0; ROW];
                    spec[..6].copy_from_slice(&[
                        via.0,
                        via.1 * 8,
                        until.0,
                        until.1 * 8,
                        to.0,
                        to.1 * 8,
                    ]);
                    row[off..off + 4].copy_from_slice(&[7, intern(&mut out, spec)?, 0, 0]);
                    continue;
                }
                Action::Cycle(cursor, points) if cursor < 8 && (2..=15).contains(&points.len()) => {
                    let mut list = [0; ROW];
                    list[0] = points.len() as u8;
                    for (dst, &point) in list[1..].chunks_exact_mut(2).zip(points) {
                        index(point, pages)?;
                        dst.copy_from_slice(&[point.0, point.1 * 8]);
                    }
                    row[off..off + 4].copy_from_slice(&[6, cursor, intern(&mut out, list)?, 0]);
                    continue;
                }
                Action::Insert(p, mask) if slot >= 5 => {
                    inserts.push(p);
                    (3, p, mask)
                }
                Action::Return if slot == 0 && marker.rules.len() == 1 => (4, Point(0, 0), None),
                Action::Stop => (5, Point(0, 0), None),
                _ => return Err(Error::InvalidRule(at)),
            };
            index(target, pages)?;
            if matches!(mask, Some(16..)) {
                return Err(Error::InvalidRule(at));
            }
            row[off..off + 4].copy_from_slice(&[op, target.0, target.1 * 8, mask.unwrap_or(255)]);
        }
        // Les repères qui reviennent à chaque mesure partagent une ligne.
        out[pos] = intern(&mut out, row)?;
    }
    // Pendant un insert, seuls les retours sont actifs. La première note
    // de destination est jouée sans redirection. Vérifier le chemin naturel
    // jusqu'à la première répétition au plus tard, y compris les fins de page.
    for entry in inserts {
        let mut pos = index(entry, pages)?;
        let returns = (0..pages * 32).any(|_| {
            pos = advance(music, pos);
            out[INDEX + out[pos] as usize * ROW] == 4
        });
        if !returns {
            return Err(Error::MissingReturn(entry));
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Action::*;
    use When::*;
    #[test]
    fn rounding_is_bounded_over_a_full_grid() {
        for bpm in [136, 148] {
            let ticks: i32 = groove(bpm, 2, 12, 1024)
                .unwrap()
                .iter()
                .map(|x| 12 + *x as i32)
                .sum();
            let ideal = 1024. * 60. * 8_000_000. / (144. * 16. * 58. * bpm as f64 * 2.);
            assert!((ideal - ticks as f64).abs() <= 0.5);
        }
        assert_eq!(groove(0, 2, 12, 32), Err(Error::InvalidTempo));
        assert_eq!(groove(20, 1, 12, 32), Err(Error::InvalidTempo));
    }
    #[test]
    fn rejects_broken_scores_and_inserts() {
        let mut music = [0; 512];
        music[255] = 2;
        assert_eq!(compile(&music, &[]), Err(Error::InvalidScore));
        music[255] = 0;
        let p = Point(0, 0);
        let check = |rules: &[(When, Action)]| compile(&music, &[Marker { at: p, rules }]);
        assert_eq!(check(&[(Default, Tracks(16))]), Err(Error::InvalidRule(p)));
        assert_eq!(check(&[(Trigger(0), Stop)]), Err(Error::InvalidRule(p)));
        assert_eq!(
            check(&[(State(0), Insert(p, None))]),
            Err(Error::InvalidRule(p))
        );
        assert_eq!(
            check(&[(Default, Return), (State(1), Stop)]),
            Err(Error::InvalidRule(p))
        );
        assert_eq!(
            check(&[(Default, Stop), (Default, Stop)]),
            Err(Error::Duplicate(p))
        );
        assert_eq!(
            check(&[(Default, Jump(Point(2, 0), None))]),
            Err(Error::InvalidPoint(Point(2, 0)))
        );
        assert_eq!(
            check(&[(Trigger(1), Insert(p, None))]),
            Err(Error::MissingReturn(p))
        );
    }
    #[test]
    fn bridge_must_reach_exit() {
        let start = Point(0, 0);
        let exit = Point(1, 4);
        let rules = [(
            Default,
            Bridge {
                via: start,
                until: exit,
                to: start,
            },
        )];
        let markers = [Marker {
            at: start,
            rules: &rules,
        }];
        let mut music = [0; 512];
        assert_eq!(compile(&music, &markers), Err(Error::Unreachable(exit)));
        music[255] = 1;
        assert!(compile(&music, &markers).is_ok());
    }
    #[test]
    fn cycle_bounds_and_shared_destinations() {
        let p = Point(0, 0);
        let q = Point(0, 1);
        let r = Point(0, 31);
        let check = |id, points: &[Point]| {
            let rules = [(Default, Cycle(id, points))];
            compile(
                &[0; 256],
                &[
                    Marker {
                        at: p,
                        rules: &rules,
                    },
                    Marker {
                        at: q,
                        rules: &rules,
                    },
                ],
            )
        };
        assert_eq!(check(8, &[p, q]), Err(Error::InvalidRule(p)));
        assert_eq!(check(0, &[p]), Err(Error::InvalidRule(p)));
        assert_eq!(check(0, &[q; 16]), Err(Error::InvalidRule(p)));
        assert_eq!(
            check(1, &[q, Point(0, 32)]),
            Err(Error::InvalidPoint(Point(0, 32)))
        );
        let data = check(7, &[r, p, q]).unwrap();
        assert_eq!(
            &data[INDEX + ROW..INDEX + ROW + 7],
            &[3, 0, 248, 0, 0, 0, 8]
        );
        assert_eq!(&data[INDEX + 2 * ROW..INDEX + 2 * ROW + 4], &[6, 7, 1, 0]);
        assert_eq!(data.len(), INDEX + 3 * ROW);
    }
    #[test]
    fn repeated_markers_share_one_row() {
        let markers: Vec<_> = (0..1024)
            .map(|p| Marker {
                at: Point((p / 32) as u8, (p % 32) as u8),
                rules: &[(State(2), Tracks(0))],
            })
            .collect();
        let data = compile(&[0; 8192], &markers).unwrap();
        assert_eq!(data.len(), INDEX + 2 * ROW);
        assert!(data[..INDEX].iter().all(|&id| id == 1));
    }
    #[test]
    fn bounds_table_by_distinct_rows() {
        let rules: Vec<_> = (0..128)
            .map(|i| [(Default, Jump(Point(i / 32, i % 32), None))])
            .collect();
        let markers: Vec<_> = rules
            .iter()
            .enumerate()
            .map(|(i, r)| Marker {
                at: Point((i / 32) as u8, (i % 32) as u8),
                rules: r,
            })
            .collect();
        assert_eq!(compile(&[0; 1024], &markers[..127]).unwrap().len(), 5120);
        assert_eq!(compile(&[0; 1024], &markers), Err(Error::TooManyMarkers));
    }
    #[test]
    fn last_step_and_cross_page_return() {
        let mut music = [0; 8192];
        music[8191] = 1;
        let out = compile(
            &music,
            &[
                Marker {
                    at: Point(31, 31),
                    rules: &[(Trigger(3), Insert(Point(31, 31), Some(15)))],
                },
                Marker {
                    at: Point(1, 0),
                    rules: &[(Default, Return)],
                },
            ],
        )
        .unwrap();
        assert_eq!(out[1023], 1);
        assert_eq!(&out[INDEX + 60..INDEX + 64], &[3, 31, 248, 15]);
        assert_eq!(out[32], 2);
        assert_eq!(out[INDEX + 64], 4);
    }
}

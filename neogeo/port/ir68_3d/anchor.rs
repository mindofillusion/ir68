//! Répartir les bandes d'un pixel sur deux groupes de lignes disjoints.
//!
//! Chaque colonne occupe seize lignes matérielles. Au-dessus de la coupe,
//! le dessin est à la dernière ligne de sa tuile. En dessous il est à la première.
//! L'ordre des colonnes reste inchangé. Réserver la place du décor en amont.
//!
//! ```
//! use ir68_3d::anchor::{split, Window};
//! let p = split(&[80, 80, 81, 84], 2, 83).unwrap();
//! assert_eq!((p.cut, p.above, p.below), (81, 2, 2));
//! let [id, _, y, _] = p.strip(40, 80, 7, 1, 226).unwrap();
//! assert_eq!(id, 233); // tuile 7 décalée de 226
//! assert_eq!(512 - (y >> 7) + 15, 24 + 80);
//! let slot = Window::MVS.schedule(0, 196_000, 6_000, 1).unwrap();
//! assert_eq!(slot.wait, 6_752);
//! assert_eq!(slot.offset, 6_000);
//! ```

/// La ligne `cut` appartient au groupe du bas. Les effectifs comptent
/// les colonnes matérielles après subdivision des segments de plus de 16 pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Split {
    pub cut: u16,
    pub above: u16,
    pub below: u16,
}

impl Split {
    /// Produit les quatre mots SCB à zoom maximal. La banque de base contient
    /// les motifs 1 à 64. Les mêmes motifs décalés de `delta` doivent avoir
    /// leur ligne opaque au rang 15. Le haut de la zone logique est à Y = 24.
    /// Les autres motifs, notamment ceux du décor, doivent être disjoints.
    pub fn strip(&self, x: u16, y: u16, width: u16, color: u16, delta: u16) -> Option<[u16; 4]> {
        if !(64..=65471).contains(&delta) { return None; }
        let mut words = crate::strips::strip(x, y, width, color, false)?;
        if y < self.cut {
            words[0] += delta;
            words[2] += 15 << 7;
        }
        Some(words)
    }
}

/// Choisit la coupe admissible la plus proche de la coupe précédente.
/// Chaque entrée de `rows` est une ordonnée de colonne dans 0..200.
/// `free` est le budget restant sur une ligne, compris entre 0 et 96.
/// Renvoie `None` si la coupe est impossible ou si une entrée est invalide.
/// Conserver alors la dernière vue publiée. Coût O(n + 200), 200 octets
/// pour l'histogramme, aucune allocation. Le budget est une borne prudente.
pub fn split(rows: &[u16], free: u16, previous: u16) -> Option<Split> {
    if free > 96 || previous > 200 || rows.len() > 2 * free as usize { return None; }
    let mut bins = [0u8; 200];
    let mut above = 0u16;
    for &y in rows {
        *bins.get_mut(y as usize)? += 1;
        above += (y < previous) as u16;
    }
    let n = rows.len() as u16;
    let mut cut = previous;
    if above > free {
        while above > free {
            cut -= 1;
            above -= bins[cut as usize] as u16;
        }
    } else {
        while n - above > free {
            above += bins[cut as usize] as u16;
            cut += 1;
        }
    }
    if above > free || n - above > free { return None; }
    Some(Split { cut, above, below: n - above })
}

/// Durées en cycles CPU. L'origine est le début de la fenêtre réservée
/// à l'envoi vidéo. L'appelant détermine cette origine et déclenche les écritures.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub period: u32,
    pub usable: u32,
}

/// À la fin de la publication, passer `offset` à l'appel suivant.
/// Le nombre de rafraîchissements supplémentaires vaut `periods - cadence`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub periods: u32,
    pub wait: u32,
    pub offset: u32,
}

impl Window {
    /// MVS à 12 MHz. 264 lignes de 768 cycles, 32 lignes réservées sur 40.
    pub const MVS: Self = Self { period: 202_752, usable: 24_576 };

    /// Simulation séquentielle sans perte de vue. Après `offset` cycles dans
    /// la fenêtre précédente, calculer pendant `render` cycles et envoyer pendant
    /// `transfer` cycles contigus. `cadence` vaut 1 pour chaque rafraîchissement,
    /// 2 pour un sur deux. Un transfert qui finit exactement à la limite est admis.
    /// Renvoie `None` sur débordement arithmétique, fenêtre invalide ou transfert trop long.
    ///
    /// ```
    /// use ir68_3d::anchor::Window;
    /// let w = Window::MVS;
    /// let s = w.schedule(0, 240_000, 4_000, 1).unwrap();
    /// assert_eq!(s.periods, 2);
    /// let t = w.schedule(s.offset, 180_000, 3_000, 1).unwrap();
    /// assert_eq!(t.periods, 1);
    /// assert!(w.schedule(0, 0, 24_577, 1).is_none());
    /// ```
    pub fn schedule(&self, offset: u32, render: u32, transfer: u32, cadence: u32) -> Option<Slot> {
        if cadence == 0 || self.usable == 0 || self.usable > self.period ||
           offset > self.usable || transfer > self.usable { return None; }
        let ready = offset.checked_add(render)?;
        let late = ready.saturating_sub(self.usable - transfer);
        let need = late / self.period + (late % self.period != 0) as u32;
        let periods = need.max(cadence);
        let start = periods.checked_mul(self.period)?;
        let wait = start.saturating_sub(ready);
        let offset = ready.saturating_sub(start) + transfer;
        Some(Slot { periods, wait, offset })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges() {
        assert!(split(&[0, 0, 0], 2, 0).is_none());
        assert!(split(&[199; 153], 76, 80).is_none());
        assert!(split(&[200], 1, 0).is_none());
        assert!(split(&[], 97, 0).is_none());
        assert!(split(&[], 0, 201).is_none());
        assert_eq!(split(&[], 0, 200).unwrap().cut, 200);
        let p = split(&[0, 199], 1, 200).unwrap();
        assert_eq!(p.cut, 199);
        assert!(p.strip(319, 0, 2, 1, 64).is_none());
        assert!(p.strip(0, 0, 1, 1, 63).is_none());
        assert!(p.strip(0, 0, 1, 0, 65472).is_none());
        assert_eq!(p.strip(0, 0, 16, 0, 65471).unwrap()[0], 65535);
    }
    #[test]
    fn exhaustive_small() {
        for mask in 0..256 {
            let a = [mask & 3, (mask >> 2) & 3, (mask >> 4) & 3, (mask >> 6) & 3];
            for free in 0..=4 {
                for seed in 0u16..=4 {
                    let best = (0..=4).filter(|&p| {
                        let n = a.iter().filter(|&&y| y < p).count() as u16;
                        n <= free && 4 - n <= free
                    }).min_by_key(|&p| seed.abs_diff(p));
                    assert_eq!(split(&a, free, seed).map(|p| p.cut), best);
                }
            }
        }
    }
    #[test]
    fn timing() {
        let w = Window { period: 100, usable: 10 };
        assert_eq!(w.schedule(3, 104, 3, 1).unwrap().offset, 10);
        assert_eq!(w.schedule(3, 105, 3, 1).unwrap().periods, 2);
        assert_eq!(w.schedule(0, 100, 8, 2).unwrap().wait, 100);
        assert!(w.schedule(11, 0, 0, 1).is_none());
        assert!(w.schedule(1, u32::MAX, 1, 1).is_none());
        assert!(w.schedule(0, 5, 1, u32::MAX).is_none());
        assert!(w.schedule(0, 1, 0, 0).is_none());
        assert!(Window { period: 0, usable: 0 }.schedule(0, 0, 0, 1).is_none());
    }
}
/// File de deux tampons en RAM. Lorsque les colonnes d'une vue sont prêtes,
/// utiliser l'attente de sa publication pour préparer la vue suivante.
/// Le processeur suspend le calcul pendant l'envoi vidéo. L'appelant doit
/// isoler les deux listes et inclure toute surcharge dans le budget fourni.
/// Ce modèle ne déclenche aucune interruption et ne touche pas à la VRAM.
///
/// ```
/// use ir68_3d::anchor::{Queue, Window};
/// let mut q = Queue::new(Window::MVS, 0).unwrap();
/// let first = q.push(160_000, 4_000, 1).unwrap();
/// assert_eq!(first.wait, 42_752);
/// // Les 42 752 premiers cycles de la deuxième vue passent avant l'envoi de la première.
/// assert_eq!(q.push(245_000, 4_000, 1).unwrap().periods, 1);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Queue {
    window: Window,
    offset: u32,
    credit: u32,
}

impl Queue {
    /// Position de départ dans la fenêtre courante, après l'éventuel décor.
    pub fn new(window: Window, offset: u32) -> Option<Self> {
        if window.usable == 0 || window.usable > window.period || offset > window.usable {
            return None;
        }
        Some(Self { window, offset, credit: 0 })
    }

    /// Une erreur laisse la file intacte. Aucune avance au-delà de la vue suivante.
    pub fn push(&mut self, render: u32, transfer: u32, cadence: u32) -> Option<Slot> {
        let work = render.saturating_sub(self.credit);
        let slot = self.window.schedule(self.offset, work, transfer, cadence)?;
        self.offset = slot.offset;
        self.credit = slot.wait;
        Some(slot)
    }
}

#[cfg(test)]
mod queue_tests {
    use super::*;
    #[test]
    fn stalls_and_rejection() {
        let w = Window { period: 100, usable: 12 };
        assert!(Queue::new(w, 13).is_none());
        let mut q = Queue::new(w, 0).unwrap();
        assert_eq!(q.push(70, 5, 1).unwrap().wait, 30);
        assert!(q.push(70, 13, 1).is_none());
        assert_eq!(q.push(125, 5, 1).unwrap().offset, 5);
        assert_eq!(q.push(125, 5, 1).unwrap().periods, 2);
        assert_eq!(q.push(10, 5, 1).unwrap().wait, 95);
    }
}


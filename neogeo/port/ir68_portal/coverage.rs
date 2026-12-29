//! Grille de proximité et couverture en profondeur, sans allocation.

/// Cellule d'une grille centrée de 16 × 16 cases de 1 024 unités.
/// Hors de la grille, l'appelant doit revenir au parcours complet.
#[inline(always)]
pub fn cell_16(x: i32, y: i32) -> Option<usize> {
    let cx = (x >> 10) + 8;
    let cy = (y >> 10) + 8;
    if ((cx | cy) as u32) < 16 {
        Some(((cy << 4) + cx) as usize)
    } else {
        None
    }
}

/// Colonnes réellement nécessaires aux tests de profondeur.
/// Un octet par colonne, utilisable également par un noyau assembleur.
#[repr(transparent)]
pub struct DepthColumns<const N: usize>(pub [u8; N]);

impl<const N: usize> DepthColumns<N> {
    pub const fn empty() -> Self {
        Self([0; N])
    }

    /// Ajoute l'intervalle demi-ouvert [left, right[ d'un objet projeté.
    #[inline(always)]
    pub fn include(&mut self, left: i32, right: i32) {
        let start = left.max(0) as usize;
        let end = (right.max(0) as usize).min(N);
        let mut i = start;
        while i < end {
            // Le flux de commandes est également consommé par le 68000.
            // SAFETY: i < end <= N. Une écriture d'octet n'exige aucun alignement.
            unsafe { core::ptr::write_volatile(self.0.as_mut_ptr().add(i), 1) };
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges() {
        assert_eq!(cell_16(-8192,-8192), Some(0));
        assert_eq!(cell_16(-1,-1), Some(119));
        assert_eq!(cell_16(0,0), Some(136));
        assert_eq!(cell_16(8191,8191), Some(255));
        assert_eq!(cell_16(8192,0), None);
        assert_eq!(cell_16(-8193,0), None);
        assert_eq!(cell_16(i32::MAX,i32::MIN), None);
    }
    #[test]
    fn clipping() {
        for a in -3..84 {
            for b in -3..84 {
                let mut m = DepthColumns::<80>::empty();
                m.include(a,b);
                m.include(40,41);
                for i in 0..80 {
                    assert_eq!(m.0[i as usize] != 0, (a <= i && i < b) || i == 40);
                }
            }
        }
        let mut m = DepthColumns::<0>::empty();
        m.include(i32::MIN, i32::MAX);
    }
}


/// Plages contiguës [début, fin[ ayant la même destination visible.
/// Une case égale à `hidden` sépare deux ouvertures, même vers le même secteur.
/// Conserver les bornes verticales et profondeurs par colonne chez l'appelant.
/// Aucune file à dimensionner. Utiliser une clé qui distingue les chemins
/// incompatibles (par exemple deux transformations de caméra différentes).
pub fn visible_runs<T: Copy + Eq>(
    keys: &[T],
    hidden: T,
) -> impl Iterator<Item = (T, core::ops::Range<usize>)> + '_ {
    let mut pos = 0;
    core::iter::from_fn(move || {
        while pos < keys.len() && keys[pos] == hidden {
            pos += 1;
        }
        let key = *keys.get(pos)?;
        let start = pos;
        pos += 1;
        while pos < keys.len() && keys[pos] == key {
            pos += 1;
        }
        Some((key, start..pos))
    })
}

#[test]
fn apertures() {
    assert_eq!(visible_runs(&[], 0u8).next(), None);
    for mut id in 0..3u32.pow(8) {
        let keys = [0; 8].map(|_| {
            let k = (id % 3) as u8;
            id /= 3;
            k
        });
        let mut end = 0;
        let mut recovered = [0; 8];
        for (k, r) in visible_runs(&keys, 0) {
            assert_ne!(k, 0);
            assert!(end <= r.start && r.start < r.end);
            assert!(r.end == keys.len() || keys[r.end] != k);
            end = r.end;
            recovered[r].fill(k);
        }
        assert_eq!(recovered, keys);
    }
}

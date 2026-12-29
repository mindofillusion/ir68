//! Sélection du rendu et contrat de compilation pour les listes de bandes.
//!
//! ```
//! use ir68_3d::stream::{Profile, Route};
//! #[used]
//! #[link_section = ".ir68.stream"]
//! static VIDEO: Profile = Profile::new(256, 2);
//! let mut rows = [25u16; 180];
//! rows[60..120].fill(80);
//! rows[120..].fill(135);
//! assert_eq!(VIDEO.choose(&rows,83).unwrap().route, Route::Buckets);
//! ```
//!
//! Les entrées sont les ordonnées logiques de fragments de 1 à 16 pixels.
//! Le ciel occupe 20 sprites. Réserver les emplacements 21 à 20 + capacité.
//! Une coupe sépare les fenêtres hautes et basses comme dans [crate::anchor].
//! Les routines générées partagent les mêmes choix. La structure ELF est en
//! lecture seule, sans adresse relogeable. Un seul profil par objet.

use crate::anchor::split;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Profile {
    version: u16,
    capacity: u16,
    sky: u16,
    buffers: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u16)]
pub enum Route {
    /// Le total tient sur une ligne.
    Direct = 0,
    /// Séparation des deux groupes, avec déplacement de la coupe si nécessaire.
    Split = 1,
    /// Borne prudente obtenue sur cinq groupes de quatre lignes.
    Buckets = 2,
    /// Mesure exacte de toutes les fenêtres glissantes de seize lignes.
    Exact = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub route: Route,
    /// Coupe à conserver après acceptation de la liste.
    pub cut: u16,
}

impl Profile {
    /// La capacité exclut le ciel. De 1 à 361 colonnes et un ou deux tampons.
    /// Une configuration invalide provoque une erreur en évaluation constante.
    pub const fn new(capacity: u16, buffers: u16) -> Self {
        assert!(capacity > 0 && capacity <= 361 && buffers > 0 && buffers <= 2);
        Self { version: 0x6301, capacity, sky: 20, buffers }
    }
    pub const fn capacity(self) -> u16 { self.capacity }
    pub const fn buffers(self) -> u16 { self.buffers }

    /// Une ligne par colonne après subdivision. Le rendu échoue si les entrées
    /// sont invalides ou si le profil ne sait pas les placer. Une coupe
    /// impossible sur 77 à 152 colonnes conserve l'ancien refus du mode Split.
    /// Au-delà, le calcul spatial conserve les ancrages de la coupe précédente.
    pub fn choose(self, rows: &[u16], previous: u16) -> Option<Plan> {
        if previous > 200 || rows.len() > self.capacity as usize ||
            rows.iter().any(|&y| y >= 200) { return None; }
        if rows.len() <= 76 {
            return Some(Plan {route: Route::Direct, cut: previous});
        }
        if rows.len() <= 152 {
            let plan = split(rows, 76, previous)?;
            return Some(Plan {route: Route::Split, cut: plan.cut});
        }
        let mut coarse = [0u16; 56];
        let top = |y: u16| (24 + y - if y < previous {15} else {0}) as usize;
        for &y in rows { coarse[(top(y) - 1) / 4] += 1; }
        if fits(&coarse, 5) { return Some(Plan {route: Route::Buckets, cut: previous}); }
        let mut counts = [0u16; 224];
        for &y in rows { counts[top(y)] += 1; }
        if fits(&counts, 16) { Some(Plan {route: Route::Exact, cut: previous}) } else { None }
    }
}

fn fits(counts: &[u16], width: usize) -> bool {
    let mut total = 0u16;
    for (i, &v) in counts.iter().enumerate() {
        if i >= width { total -= counts[i - width]; }
        total += v;
        if total > 76 { return false; }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    const P: Profile = Profile::new(361, 2);
    #[test]
    fn small() {
        assert_eq!(core::mem::size_of::<Profile>(), 8);
        assert_eq!(P.choose(&[], 83).unwrap().route, Route::Direct);
        assert!(P.choose(&[200], 83).is_none());
        assert!(P.choose(&[0], 201).is_none());
        assert!(P.choose(&[10; 77], 83).is_none());
        let mut y = [82; 152];
        y[76..].fill(83);
        assert_eq!(P.choose(&y, 84), Some(Plan {route: Route::Split, cut: 83}));
    }
    #[test]
    fn dense() {
        let mut a = [0; 153];
        a[76..152].fill(16);
        a[152] = 100;
        assert_eq!(P.choose(&a, 83).unwrap().route, Route::Exact);
        a[76] = 15;
        assert!(P.choose(&a, 83).is_none());
        a[76..152].fill(40);
        assert_eq!(P.choose(&a, 83).unwrap().route, Route::Buckets);
        assert!(Profile::new(152, 1).choose(&a, 83).is_none());
    }
    #[test]
    fn full() {
        let mut a = [0; 361];
        for (i,y) in a.iter_mut().enumerate() { *y = (i / 76 * 40) as u16; }
        assert!(P.choose(&a, 83).is_some());
        assert!(P.choose(&[0;362], 83).is_none());
        assert!(P.choose(&[199;361], 200).is_none());
    }
}

//! Palettes de sprites et conversion RVB sur l'hôte.
//!
//! La table de transfert provient du périphérique ou de l'émulateur
//! mesuré. Les 32 premières entrées correspondent à la luminosité normale,
//! les 32 dernières au bit sombre. L'ombrage global est désactivé.
//!
//! ```
//! use ir68_3d::palette::{Bank, Ink, Transfer};
//! let lut = Transfer(core::array::from_fn(|i| ((i % 32)*8) as u8));
//! let red = lut.nearest([248, 0, 0]);
//! assert_eq!(red, 0x4f00);
//! let p = Ink::new(&[red, 0]).unwrap();
//! let mut bank = Bank::new(16, 224).unwrap();
//! let first = bank.assign(&[p, p]).unwrap();
//! assert_eq!(first.slots, [16, 16]);
//! assert_eq!(first.writes, [(257, red), (258, 0)]);
//! assert!(bank.assign(&[p]).unwrap().writes.is_empty());
//! ```
use std::vec::Vec;
use std::vec;
use std::collections::BTreeMap;

/// Réponse d'un canal en fonction du code sur cinq bits et du bit sombre.
pub struct Transfer(pub [u8; 64]);

impl Transfer {
    /// Décomposer le mot de palette de la NeoGeo.
    pub fn rgb(&self, word: u16) -> [u8; 3] {
        let w = word as usize;
        core::array::from_fn(|i| {
            let code = ((w >> (8 - 4*i)) & 15)*2 + ((w >> (14-i)) & 1);
            self.0[code + ((w >> 15)*32)]
        })
    }

    /// Minimiser la somme des carrés des différences de canaux. Le bit
    /// sombre est commun aux trois canaux. En cas d'égalité, garder
    /// la luminosité normale puis le premier code de chaque canal.
    pub fn nearest(&self, rgb: [u8; 3]) -> u16 {
        let mut best = (u32::MAX, 0);
        for dark in 0..2 {
            let mut cost = 0;
            let mut word = (dark as u16) << 15;
            for (i, c) in rgb.into_iter().enumerate() {
                let (d, code) = (0..32).map(|k| {
                    let err = self.0[dark*32 + k].abs_diff(c) as u32;
                    (err*err, k as u16)
                }).min().unwrap();
                cost += d;
                word |= (code & 1) << (14-i) | (code >> 1) << (8-i*4);
            }
            if cost < best.0 { best = (cost, word); }
        }
        best.1
    }
}

/// Entrées opaques consécutives de 1 à 15. Un noir opaque est valide.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Ink {
    words: [u16; 15],
    n: u8,
}

impl Ink {
    /// Index zéro implicite et transparent. Une liste vide signifie
    /// que l'objet n'utilise aucune couleur.
    pub fn new(words: &[u16]) -> Option<Self> {
        if words.len() > 15 { return None; }
        let mut p = Self::default();
        p.words[..words.len()].copy_from_slice(words);
        p.n = words.len() as u8;
        Some(p)
    }
}

/// Les écritures sont triées par adresse en mots depuis le début de la
/// banque de palettes. Les indices correspondent à l'ordre de la demande.
pub struct Changes {
    pub slots: Vec<u8>,
    pub writes: Vec<(u16, u16)>,
}

#[derive(Default, Clone)]
struct Slot {
    saved: Ink,
    valid: u8,
    last: u64,
}

/// Cache persistant de palettes. Après un changement de banque physique
/// ou une écriture extérieure, repartir d'une banque vide.
pub struct Bank {
    first: u8,
    slots: Vec<Slot>,
    tick: u64,
}

impl Bank {
    /// Réserver un intervalle sans inclure la palette 255 qui contient
    /// notamment la couleur de fond à l'entrée 15.
    pub fn new(first: u8, count: u8) -> Option<Self> {
        if count == 0 || first as u16 + count as u16 > 255 { return None; }
        Some(Self { first, slots: vec![Slot::default(); count as usize], tick: 0 })
    }

    /// Protéger d'abord les correspondances exactes, puis réutiliser les
    /// emplacements qui demandent le moins de mots modifiés. En cas
    /// d'égalité, préférer le plus ancien. Un échec laisse la banque intacte.
    /// Appliquer toute la liste retournée avant la demande suivante.
    pub fn assign(&mut self, requested: &[Ink]) -> Option<Changes> {
        let mut map = BTreeMap::new();
        let mut keys = Vec::new();
        for &p in requested {
            if p.n != 0 && map.insert(p, usize::MAX).is_none() { keys.push(p); }
        }
        if keys.len() > self.slots.len() { return None; }
        self.tick = self.tick.checked_add(1)?;
        for (i, s) in self.slots.iter_mut().enumerate() {
            if let Some(place) = map.get_mut(&s.saved) {
                if *place == usize::MAX {
                    *place = i;
                    s.last = self.tick;
                }
            }
        }
        let mut writes = Vec::new();
        for p in keys {
            if map[&p] != usize::MAX { continue; }
            let n = p.n as usize;
            let (idx, _) = self.slots.iter().enumerate()
                .filter(|(_, s)| s.last != self.tick)
                .min_by_key(|(_, s)| {
                    let cost = (0..n).filter(|&j| j >= s.valid as usize || s.saved.words[j] != p.words[j]).count();
                    (cost, s.last)
                }).unwrap();
            let slot = &mut self.slots[idx];
            for j in 0..n {
                if j >= slot.valid as usize || slot.saved.words[j] != p.words[j] {
                    writes.push((((self.first as usize+idx)*16 + j+1) as u16, p.words[j]));
                }
            }
            slot.last = self.tick;
            slot.valid = p.n;
            slot.saved = p;
            map.insert(p, idx);
        }
        writes.sort_unstable();
        let slots = requested.iter().map(|p| if p.n==0 {self.first} else {self.first+map[p] as u8}).collect();
        Some(Changes { slots, writes })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn guarded() {
        assert!(Bank::new(255,1).is_none() && Bank::new(16,0).is_none());
        assert!(Ink::new(&[1;16]).is_none());
        let mut b=Bank::new(253,2).unwrap();
        let p=Ink::new(&[1,2,3]).unwrap();
        let q=Ink::new(&[1,5,3]).unwrap();
        let r=Ink::new(&[1,5,6]).unwrap();
        let a=b.assign(&[p,q]).unwrap();
        assert_eq!(a.slots,[253,254]);
        assert!(b.assign(&[q,p,r]).is_none());
        assert!(b.assign(&[q,p]).unwrap().writes.is_empty());
        let a=b.assign(&[r,p]).unwrap();
        assert_eq!(a.writes,[(254*16+3,6)]);
        assert_eq!(a.slots,[254,253]);
        assert!(b.assign(&[Ink::default()]).unwrap().writes.is_empty());
    }
    #[test]
    fn minimum() {
        let l=Transfer(core::array::from_fn(|i| ((i%32)*8+i/32*3) as u8));
        for rgb in [[2,3,4],[32,255,170],[180,15,101],[238,2,1]] {
            let cost=|w| l.rgb(w).into_iter().zip(rgb)
                .map(|(a,b)| (a.abs_diff(b) as u32).pow(2)).sum::<u32>();
            assert_eq!(cost(l.nearest(rgb)),(0..=65535).map(cost).min().unwrap());
        }
    }
}

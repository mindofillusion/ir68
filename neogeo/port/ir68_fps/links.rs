//! Listes de commandes sur une grille. Les adresses sont exprimées en
//! octets depuis le début de la carte. Ne jamais interpréter des données
//! situées après la fin exclusive fournie par le générateur.
use crate::triggers::Entry;

/// Plage de paires (opération, destination), deux mots par commande.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Span {
    start: u16,
    count: u16,
}
impl Span {
    pub const EMPTY: Self = Self { start: 0, count: 0 };
    /// Les branches sont séparées par un mot. Une branche dont l'offset
    /// vaut zéro est absente. `prefix` est la longueur de l'en-tête en octets.
    #[inline(always)]
    pub fn from_entry(e: &Entry, reverse: bool, prefix: u16, limit: u16) -> Self {
        let start = if reverse { e[2] } else { e[1] };
        let end = if !reverse && e[2] != 0 {
            e[2].saturating_sub(2)
        } else {
            e[3]
        };
        if start == 0
            || e[3] > limit
            || end > e[3]
            || end <= start
            || (start | prefix) & 1 != 0
            || end - start <= prefix
        {
            return Self::EMPTY;
        }
        let bytes = end - start - prefix;
        if bytes & 3 != 0 {
            return Self::EMPTY;
        }
        Self {
            start: start + prefix,
            count: bytes >> 2,
        }
    }
    #[inline(always)]
    pub const fn len(self) -> u16 {
        self.count
    }
    #[inline(always)]
    pub const fn is_empty(self) -> bool {
        self.count == 0
    }
    /// Zéro en cas d'indice invalide. L'offset zéro n'est jamais une commande.
    #[inline(always)]
    pub const fn address(self, index: u16) -> u16 {
        if index >= self.count {
            0
        } else {
            self.start + 4 * index
        }
    }
    #[inline(always)]
    pub fn cycle(self, index: u16, previous: bool) -> u16 {
        cycle(self.count, index, previous)
    }
}
/// Navigation circulaire dans un sélecteur. Une liste vide renvoie zéro.
#[inline(always)]
pub fn cycle(count: u16, index: u16, previous: bool) -> u16 {
    if count == 0 || index >= count {
        return 0;
    }
    if previous {
        if index == 0 {
            count - 1
        } else {
            index - 1
        }
    } else if index + 1 == count {
        0
    } else {
        index + 1
    }
}

/// Décomposer une commande dont la valeur tient dans l'octet haut. Le bit
/// de signe du code bas est réservé aux terminateurs. Le consommateur choisit
/// les opérations qu'il accepte et le nombre d'octets de terrain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Effect {
    pub code: u8,
    pub value: u8,
    pub target: u16,
}
impl Effect {
    #[inline(always)]
    pub const fn decode(word: u16, target: u16, limit: u16) -> Option<Self> {
        if word & 128 != 0 || target >= limit {
            return None;
        }
        Some(Self {
            code: word as u8,
            value: (word >> 8) as u8,
            target,
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paired() {
        let e = [50, 100, 110, 122];
        let f = Span::from_entry(&e, false, 0, 124);
        assert_eq!(f.len(), 2);
        assert_eq!(f.address(1), 104);
        assert_eq!(f.address(2), 0);
        let b = Span::from_entry(&e, true, 0, 124);
        assert_eq!(b.len(), 3);
        assert_eq!(b.address(2), 118);
        assert_eq!(b.address(3), 0);
        assert_eq!(b.cycle(0, true), 2);
        assert_eq!(b.cycle(2, false), 0);
        assert_eq!(b.cycle(1, false), 2);
        assert_eq!(b.cycle(2, true), 1);
        assert_eq!(b.cycle(65535, false), 0);
    }
    #[test]
    fn header() {
        let e = [5, 320, 0, 330];
        let f = Span::from_entry(&e, false, 2, 330);
        assert_eq!(f.len(), 2);
        assert_eq!(f.address(1), 326);
        assert!(Span::from_entry(&e, true, 0, 330).is_empty());
        assert_eq!(Span::EMPTY.cycle(0, true), 0);
    }
    #[test]
    fn invalid() {
        for e in [
            [0, 0, 0, 10],
            [0, 2, 0, 12],
            [0, 4, 0, 2],
            [0, 5, 0, 9],
            [0, 4, 20, 8],
            [0, 4, 0, 65534],
            [0, 2, 4, 6],
        ] {
            assert!(Span::from_entry(&e, false, 0, 1024).is_empty(), "{e:?}")
        }
        for h in [1, 4, 65535] {
            assert!(Span::from_entry(&[0, 2, 0, 6], false, h, 6).is_empty());
        }
    }
    #[test]
    fn extremes() {
        let e = [0, 2, 0, 65534];
        let s = Span::from_entry(&e, false, 0, 65534);
        assert_eq!(s.len(), 16383);
        assert_eq!(s.address(16382), 65530);
        assert_eq!(s.address(65535), 0);
    }
    #[test]
    fn decoding() {
        for word in 0..=u16::MAX {
            let d = Effect::decode(word, 32767, 32768);
            assert_eq!(d.is_some(), word & 128 == 0);
            if let Some(v) = d {
                assert_eq!(word, (v.value as u16) << 8 | v.code as u16);
            }
            assert_eq!(Effect::decode(word, 32768, 32768), None);
        }
    }
}

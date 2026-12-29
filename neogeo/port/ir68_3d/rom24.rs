//! Tables de données déplaçables sur le bus 24 bits du MC68000.
//!
//! Les adresses sont exprimées en octets. L'origine est choisie par le format
//! de la table, sans le biais PC des instructions de branchement. Le type
//! vérifie la largeur, pas la présence d'une ROM à cette adresse.
//!
//! ```
//! use ir68_3d::rom24::{Address, Table};
//! let base = Address::new(0x10_000).unwrap();
//! let tile = Address::new(0x10_024).unwrap();
//! let offsets = Table::encode(base, [tile, base]).unwrap();
//! let moved = Address::new(0x23_000).unwrap();
//! assert_eq!(offsets.get(moved, 0).unwrap().raw(), 0x23_024);
//! ```

/// Adresse physique canonique comprise entre 0 et 0xFF_FFFF inclus.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(transparent)]
pub struct Address(u32);

impl Address {
    /// Refuse les bits hauts au lieu de les masquer.
    #[inline(always)]
    pub const fn new(value: u32) -> Option<Self> {
        if value <= 0xff_ffff { Some(Self(value)) } else { None }
    }

    /// Adresse en octets sur le bus.
    #[inline(always)]
    pub const fn raw(self) -> u32 {
        self.0
    }

    /// Extension signée d'un opérande d'adresse absolue courte sur 24 bits.
    #[inline(always)]
    pub const fn from_word(word: u16) -> Self {
        Self((word as i16 as u32) & 0xff_ffff)
    }

    /// Les fenêtres absolues courtes sont 000000..007FFF et FF8000..FFFFFF.
    #[inline(always)]
    pub const fn absolute_word(self) -> Option<u16> {
        let word = self.0 as u16;
        if Self::from_word(word).0 == self.0 { Some(word) } else { None }
    }

    /// Déplacement signé en octets depuis cette base. Aucun bouclage du bus.
    #[inline(always)]
    pub const fn offset_to(self, target: Self) -> Option<i16> {
        let delta = target.0 as i32 - self.0 as i32;
        if delta < i16::MIN as i32 || delta > i16::MAX as i32 {
            None
        } else {
            Some(delta as i16)
        }
    }

    /// Résout un déplacement sans franchir les extrémités du bus.
    #[inline(always)]
    pub const fn resolve(self, offset: i16) -> Option<Self> {
        Self::new((self.0 as i32 + offset as i32) as u32)
    }
}

/// N déplacements signés sur 16 bits, sans pointeur ni allocation.
/// Les mots sont en ordre natif. Employer `to_be_bytes` pour exporter sur PC.
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Table<const N: usize>([i16; N]);

impl<const N: usize> Table<N> {
    /// Construit la table ou retourne l'index de la première cible hors portée.
    #[inline(always)]
    pub const fn encode(base: Address, targets: [Address; N]) -> Result<Self, usize> {
        let mut words = [0; N];
        let mut i = 0;
        while i < N {
            words[i] = match base.offset_to(targets[i]) {
                Some(delta) => delta,
                None => return Err(i),
            };
            i += 1;
        }
        Ok(Self(words))
    }

    /// Charge les mots déjà décodés d'une table ROM.
    #[inline(always)]
    pub const fn from_words(words: [i16; N]) -> Self {
        Self(words)
    }

    /// Expose les déplacements pour la sérialisation.
    #[inline(always)]
    pub const fn words(&self) -> &[i16; N] {
        &self.0
    }

    /// Refuse un index absent ou une adresse hors du bus après déplacement.
    #[inline(always)]
    pub const fn get(&self, base: Address, index: usize) -> Option<Address> {
        if index >= N { None } else { base.resolve(self.0[index]) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_windows() {
        for word in 0..=u16::MAX {
            let addr = Address::from_word(word);
            assert_eq!(addr.absolute_word(), Some(word));
            assert_eq!(addr.raw(), if word < 0x8000 { word as u32 } else { 0xff0000 | word as u32 });
        }
        for raw in [0x8000, 0xffff, 0x10000, 0xff7fff] {
            assert_eq!(Address(raw).absolute_word(), None);
        }
        assert!(Address::new(0x1000000).is_none());
    }

    #[test]
    fn relative_limits() {
        let base = Address(0x10000);
        for delta in i16::MIN..=i16::MAX {
            assert_eq!(base.offset_to(base.resolve(delta).unwrap()), Some(delta));
        }
        assert_eq!(base.offset_to(Address(0x7fff)), None);
        assert_eq!(base.offset_to(Address(0x18000)), None);
        assert_eq!(Address(0).resolve(-1), None);
        assert_eq!(Address(0xffffff).resolve(1), None);
        assert_eq!(Address(0xffffff).offset_to(Address(0)), None);
    }

    #[test]
    fn table_moves_with_data() {
        const BASE: Address = Address(0x10000);
        const RECORD: Result<Table<2>, usize> =
            Table::encode(BASE, [Address(0x8000), Address(0x17fff)]);
        let table = RECORD.unwrap();
        assert_eq!(core::mem::size_of_val(&table), 4);
        assert_eq!(table.words(), &[-32768, 32767]);
        assert_eq!(table.get(Address(0x20000), 0), Some(Address(0x18000)));
        assert_eq!(table.get(Address(0x20000), 1), Some(Address(0x27fff)));
        assert_eq!(table.get(Address(0), 0), None);
        assert_eq!(table.get(BASE, 2), None);
        assert_eq!(Table::encode(BASE, [BASE, Address(0x18000)]), Err(1));
        assert_eq!(Table::from_words([]).get(BASE, 0), None);
    }
}

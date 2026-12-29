//! Équipement persistant pour un parcours découpé en niveaux.
//! Les clés et événements de carte restent hors du point de reprise.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loadout<const N: usize> {
    pub health: u16,
    pub selected: u16,
    pub unlocked: u16,
    pub parts: u16,
    pub stock: [u16; N],
}
impl<const N: usize> Loadout<N> {
    /// Capture par valeur. L'emplacement zéro représente les mains vides.
    /// Les masques disposent de seize bits, indexés comme le tableau de réserves.
    #[inline(always)]
    pub fn enter(
        health: u16,
        cap: u16,
        selected: u16,
        unlocked: u16,
        parts: u16,
        stock: [u16; N],
    ) -> Self {
        let selected =
            if (selected as usize) < N && selected < 16 && unlocked & (1u16 << selected) != 0 {
                selected
            } else {
                0
            };
        Self {
            health: health.min(cap),
            selected,
            unlocked,
            parts,
            stock,
        }
    }
    #[inline(always)]
    pub fn ammo(&self) -> u16 {
        if self.selected != 0 && (self.selected as usize) < N {
            unsafe { *self.stock.get_unchecked(self.selected as usize) }
        } else {
            0
        }
    }
}
/// Sélection circulaire sur un masque de 16 emplacements au plus.
/// L'emplacement zéro reste disponible. Un indice invalide repart de zéro.
#[inline(always)]
pub fn cycle<const N: usize>(selected: u16, unlocked: u16, reverse: bool) -> u16 {
    let limit = N.min(16) as u16;
    if limit <= 1 || selected >= limit {
        return 0;
    }
    let mut slot = selected;
    loop {
        if reverse {
            slot = if slot == 0 { limit - 1 } else { slot - 1 };
        } else {
            slot += 1;
            if slot == limit {
                return 0;
            }
        }
        if slot == 0 || unlocked & (1u16 << slot) != 0 {
            return slot;
        }
    }
}

#[test]
fn cycle_both_directions() {
    for mask in 0..128 {
        for i in 0..7 {
            let f = cycle::<7>(i, mask, false);
            let b = cycle::<7>(i, mask, true);
            assert!(f == 0 || mask & (1 << f) != 0);
            assert!(b == 0 || mask & (1 << b) != 0);
            if i == 0 || mask & (1 << i) != 0 {
                assert_eq!(cycle::<7>(f, mask, true), i);
                assert_eq!(cycle::<7>(b, mask, false), i);
            }
        }
    }
    assert_eq!(cycle::<0>(0, 65535, true), 0);
    assert_eq!(cycle::<17>(0, 0x8000, true), 15);
    assert_eq!(cycle::<7>(u16::MAX, 0, true), 0);
}

/// Comptage borné pour une carte qui contient au plus une pièce unique.
/// Une reprise depuis le même inventaire ne peut pas doubler sa contribution.
#[inline(always)]
pub fn single_part(entry: u16, required: u16) -> u16 {
    if entry < required {
        entry + 1
    } else {
        required
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn carry() {
        let mut stock = [0, 5, 7];
        let saved = Loadout::enter(505, 500, 2, 6, 2, stock);
        stock[2] = 0;
        assert_eq!(saved.health, 500);
        assert_eq!(saved.ammo(), 7);
        assert_eq!(saved.stock[2], 7);
        assert_ne!(saved.stock, stock);
    }
    #[test]
    fn unowned() {
        for n in [0, 2, 3, 16, 65535] {
            let s = Loadout::enter(70, 500, n, 2, 0, [0, 3, 9]);
            assert_eq!(s.selected, 0);
            assert_eq!(s.ammo(), 0);
            assert_eq!(s.health, 70);
        }
        assert_eq!(Loadout::enter(5, 15, 0, 0, 0, []).ammo(), 0);
    }
    #[test]
    fn at_most_one() {
        assert_eq!(single_part(2, 6), 3);
        assert_eq!(single_part(6, 6), 6);
        assert_eq!(single_part(65535, 65535), 65535);
    }
}

/// Cherche l'arme alimentée suivante, sans modifier les réserves.
/// Le zéro est réservé à la mêlée. Zéro en sortie signifie qu'aucune
/// arme possédée n'est chargée. La sélection actuelle est visitée en dernier.
#[inline(never)]
pub fn cycle_ready<const N: usize>(
    selected: u16,
    unlocked: u16,
    stock: &[u16; N],
    reverse: bool,
) -> u16 {
    let len = N.min(16) as u16;
    if len <= 1 { return 0; }
    let mut at = if selected < len { selected } else { 0 };
    for _ in 1..len {
        if reverse {
            at = if at <= 1 { len - 1 } else { at - 1 };
        } else {
            at = if at + 1 >= len { 1 } else { at + 1 };
        }
        // Chaque branche ci-dessus produit 1 <= at < len <= N.
        if unlocked & (1u16 << at) != 0 && unsafe { *stock.get_unchecked(at as usize) } != 0 {
            return at;
        }
    }
    0
}

#[test]
fn ready_masks() {
    for owned in 0..128u16 {
        for supplied in 0..128u16 {
            let stock: [u16;7] = core::array::from_fn(|i| (supplied >> i) & 1);
            for slot in 0..7 {
                for reverse in [false,true] {
                    let mut expected = 0;
                    for k in 1..=7 {
                        let j = if reverse {(slot + 7 - k) % 7} else {(slot + k) % 7};
                        if j > 0 && (1<<j) & owned & supplied != 0 {
                            expected = j;
                            break;
                        }
                    }
                    assert_eq!(cycle_ready(slot,owned,&stock,reverse),expected);
                }
            }
        }
    }
}
#[test]
fn ready_edges() {
    assert_eq!(cycle_ready(0,65535,&[],false),0);
    assert_eq!(cycle_ready(0,65535,&[99],true),0);
    assert_eq!(cycle_ready(65535,65535,&[1;18],true),15);
    assert_eq!(cycle_ready(0,1,&[1;18],false),0);
    assert_eq!(cycle_ready(1,2,&[0,255],true),1);
}


//! Index immuable de déclencheurs, préparé à la compilation de la carte.
//! Un enregistrement contient la clé locale, les offsets aller et retour et
//! la limite exclusive du bloc. Un offset nul indique une action absente.
pub type Entry = [u16; 4];

/// Les entrées doivent être triées par clé et sans doublon. Le producteur
/// choisit comment départager les doublons avant de construire la tranche.
#[inline(always)]
pub fn find(entries: &[Entry], key: u16, reverse: bool) -> u16 {
    if let Some(e) = lookup(entries, key) {
        let at = if reverse { e[2] } else { e[1] };
        if at < e[3] {
            return at;
        }
    }
    0
}

/// Même recherche binaire que `find`, avec les deux bornes de la liste.
#[inline(always)]
pub fn lookup(entries: &[Entry], key: u16) -> Option<&Entry> {
    let (mut lo, mut hi) = (0, entries.len());
    while lo < hi {
        let mid = lo + ((hi - lo) >> 1);
        // mid est dans [lo, hi[ et hi ne peut que décroître.
        let e = unsafe { entries.get_unchecked(mid) };
        if e[0] == key {
            return Some(e);
        }
        if e[0] < key {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gaps_and_bounds() {
        let a = [[0, 10, 12, 14], [27, 18, 0, 20], [65535, 24, 26, 28]];
        for k in 0..=u16::MAX {
            for r in [true, false] {
                assert_eq!(
                    find(&a, k, r),
                    a.iter()
                        .find(|e| e[0] == k)
                        .map_or(0, |e| e[1 + r as usize])
                );
            }
        }
        assert_eq!(find(&[], 0, false), 0);
    }
    #[test]
    fn empty_and_outside() {
        let e = [[9, 22, 22, 22], [10, 32, 40, 36]];
        assert_eq!(find(&e, 9, false), 0);
        assert_eq!(find(&e, 9, true), 0);
        assert_eq!(find(&e, 10, true), 0);
        assert_eq!(find(&e, 10, false), 32);
    }
}

//! Sélection stable des N objets les plus proches sans déplacer leurs coordonnées.
//! Une entrée occupe quatre octets. L'identifiant est libre, y compris à profondeur égale.
#[repr(transparent)]
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Ranked(u32);

impl Ranked {
    #[inline(always)]
    pub const fn depth(self) -> u16 {
        (self.0 >> 16) as u16
    }
    #[inline(always)]
    pub const fn id(self) -> u16 {
        self.0 as u16
    }
}

/// Insérer dans le préfixe trié de `slots`, en écartant le plus éloigné si besoin.
/// Initialiser `count` à zéro. En cas d'égalité, garder l'ordre d'arrivée.
/// Le retour indique si l'objet entre dans la sélection.
#[inline(always)]
pub fn retain<const N: usize>(
    slots: &mut [Ranked; N],
    count: &mut usize,
    depth: u16,
    id: u16,
) -> bool {
    let n = (*count).min(N);
    if N == 0 || (n == N && slots[N - 1].depth() <= depth) {
        return false;
    }
    let mut j = n.min(N - 1);
    // j est borné par N-1 et décroît strictement, sans débordement.
    unsafe {
        while j != 0 {
            let prev = *slots.get_unchecked(j - 1);
            if prev.depth() <= depth {
                break;
            }
            *slots.get_unchecked_mut(j) = prev;
            j -= 1;
        }
        *slots.get_unchecked_mut(j) = Ranked(((depth as u32) << 16) | id as u32);
    }
    *count = (n + 1).min(N);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    fn check<const N: usize>() {
        let mut a = [Ranked::default(); N];
        let mut n = 0;
        let mut expected = [(0u16, 0u16); 128];
        for i in 0..128 {
            let d = match i % 5 {
                0 => 65535,
                1 => 0,
                2 => 77,
                _ => ((i * 179) % 101) as u16,
            };
            let id = 65535 - i as u16;
            let position = expected[..i].partition_point(|x| x.0 <= d);
            expected.copy_within(position..i, position + 1);
            expected[position] = (d, id);
            assert_eq!(retain(&mut a, &mut n, d, id), position < N);
            assert_eq!(n, N.min(i + 1));
            for j in 0..n {
                assert_eq!((a[j].depth(), a[j].id()), expected[j]);
            }
        }
    }
    #[test]
    fn stable_with_overflow() {
        check::<1>();
        check::<12>();
        check::<128>();
    }
    #[test]
    fn no_slots() {
        check::<0>();
    }
}

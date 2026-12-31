//! Deux banques circulaires d'intersections et de cellules visibles.
//! La carte, les portes et la table de rayons appartiennent à l'appelant.
use crate::{view::Pose, Hit, Sight};

#[derive(Clone, Copy)]
struct Entry<const R: usize, const C: usize> {
    key: Pose,
    hits: [Hit; R],
    cells: [u16; C],
    count: u16,
}

impl<const R: usize, const C: usize> Entry<R, C> {
    const EMPTY: Self = Self {
        key: Pose { x: 0, y: 0, angle: 0 },
        hits: [Hit { depth: 0, u: 0, edge: 0, face: 0 }; R],
        cells: [0; C],
        count: 0,
    };
}

struct Bank<const R: usize, const C: usize, const N: usize> {
    entries: [Entry<R, C>; N],
    used: usize,
    next: usize,
}

impl<const R: usize, const C: usize, const N: usize> Bank<R, C, N> {
    const fn new() -> Self {
        Self { entries: [Entry::EMPTY; N], used: 0, next: 0 }
    }

    fn clear(&mut self) {
        self.used = 0;
        self.next = 0;
    }

    #[inline(always)]
    fn find(&self, key: Pose) -> Option<usize> {
        let mut i = 0;
        while i < self.used {
            // Le préfixe utilisé est borné par N dans store.
            if unsafe { self.entries.get_unchecked(i).key } == key { return Some(i); }
            i += 1;
        }
        None
    }

    fn store(&mut self, key: Pose, hits: &[Hit; R], cells: &[u16]) -> bool {
        if N == 0 || cells.len() > C || cells.len() >= 128 { return false; }
        let i = match self.find(key) {
            Some(i) => i,
            None => {
                let i = self.next;
                self.next = if i + 1 == N { 0 } else { i + 1 };
                self.used = self.used.max(i + 1);
                i
            }
        };
        // find renvoie un indice du préfixe, next reste dans 0..N pour N > 0.
        let e = unsafe { self.entries.get_unchecked_mut(i) };
        e.key = key;
        e.hits = *hits;
        // cells.len() <= C, la source est le Sight distinct du cache.
        unsafe { core::ptr::copy_nonoverlapping(cells.as_ptr(), e.cells.as_mut_ptr(), cells.len()); }
        e.count = cells.len() as u16;
        true
    }

    fn recall(&self, key: Pose, sight: &mut Sight) -> Option<&[Hit; R]> {
        // find ne renvoie que des entrées écrites et count ne dépasse jamais C.
        let e = unsafe { self.entries.get_unchecked(self.find(key)?) };
        sight.clear();
        let mut i = 0;
        while i < e.count as usize {
            sight.insert(unsafe { *e.cells.get_unchecked(i) } as usize);
            i += 1;
        }
        Some(&e.hits)
    }
}

/// R rayons, C cellules par vue, A et B places selon le bit de cap choisi.
/// Le masque 2 sépare les caps multiples de quatre de leurs demi-pas.
/// Réserver en RAM persistante, jamais comme grande variable locale sur 68000.
pub struct RayCache<const R: usize, const C: usize, const A: usize, const B: usize> {
    primary: Bank<R, C, A>,
    secondary: Bank<R, C, B>,
    mask: u8,
    generation: u32,
}

impl<const R: usize, const C: usize, const A: usize, const B: usize> RayCache<R, C, A, B> {
    pub const fn new(mask: u8) -> Self {
        Self { primary: Bank::new(), secondary: Bank::new(), mask, generation: 0 }
    }

    pub fn invalidate(&mut self) {
        self.primary.clear();
        self.secondary.clear();
    }

    /// Une mutation invalide les deux banques, sans effacer les grands tableaux.
    fn update(&mut self, generation: u32) {
        if generation != self.generation {
            self.invalidate();
            self.generation = generation;
        }
    }

    /// Refus sans troncature si la vue dépasse le budget ou si Sight est saturé.
    pub fn store(&mut self, generation: u32, key: Pose, hits: &[Hit; R], sight: &Sight) -> bool {
        self.update(generation);
        if key.angle & self.mask == 0 {
            self.primary.store(key, hits, sight.iter())
        } else {
            self.secondary.store(key, hits, sight.iter())
        }
    }

    /// Un échec laisse la liste de l'appelant intacte. La vider avant le DDA.
    pub fn recall(&mut self, generation: u32, key: Pose, sight: &mut Sight) -> Option<&[Hit; R]> {
        self.update(generation);
        if key.angle & self.mask == 0 {
            self.primary.recall(key, sight)
        } else {
            self.secondary.recall(key, sight)
        }
    }
}

//! Trois sélections indépendantes. Les identifiants restent dans l'ordre du jeu.
#[derive(Clone, Copy)]
pub struct Roles {
    pub visible: bool,
    pub simulate: bool,
    pub target: bool,
}

pub struct List<const N: usize> {
    ids: [u16; N],
    count: usize,
    overflow: bool,
}

impl<const N: usize> List<N> {
    pub const fn new() -> Self {
        Self { ids: [0; N], count: 0, overflow: false }
    }

    #[inline(always)]
    pub fn clear(&mut self) {
        self.count = 0;
        self.overflow = false;
    }

    #[inline(always)]
    pub fn push(&mut self, id: u16) {
        if self.count < N {
            // count < N est vérifié avant écriture.
            unsafe { *self.ids.get_unchecked_mut(self.count) = id; }
            self.count += 1;
        } else {
            self.overflow = true;
        }
    }

    /// None exige de reparcourir les acteurs pour ce rôle. Ne jamais utiliser
    /// un préfixe tronqué pour décider d'un tir ou de l'activation d'une zone.
    #[inline(always)]
    pub fn complete(&self) -> Option<&[u16]> {
        // Seul push augmente count et le borne par N.
        if self.overflow { None } else { Some(unsafe { self.ids.get_unchecked(..self.count) }) }
    }
}

pub struct Candidates<const V: usize, const S: usize, const T: usize> {
    pub visible: List<V>,
    pub simulation: List<S>,
    pub targets: List<T>,
}

impl<const V: usize, const S: usize, const T: usize> Candidates<V, S, T> {
    pub const fn new() -> Self {
        Self { visible: List::new(), simulation: List::new(), targets: List::new() }
    }

    /// Un seul parcours pour le pas de simulation.
    #[inline(always)]
    pub fn rebuild(&mut self, actors: u16, mut classify: impl FnMut(u16) -> Roles) {
        self.visible.clear();
        self.simulation.clear();
        self.targets.clear();
        for id in 0..actors {
            let roles = classify(id);
            if roles.visible { self.visible.push(id); }
            if roles.simulate { self.simulation.push(id); }
            if roles.target { self.targets.push(id); }
        }
    }

    /// Une vue intermédiaire ne remplace ni les cibles ni les acteurs actifs.
    #[inline(always)]
    pub fn preview(&mut self, actors: u16, mut visible: impl FnMut(u16) -> bool) {
        self.visible.clear();
        for id in 0..actors {
            if visible(id) { self.visible.push(id); }
        }
    }
}

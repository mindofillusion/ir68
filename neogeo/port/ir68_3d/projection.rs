//! Projection bornée et mémorisation par vue, sans allocation.
//!
//! Chaque indice doit décrire un seul point dans une vue. Utiliser un cache
//! par instance active et changer de vue si la caméra ou les points changent.
//! Une paire miroir partage une rotation, mais ses projections ont deux indices.
//!
//! ```
//! use ir68_3d::projection::{project, ViewCache};
//! let mut cache = ViewCache::<_, 32>::new(None);
//! let a = cache.resolve(4, || project([32, -16, 512]).ok());
//! assert_eq!(a, Some(Some([16, -8])));
//! assert_eq!(cache.resolve(4, || unreachable!()), a);
//! cache.next_view();
//! assert_eq!(cache.get(4), None);
//! ```

/// La perspective est en coordonnées centrées, axe Y vers le haut.
pub type Point = [i16; 2];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reject {
    /// Le point est avant le plan proche. Découper la primitive si nécessaire.
    Near,
    /// Utiliser une projection de plus grande étendue.
    Range,
}

const fn reciprocals() -> [i16; 1024] {
    let mut t = [32767; 1024];
    let mut i = 257;
    while i < 1024 {
        t[i] = ((1 << 23) / i) as i16;
        i += 1;
    }
    t
}

/// 2 Kio en lecture seule. La saturation des indices 0 à 256 est volontaire.
pub const INVERSE: [i16; 1024] = reciprocals();

/// Perspective entière de Frontier 1.00r1 pour |X|, |Y| < 7936 et 64 ≤ Z < 16384.
/// Le zoom est implicite. Ne pas remplacer le produit par une division exacte.
/// Les divisions par 4 et 16 de l'indice précèdent la lecture de la table.
#[inline(always)]
pub fn project([x, y, z]: [i16; 3]) -> Result<Point, Reject> {
    if z < 64 {
        return Err(Reject::Near);
    }
    if z >= 16384 || x.unsigned_abs() >= 7936 || y.unsigned_abs() >= 7936 {
        return Err(Reject::Range);
    }
    inside(x, y, z)
}

#[inline(always)]
fn inside(x: i16, y: i16, z: i16) -> Result<Point, Reject> {
    let z = z as u16;
    let (index, shift) = if z < 1024 {
        (z, 15)
    } else if z < 4096 {
        (z >> 2, 17)
    } else {
        (z >> 4, 19)
    };
    let k = INVERSE[index as usize];
    let axis = |v| (crate::visibility::product(v, k) >> shift) as i16;
    Ok([axis(x), axis(y)])
}

/// Appliquer l'origine de l'écran après projection. Y croît vers le bas.
#[inline(always)]
pub fn screen([x, y]: Point, [cx, cy]: Point) -> Point {
    [cx.wrapping_add(x), cy.wrapping_sub(y)]
}

/// Cache direct à générations. Un octet de marque par élément et un par vue.
/// La valeur initiale ne sert qu'au stockage. Les erreurs peuvent être mémorisées
/// au même titre que les résultats en choisissant T = Result<Point, Reject>.
#[repr(C)]
pub struct ViewCache<T: Copy, const N: usize> {
    values: [T; N],
    tags: [u8; N],
    epoch: u8,
}

impl<T: Copy, const N: usize> ViewCache<T, N> {
    pub const fn new(fill: T) -> Self {
        Self { values: [fill; N], tags: [0; N], epoch: 1 }
    }

    /// Coût constant sauf une remise à zéro des N marques tous les 255 appels.
    #[inline]
    pub fn next_view(&mut self) {
        // Comparer avant l'incrément. LLVM 19 m68k peut sinon mal tester
        // la retenue de ADD.B quand le compteur revient à zéro.
        if self.epoch == 255 {
            self.tags.fill(0);
            self.epoch = 1;
        } else {
            self.epoch += 1;
        }
    }

    /// Garder cette référence pendant toute la boucle. Sur m68k, cela amortit
    /// la barrière nécessaire à l'indexation correcte des tableaux sur pile.
    #[inline(always)]
    pub fn view(&mut self) -> View<'_, T, N> {
        #[cfg(target_arch = "m68k")]
        let c = core::hint::black_box(self);
        #[cfg(not(target_arch = "m68k"))]
        let c = self;
        View(c)
    }

    #[inline(always)]
    pub fn get(&self, id: usize) -> Option<T> {
        #[cfg(target_arch = "m68k")]
        let c = core::hint::black_box(self);
        #[cfg(not(target_arch = "m68k"))]
        let c = self;
        c.lookup(id)
    }

    #[inline(always)]
    fn lookup(&self, id: usize) -> Option<T> {
        if id < N && self.tags[id] == self.epoch {
            Some(self.values[id])
        } else {
            None
        }
    }

    /// Raccourci pour une seule demande. Préférer view() dans une boucle.
    #[inline(always)]
    pub fn resolve(&mut self, id: usize, compute: impl FnOnce() -> T) -> Option<T> {
        self.view().resolve(id, compute)
    }
}

/// Accès à une seule génération. L'emprunt empêche son changement en cours de lot.
pub struct View<'a, T: Copy, const N: usize>(&'a mut ViewCache<T, N>);

impl<T: Copy, const N: usize> View<'_, T, N> {
    #[inline(always)]
    pub fn get(&self, id: usize) -> Option<T> {
        self.0.lookup(id)
    }

    /// Ne lance le calcul que si le point est absent. Hors limites, renvoie
    /// None et n'appelle jamais la fermeture.
    #[inline(always)]
    pub fn resolve(&mut self, id: usize, compute: impl FnOnce() -> T) -> Option<T> {
        if id >= N {
            return None;
        }
        let c = &mut *self.0;
        if c.tags[id] != c.epoch {
            c.values[id] = compute();
            c.tags[id] = c.epoch;
        }
        Some(c.values[id])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn thresholds() {
        for (z, expected) in [(64, 255), (256, 255), (257, 255), (512, 128),
                              (1023, 64), (1024, 63), (4095, 16), (4096, 15),
                              (16383, 4)] {
            assert_eq!(project([256, 0, z]), Ok([expected, 0]));
        }
        assert_eq!(project([0, 0, 63]), Err(Reject::Near));
        assert_eq!(project([0, 0, 16384]), Err(Reject::Range));
        for n in [i16::MIN, -7936, 7936, i16::MAX] {
            assert_eq!(project([0, n, 512]), Err(Reject::Range));
            assert_eq!(project([n, 0, 512]), Err(Reject::Range));
        }
    }
    #[test]
    fn signed_and_centered() {
        assert_eq!(project([1, -1, 512]), Ok([0, -1]));
        assert_eq!(screen([0, -1], [160, 84]), [160, 85]);
    }
    #[test]
    fn cached_rejection() {
        let mut c = ViewCache::<_, 2>::new(Ok([0; 2]));
        assert_eq!(c.resolve(1, || project([0, 0, 0])), Some(Err(Reject::Near)));
        assert_eq!(c.resolve(1, || panic!()), Some(Err(Reject::Near)));
        assert_eq!(c.resolve(2, || panic!()), None);
        c.next_view();
        assert_eq!(c.resolve(1, || project([0, 0, 64])), Some(Ok([0, 0])));
    }
    #[test]
    fn wrap() {
        let mut c = ViewCache::<u16, 3>::new(0);
        for i in 1..=768 {
            assert_eq!(c.get(2), None);
            assert_eq!(c.resolve(2, || i), Some(i));
            assert_eq!(c.resolve(2, || 0), Some(i));
            c.next_view();
        }
        let mut empty = ViewCache::<u8, 0>::new(0);
        assert_eq!(empty.resolve(0, || panic!()), None);
    }
}


/// Centre caméra déjà contrôlé pour les paires miroir ordinaires.
/// Construire une nouvelle fenêtre à chaque changement de centre ou d'échelle.
/// Les points spéciaux et les sommets issus d'un autre modèle restent à part.
///
/// ```
/// use ir68_3d::projection::PairWindow;
/// let view = PairWindow::checked([0, 0, 512], 0).unwrap();
/// let m = [[16384, 0, 0], [0, 16384, 0], [0, 0, 16384]];
/// let result = view.project_pair([64, 0, 0], m);
/// assert_eq!(result, [Ok([16, 0]), Ok([-16, 0])]);
/// ```
#[derive(Clone, Copy, Debug)]
pub struct PairWindow([i16; 3]);

impl PairWindow {
    /// Repli sur le moteur général si le centre ou l'exposant sort des bornes.
    /// Les décalages de la paire sont compris entre -512 et 511 sur chaque axe.
    #[inline]
    pub fn checked([x, y, z]: [i32; 3], exponent: i16) -> Option<Self> {
        if exponent == 0 && x.unsigned_abs() <= 7423 && y.unsigned_abs() <= 7423
            && (0..=15871).contains(&z)
        {
            Some(Self([x as i16, y as i16, z as i16]))
        } else {
            None
        }
    }

    /// Matrice par colonnes comme dans [crate::visibility::pair].
    /// Seul le plan proche reste à examiner pour chaque sommet.
    #[inline]
    pub fn project_pair(&self, p: [i8; 3], matrix: crate::Matrix) -> [Result<Point, Reject>; 2] {
        let [x, y, z] = self.0;
        let one = |[a, b, c]: [i16; 3]| {
            if z + c < 64 {
                Err(Reject::Near)
            } else {
                inside(x + a, y + b, z + c)
            }
        };
        let [a, b] = crate::visibility::pair(p, matrix);
        [one(a), one(b)]
    }
}

#[cfg(test)]
mod pair_tests {
    use super::*;
    #[test]
    fn eligibility() {
        for v in [i32::MIN, -7424, 7424, i32::MAX] {
            assert!(PairWindow::checked([v, 0, 1], 0).is_none());
            assert!(PairWindow::checked([0, v, 1], 0).is_none());
        }
        for z in [i32::MIN, -1, 15872, i32::MAX] {
            assert!(PairWindow::checked([0, 0, z], 0).is_none());
        }
        assert!(PairWindow::checked([0, 0, 64], 1).is_none());
    }
    #[test]
    fn all_edges() {
        let m = [[-32768, 32767, 1], [32767, 0, -32768], [32767, -32768, 32767]];
        for z in [0, 63, 64, 1023, 1024, 4095, 4096, 15871] {
            let view = PairWindow::checked([-7423, 7423, z], 0).unwrap();
            for x in -128..=127i8 {
                let p = [x, -128, 127];
                let pair = crate::visibility::pair(p, m);
                let full = pair.map(|[a, b, c]| project([-7423 + a, 7423 + b, z as i16 + c]));
                assert_eq!(view.project_pair(p, m), full);
            }
        }
    }
}


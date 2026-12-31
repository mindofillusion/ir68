//! Projection de sources lumineuses sur un plan horizontal, sans allocation.
//!
//! Les pixels sont relatifs au point de fuite, X vers la droite, Y vers le bas.
//! X et Z au sol partagent une unité. Z vaut zéro là où l'échelle est 1:1.
//! Les générateurs hôtes évaluent les intensités. Le 68000 sélectionne une
//! variante précalculée par [Atlas], sans calcul flottant.

/// Ordre des variantes en mémoire : pente, orientation, défilement fin.
pub struct Atlas<const SLOPES: u16, const POSES: u16, const PHASES: u16>;
impl<const S: u16, const P: u16, const F: u16> Atlas<S, P, F> {
    /// Retourne None pour des dimensions ou des coordonnées hors limites.
    pub const fn checked_index(slope: u16, pose: u16, phase: u16) -> Option<u16> {
        if slope >= S || pose >= P || phase >= F || S as u64 * P as u64 * F as u64 > 65536 {
            None
        } else {
            Some(Self::index(slope, pose, phase))
        }
    }
    /// Chemin rapide. Les trois indices doivent rester dans leur domaine et
    /// le nombre de variantes ne doit pas dépasser 65536.
    #[inline(always)]
    pub const fn index(slope: u16, pose: u16, phase: u16) -> u16 {
        (slope * P + pose) * F + phase
    }
}

#[cfg(not(target_arch = "m68k"))]
pub mod bake {
    #[derive(Clone, Copy)]
    pub struct Camera {
        /// Focale en pixels.
        pub focal: f32,
        /// Hauteur de caméra dans l'unité des coordonnées au sol.
        pub height: f32,
    }
    #[derive(Clone, Copy)]
    pub struct Source {
        /// Position au sol [X, Z].
        pub origin: [f32; 2],
        /// Déplacement latéral par unité de profondeur.
        pub tangent: f32,
        /// Demi-largeur initiale et accroissement par unité de profondeur.
        pub radius: f32,
        pub spread: f32,
        /// Portée et profondeur de la partie arrondie, en unités au sol.
        pub range: f32,
        pub cap: f32,
        /// Début de l'atténuation et distance pour passer de 100 % à zéro.
        pub fade_from: f32,
        pub fade_length: f32,
    }
    impl Camera {
        /// Intersection du rayon écran avec le sol. Aucun rayon au-dessus
        /// de l'horizon ou dans une caméra dégénérée.
        pub fn ground(self, x: f32, y: f32) -> Option<[f32; 2]> {
            if !(y > 0.0 && self.focal > 0.0 && self.height > 0.0) {
                return None;
            }
            let scale = self.height / y;
            Some([x * scale, self.focal * (scale - 1.0)])
        }
        /// Maximum des contributions pour préserver la couleur du centre.
        pub fn sample(self, x: f32, y: f32, sources: &[Source]) -> f32 {
            let Some(point) = self.ground(x, y) else {
                return 0.0;
            };
            sources
                .iter()
                .fold(0.0f32, |light, s| light.max(s.intensity(point)))
        }
    }
    impl Source {
        /// Intensité normalisée, zéro hors de la zone éclairée.
        pub fn intensity(&self, point: [f32; 2]) -> f32 {
            let z = point[1] - self.origin[1];
            if !(z >= 0.0
                && z < self.range
                && self.cap > 0.0
                && self.cap <= self.range
                && self.fade_length > 0.0
                && self.radius > 0.0
                && self.spread >= 0.0)
            {
                return 0.0;
            }
            let lateral =
                (point[0] - z * self.tangent - self.origin[0]) / (self.radius + self.spread * z);
            let end = ((z - (self.range - self.cap)) / self.cap).max(0.0);
            let fade =
                (1.0 + self.fade_from / self.fade_length - z / self.fade_length).clamp(0.0, 1.0);
            (1.0 - lateral * lateral - end * end).max(0.0) * fade
        }
    }
}

#[cfg(all(test, not(target_arch = "m68k")))]
mod tests {
    use super::{bake::*, Atlas};
    #[test]
    fn bounded_atlas() {
        type Bank = Atlas<3, 9, 16>;
        assert_eq!(Bank::checked_index(2, 8, 15), Some(431));
        assert_eq!(Bank::checked_index(3, 0, 0), None);
        assert_eq!(Bank::checked_index(0, 9, 0), None);
        assert_eq!(Bank::checked_index(0, 0, 16), None);
        assert_eq!(Atlas::<65535, 65535, 65535>::checked_index(0, 0, 0), None);
    }
    #[test]
    fn displaced_source() {
        let c = Camera {
            focal: 80.,
            height: 20.,
        };
        let s = Source {
            origin: [6., 0.],
            tangent: 0.25,
            radius: 5.,
            spread: 0.1,
            range: 120.,
            cap: 40.,
            fade_from: 80.,
            fade_length: 40.,
        };
        assert_eq!(c.ground(13., 10.), Some([26., 80.]));
        assert_eq!(c.sample(13., 10., &[s]), 1.);
        assert_eq!(c.sample(13., 0., &[s]), 0.);
        assert_eq!(c.sample(13., -2., &[s]), 0.);
        assert_eq!(c.sample(13., 10., &[]), 0.);
        assert_eq!(s.intensity([6., -1.]), 0.);
        assert_eq!(s.intensity([36., 120.]), 0.);
        assert_eq!(s.intensity([31., 100.]), 0.375);
        assert_eq!(s.intensity([45., 100.]), 0.);
    }
}

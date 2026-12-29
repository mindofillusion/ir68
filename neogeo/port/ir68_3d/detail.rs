//! Visibilité et budget de détail pour une caméra de focale 256.
//!
//! ```
//! use ir68_3d::detail::{in_view, front, Budget};
//! assert!(!in_view([700,0,800], 40));
//! assert!(front([[0,0],[32,0],[16,8]]));
//! let mut budget = Budget::new();
//! budget.observe(3, 2); // trois trames pour une cible de deux
//! assert!(budget.reduce(960, 800));
//! assert!(!budget.reduce(700, 800));
//! for _ in 0..4 { budget.observe(1, 2); }
//! assert!(!budget.reduce(960, 800));
//! ```

/// Cube en coordonnées caméra, profondeur positive vers l'avant. Le rayon
/// doit borner les trois composantes après rotation, arrondis compris.
/// Fenêtre 320 × 168 centrée, avec deux pixels de garde de chaque côté.
/// Une réponse positive impose encore le découpage au plan proche.
/// Aucune division ni valeur absolue sur un entier signé de 16 bits.
#[inline(always)]
pub fn in_view([x,y,z]: crate::V, radius: u16) -> bool {
    let r = radius as i32;
    let far = z as i32 + r;
    if far <= 0 { return false; }
    // Une seule comparaison non signée vérifie -bound <= v <= bound.
    // Les bornes ci-dessous sont positives et tiennent sur 25 bits.
    let fits = |v: i32, bound: i32| (v + bound) as u32 <= (bound * 2) as u32;
    let x = x as i32;
    let y = y as i32;
    if !fits(x, far + r) { return false; }
    // Cône intérieur de demi-largeur 128 et demi-hauteur 64.
    if fits(x, r + (far >> 1)) && fits(y, r + (far >> 2)) { return true; }
    // Si far >= 65536, r >= 32769 car z <= 32767. L'intérieur
    // aurait alors déjà accepté les deux axes. Donc 1 <= far <= 65535.
    // Le décalage permet deux MULS.W sans tronquer la profondeur.
    let z16 = (far - 32768) as i16;
    let sx = crate::p(z16, 81) + (81 << 15) + (r << 7);
    if !fits(x * 128, sx) { return false; }
    let sy = crate::p(z16, 43) + (43 << 15) + (r << 7);
    fits(y * 128, sy)
}

/// Garder le triangle si son enroulement est horaire (Y vers le bas).
/// Réservé aux faces simples opaques. Conserve les cas dégénérés ou
/// hors fenêtre pour le découpeur et les primitives de type trait.
/// Pour une face double, ignorer cette fonction.
#[inline(always)]
pub fn front(points: [[i16;2];3]) -> bool {
    let [[x,y],[u,v],[s,t]] = points;
    if x as u16 >= 320 || u as u16 >= 320 || s as u16 >= 320 ||
       y as u16 >= 168 || v as u16 >= 168 || t as u16 >= 168 {
        return true;
    }
    crate::p(u-x,t-y) >= crate::p(v-y,s-x)
}

/// Sommet projeté dans la fenêtre 320 × 168, validé une fois pour les faces
/// qui le partagent. Les champs privés maintiennent les différences sur 16 bits.
/// Aucun stockage supplémentaire si le maillage est emprunté avec [Self::checked].
///
/// ```
/// use ir68_3d::detail::{ScreenPoint, front};
/// let v = [[10,10],[30,10],[30,30],[10,30]];
/// if let Some(p) = ScreenPoint::checked(&v) {
///     assert!(p[0].front(p[1],p[2]));
///     assert!(!p[0].front(p[3],p[2]));
///     assert!(p[0].front_axis(p[2],p[3]));
/// } else {
///     // Conserver les triangles à découper avec le chemin prudent.
///     assert!(front([v[0],v[1],v[2]]));
/// }
/// ```
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ScreenPoint([i16; 2]);

impl ScreenPoint {
    /// Rejeter une projection hors champ, sans la déplacer sur le bord.
    #[inline(always)]
    pub const fn new(x: i16, y: i16) -> Option<Self> {
        if (x as u16) < 320 && (y as u16) < 168 { Some(Self([x,y])) } else { None }
    }

    /// Vue empruntée sans copie. Un seul sommet extérieur impose le chemin
    /// de découpage habituel. Le tableau d'indices doit être valide séparément.
    #[inline(always)]
    pub fn checked(vertices: &[[i16; 2]]) -> Option<&[Self]> {
        // LLVM 19 m68k peut réutiliser le premier point à chaque itération
        // sur un tableau en pile. Garder l'adresse de départ dans un registre.
        #[cfg(target_arch = "m68k")]
        let vertices = core::hint::black_box(vertices);
        for &[x,y] in vertices {
            if Self::new(x,y).is_none() { return None; }
        }
        // SAFETY: repr(transparent) conserve taille et alignement de [i16;2].
        // Tous les points viennent d'être contrôlés. L'emprunt reste partagé
        // et ne dépasse pas la durée de vie ni la taille du tableau source.
        Some(unsafe { core::slice::from_raw_parts(vertices.as_ptr().cast(), vertices.len()) })
    }

    pub const fn xy(self) -> [i16;2] { self.0 }

    /// Triangle simple, sens horaire à l'écran avec Y vers le bas.
    /// Les triangles d'aire nulle restent disponibles pour le tracé des traits.
    #[inline(always)]
    pub fn front(self, b: Self, c: Self) -> bool {
        let [x,y]=self.0;
        let [u,v]=b.0;
        let [s,t]=c.0;
        crate::p(u-x,t-y) >= crate::p(v-y,s-x)
    }

    /// Variante pour maillages dont de nombreuses arêtes issues du premier
    /// point sont verticales ou horizontales après projection. Si un produit
    /// est nul, son signe opposé suffit. Sur des triangles quelconques,
    /// préférer [Self::front] pour éviter le coût de ces comparaisons.
    #[inline(always)]
    pub fn front_axis(self, b: Self, c: Self) -> bool {
        let [x,y]=self.0;
        let [u,v]=b.0;
        let [s,t]=c.0;
        if u==x || t==y {
            return v==y || s==x || ((v-y)^(s-x))<0;
        }
        if v==y || s==x { return ((u-x)^(t-y))>=0; }
        self.front(b,c)
    }
}

/// Intervalle de profondeur inclusif et masque des 16 secteurs de vue
/// pour lesquels le modèle économique a été jugé acceptable.
/// Le bit 0 désigne les angles 0 à 15 sur un tour de 256 unités.
/// Les autres bits suivent l'ordre des angles. Prendre l'angle relatif
/// à l'observateur. Calibrer séparément les modèles et les vues inclinées.
///
/// ```
/// use ir68_3d::detail::{Budget, DetailBand};
/// let band = DetailBand::new(1400, 1800, 0x00f0);
/// let mut b = Budget::new();
/// assert!(!b.reduce_in(band, 1500, 64));
/// b.observe(3, 2);
/// assert!(b.reduce_in(band, 1500, 64));
/// assert!(!b.reduce_in(band, 1500, 48));
/// assert!(!b.reduce_in(band, 1300, 64));
/// ```
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DetailBand {
    near: i16,
    far: i16,
    sectors: u16,
}

impl DetailBand {
    /// Le masque nul désactive tout repli. Un intervalle vide ou situé
    /// derrière la caméra ne permettra aucune réduction.
    pub const fn new(near: i16, far: i16, sectors: u16) -> Self {
        Self { near, far, sectors }
    }
}

/// Régulateur à hystérésis, un octet par vue. Zéro en mémoire signifie
/// pleine qualité. Ne jamais le partager entre caméras indépendantes.
#[repr(transparent)]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Budget(u8);
impl Budget {
    pub const fn new() -> Self { Self(0) }

    /// Sérialiser le délai de récupération dans un registre de 32 bits.
    /// Les valeurs non nulles indiquent un repli actif.
    pub const fn remaining(self) -> u32 { self.0 as u32 }

    /// Relire un état sauvegardé. Une valeur hors plage est ramenée à quatre.
    /// Sur la cible big-endian, garder la même largeur pour les deux accès.
    pub const fn restore(remaining: u32) -> Self {
        Self(if remaining > 4 { 4 } else { remaining as u8 })
    }

    /// Une observation par image achevée. Utiliser la même unité pour la
    /// durée et la cible positive (cycles, trames ou microsecondes).
    /// Une surcharge engage le mode économique. Quatre images sous la
    /// cible le libèrent. À la cible, la récupération repart de zéro.
    #[inline(always)]
    pub fn observe(&mut self, elapsed: u32, target: u32) {
        if target == 0 { return; }
        if elapsed > target || (elapsed == target && self.0 != 0) {
            self.0 = 4;
        } else if self.0 != 0 {
            self.0 -= 1;
        }
    }

    /// Un test par objet visible, après une unique observation pour la vue.
    /// Les objets importants pour le jeu peuvent simplement ignorer ce choix.
    #[inline(always)]
    pub fn reduce_in(self, band: DetailBand, depth: i16, angle: u8) -> bool {
        // Placer le bit choisi en position de signe. La forme BTST avec
        // registre variable a donné une branche inversée sur LLVM 19 m68k.
        self.reduce(depth, band.near) && depth <= band.far
            && ((band.sectors << ((!angle) >> 4)) as i16) < 0
    }

    /// Choisir parmi trois intervalles classés par profondeur croissante.
    /// Éviter les recouvrements. En cas de chevauchement le premier
    /// intervalle contenant la profondeur fixe la décision.
    /// Un trou entre intervalles conserve le détail haut.
    #[inline(always)]
    pub fn reduce_three(self, bands: &[DetailBand;3], depth: i16, angle: u8) -> bool {
        if self.0 == 0 || depth <= 0 { return false; }
        // Les comparaisons explicites évitent une boucle dont le pointeur
        // incrémenté peut écraser les indicateurs du 68000 sur LLVM 19.
        let band = if depth <= bands[0].far { bands[0] }
            else if depth <= bands[1].far { bands[1] }
            else { bands[2] };
        self.reduce_in(band,depth,angle)
    }

    /// Demander un maillage simplifié seulement pour les objets lointains.
    /// Les objets en interaction ou sans maillage de repli restent détaillés
    /// sur décision de l'appelant. Conserver le même volume pour la visibilité.
    #[inline(always)]
    pub fn reduce(self, depth: i16, threshold: i16) -> bool {
        self.0 != 0 && depth > 0 && depth >= threshold
    }
}

/// Stratégie pour les objets lointains munis d'un niveau de repli.
/// Les codes explicites évitent de produire un entier à partir d'un
/// booléen m68k. Comparer les variantes par leur nom.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum Quality {
    /// Conserver le modèle haut.
    Full = 0x11,
    /// Consulter les secteurs étalonnés avec [Budget::reduce_three].
    Sectors = 0x33,
    /// Réduire les objets admissibles du groupe sans parcourir les secteurs.
    Group = 0x77,
}

/// Deux seuils de charge et deux délais de récupération. Un état par vue.
/// Les mesures utilisent une unité commune, par exemple des cycles CPU.
/// Les objets indispensables au jeu conservent leur détail à la discrétion
/// de l'appelant, quelle que soit la stratégie proposée.
///
/// ```
/// use ir68_3d::detail::{Adaptive, Quality, DetailBand};
/// let mut governor = Adaptive::new();
/// let bands = [DetailBand::new(1200,1599,0x0ff0),
///     DetailBand::new(1600,1999,0x1ff8), DetailBand::new(2000,2399,0x1ff8)];
/// assert_eq!(governor.observe(220,200,300), Quality::Sectors);
/// assert!(governor.reduce(&bands,1700,80,1200));
/// assert!(!governor.reduce(&bands,1700,0,1200));
/// assert_eq!(governor.observe(310,200,300), Quality::Group);
/// assert!(governor.reduce(&bands,1700,0,1200));
/// assert!(!governor.reduce(&bands,900,0,1200));
/// for _ in 0..4 { governor.observe(230,200,300); }
/// assert_eq!(governor.quality(), Quality::Sectors);
/// for _ in 0..4 { governor.observe(180,200,300); }
/// assert_eq!(governor.quality(), Quality::Full);
/// ```
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Adaptive(u32);

impl Adaptive {
    pub const fn new() -> Self { Self(0) }

    /// Enregistrer ce mot long sans interpréter les compteurs internes.
    pub const fn snapshot(self) -> u32 { self.0 }

    /// Une valeur hors plage rétablit le détail haut.
    pub const fn restore(saved: u32) -> Self {
        Self(if saved <= 8 { saved } else { 0 })
    }

    pub const fn quality(self) -> Quality {
        if self.0 > 4 { Quality::Group }
        else if self.0 > 0 { Quality::Sectors }
        else { Quality::Full }
    }

    /// Une observation par image achevée. Au-delà du seuil critique,
    /// prendre immédiatement le repli du groupe. Pour en sortir, attendre
    /// quatre images consécutives sous la moyenne entière des seuils.
    /// Quatre autres sous la cible rendent ensuite le détail haut.
    /// À égalité le repli actif est maintenu. Une cible nulle ou un seuil
    /// critique inférieur ou égal à la cible gèle la décision.
    #[inline(always)]
    pub fn observe(&mut self, elapsed: u32, target: u32, critical: u32) -> Quality {
        if target != 0 && critical > target {
            if elapsed > critical {
                self.0 = 8;
            } else if self.0 > 4 {
                let release = target + ((critical - target) >> 1);
                if elapsed >= release { self.0 = 8; } else { self.0 -= 1; }
            } else if elapsed > target || (elapsed == target && self.0 != 0) {
                self.0 = 4;
            } else if self.0 != 0 {
                self.0 -= 1;
            }
        }
        self.quality()
    }

    /// Tester un objet déjà reconnu visible. La profondeur minimum vaut
    /// pour les deux stratégies. En mode groupe, les secteurs sont ignorés.
    #[inline(always)]
    pub fn reduce(self, bands: &[DetailBand;3], depth: i16, angle: u8, minimum: i16) -> bool {
        if depth <= 0 || depth < minimum { return false; }
        if self.0 == 0 { return false; }
        if self.0 > 4 { return true; }
        Budget::restore(4).reduce_three(bands,depth,angle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn feedback_boundaries() {
        let mut a=Adaptive::new();
        assert_eq!(a.observe(200,200,300),Quality::Full);
        assert_eq!(a.observe(300,200,300),Quality::Sectors);
        assert_eq!(a.observe(301,200,300),Quality::Group);
        for _ in 0..3 { a.observe(249,200,300); }
        assert_eq!(a.snapshot(),5);
        a.observe(250,200,300);
        assert_eq!(a.snapshot(),8);
        for (t,c) in [(0,1),(3,3),(4,2)] {
            a.observe(1,t,c);
            assert_eq!(a.snapshot(),8);
        }
        a.observe(u32::MAX-2,u32::MAX-2,u32::MAX);
        assert_eq!(a.snapshot(),7);
        assert_eq!(Adaptive::restore(9),Adaptive::new());
    }
    #[test]
    fn exact_sides() {
        for z in [1i16,127,128,255,256,257,16384,32767] {
            for r in [0u16,1,16,32767,32768,32769,65535] {
                for x in [i16::MIN,-162,-81,0,81,162,i16::MAX] {
                    for y in [i16::MIN,-86,-43,0,43,86,i16::MAX] {
                        let far=z as i32+r as i32;
                        let inside=((x as i32).abs()-r as i32)*256<=far*162 &&
                            ((y as i32).abs()-r as i32)*256<=far*86;
                        assert_eq!(in_view([x,y,z],r),inside);
                    }
                }
            }
        }
    }
    #[test]
    fn screen_coordinates() {
        assert_eq!(core::mem::size_of::<ScreenPoint>(),4);
        assert!(ScreenPoint::checked(&[]).unwrap().is_empty());
        for bad in [[-1,0],[320,0],[0,-1],[0,168],[i16::MIN,i16::MAX]] {
            for i in 0..8 {
                let mut v=[[319,167];8];
                v[i]=bad;
                assert!(ScreenPoint::checked(&v).is_none());
            }
        }
        let v=[[0,0],[319,0],[319,167],[0,167],[1,1],[1,2],[2,1],[2,2],[159,83]];
        let p=ScreenPoint::checked(&v).unwrap();
        assert_eq!(p.as_ptr().cast::<[i16;2]>(),v.as_ptr());
        for &a in p { for &b in p { for &c in p {
            let expected=front([a.xy(),b.xy(),c.xy()]);
            assert_eq!(a.front(b,c),expected);
            assert_eq!(a.front_axis(b,c),expected);
        }}}
    }
    #[test]
    fn edges() {
        assert!(!in_view([0,0,-1],1));
        assert!(in_view([0,0,0],1));
        assert!(in_view([162,-86,256],0));
        assert!(!in_view([-163,0,256],0));
        assert!(!in_view([0,87,256],0));
        assert!(in_view([i16::MIN,i16::MAX,i16::MIN],65535));
        assert!(!in_view([i16::MIN,0,i16::MAX],0));
    }
    #[test]
    fn visible_point_protects_box() {
        let mut seen=0;
        for z in [1i16,7,128,255,512,1024,32000] {
            for dx in [-159i32,0,159] {
                for dy in [-83i32,0,83] {
                    let x=(dx*z as i32/256) as i16;
                    let y=(dy*z as i32/256) as i16;
                    for r in [0i16,1,7,200] {
                        for i in [-r,r] {for j in [-r,r] {for k in [-r,r] {
                            assert!(in_view([x+i,y+j,z+k],r as u16));
                            seen+=1;
                        }}}
                    }
                }
            }
        }
        assert_eq!(seen,2016);
    }
    #[test]
    fn winding() {
        assert!(!front([[0,0],[0,167],[319,0]]));
        assert!(front([[0,0],[319,0],[0,167]]));
        assert!(front([[0,0],[0,0],[0,0]]));
        assert!(front([[-32768,0],[0,167],[319,0]]));
    }
    #[test]
    fn sectors_and_boundaries() {
        let mut b=Budget::new();
        b.observe(2,1);
        assert_eq!(core::mem::size_of::<DetailBand>(),6);
        for s in 0..=4 {
            assert_eq!(Budget::restore(s).remaining(),s);
        }
        assert_eq!(Budget::restore(u32::MAX).remaining(),4);
        let bands=[DetailBand::new(1,8,1), DetailBand::new(10,18,2), DetailBand::new(20,30,4)];
        assert!(b.reduce_three(&bands,30,32));
        assert!(b.reduce_three(&bands,1,0));
        assert!(!b.reduce_three(&bands,9,16));
        assert!(b.reduce_three(&bands,18,16));
        assert!(!b.reduce_three(&bands,19,16));
        for bit in 0..16 {
            let band=DetailBand::new(12,18,1<<bit);
            for heading in 0..=255u8 {
                for depth in [-1,0,11,12,15,18,19] {
                    assert_eq!(b.reduce_in(band,depth,heading),
                        heading/16==bit && (12..=18).contains(&depth));
                }
            }
        }
        assert!(!b.reduce_in(DetailBand::new(80,40,65535),60,0));
        assert!(!b.reduce_in(DetailBand::new(-8,8,65535),0,0));
        assert!(!b.reduce_in(DetailBand::new(1,8,0),4,0));
    }
    #[test]
    fn feedback() {
        let mut b=Budget::new();
        b.observe(9,0);
        b.observe(2,2);
        assert!(!b.reduce(8,8));
        b.observe(u32::MAX,2);
        for _ in 0..3 { b.observe(1,2); }
        b.observe(2,2);
        for _ in 0..3 { b.observe(1,2); }
        assert!(b.reduce(8,8));
        assert!(!b.reduce(7,8));
        assert!(!b.reduce(-1,-1));
        b.observe(1,2);
        assert!(!b.reduce(8,8));
    }
}

/// Seuils du régulateur, dans l'unité utilisée par le compteur de rendu.
/// Les trois profils fournis sont étalonnés en cycles sur les scènes IR68 67
/// à 202 752 cycles par période. La cible mesure la charge de la géométrie
/// et des décisions. La publication et l'interruption ont un budget séparé.
///
/// ```
/// use ir68_3d::detail::{Adaptive, Policy, Quality};
/// let mut view = Adaptive::new();
/// let policy = Policy::new(200, 320).unwrap();
/// assert_eq!(policy.update(&mut view, 260), Quality::Sectors);
/// assert_eq!(policy.update(&mut view, 321), Quality::Group);
/// assert!(Policy::new(0, 100).is_none());
/// ```
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Policy {
    target: u32,
    critical: u32,
}
impl Policy {
    /// Profil historique. Passage au groupe au-delà d'une période et demie.
    pub const STANDARD: Self = Self { target: 202752, critical: 304128 };
    /// Garde la cible à une période, diffère le repli collectif.
    pub const COMPROMISE: Self = Self { target: 202752, critical: 360000 };
    /// Accepte davantage de calcul pour conserver les détails.
    pub const FIDELITY: Self = Self { target: 253440, critical: 405504 };

    /// La cible doit être positive et strictement inférieure au seuil critique.
    pub const fn new(target: u32, critical: u32) -> Option<Self> {
        if target == 0 || target >= critical { None }
        else { Some(Self { target, critical }) }
    }

    /// Ordre des deux paramètres de [Adaptive::observe] après la durée.
    pub const fn thresholds(self) -> (u32, u32) { (self.target, self.critical) }

    /// Appeler une fois par image terminée, puis [Adaptive::reduce] par objet.
    #[inline(always)]
    pub fn update(self, view: &mut Adaptive, elapsed: u32) -> Quality {
        view.observe(elapsed, self.target, self.critical)
    }
}

#[cfg(test)]
#[test]
fn profiles_match_dynamic_thresholds() {
    assert!(Policy::new(4,4).is_none());
    assert!(Policy::new(7,4).is_none());
    for policy in [Policy::STANDARD, Policy::COMPROMISE, Policy::FIDELITY,
                   Policy::new(1,u32::MAX).unwrap()] {
        let (t,k)=policy.thresholds();
        for state in 0..=8 {
            for cost in [0,t-1,t,t+1,k-1,k,k.saturating_add(1)] {
                let mut a=Adaptive::restore(state);
                let mut b=a;
                assert_eq!(policy.update(&mut a,cost),b.observe(cost,t,k));
                assert_eq!(a,b);
            }
        }
    }
}

/// Exporte le test d'orientation sous un nom C choisi par le développeur.
/// Utiliser un symbole unique par programme. Les trois points doivent être
/// validés avec [crate::detail::ScreenPoint]. Le résultat vaut zéro si la
/// face est cachée et 0x0001_0001 sinon, pour construire deux masques à la fois.
///
/// Avec le compilateur IR68, la spécialisation MC68000 remplace les appels au
/// produit signé par deux instructions MULS. Le résultat Rust fait référence
/// si le compilateur ne reconnaît pas le motif. Pour imposer la spécialisation
/// au montage de la cartouche, ajouter `--require-orientation test_face`.
///
/// ```
/// use ir68_3d::detail::ScreenPoint;
/// ir68_3d::export_orientation!(test_face);
/// let p = ScreenPoint::checked(&[[0,0],[12,0],[0,9]]).unwrap();
/// assert_eq!(test_face(p[0],p[1],p[2]), 0x10001);
/// assert_eq!(test_face(p[0],p[2],p[1]), 0);
/// ```
#[macro_export]
macro_rules! export_orientation {
    ($symbol:ident) => {
        #[doc = "Orientation de trois points intérieurs, masque dupliqué sur deux mots."]
        #[inline(never)]
        #[unsafe(no_mangle)]
        pub extern "C" fn $symbol(
            a: $crate::detail::ScreenPoint,
            b: $crate::detail::ScreenPoint,
            c: $crate::detail::ScreenPoint,
        ) -> u32 {
            if a.front(b, c) { 0x10001 } else { 0 }
        }
    };
}

impl Adaptive {
    /// Conserver un filtre angulaire même en cas de forte surcharge.
    ///
    /// Donner deux tables de trois bandes, classées par profondeur.
    /// En mode [Quality::Sectors], la première est utilisée. En mode
    /// [Quality::Group], la seconde la remplace. Pour que la réduction
    /// progresse avec la charge, inclure tous les secteurs de la première
    /// dans la seconde aux mêmes profondeurs. [Quality::Full] garde tout.
    /// Les objets importants restent sous le contrôle de l'appelant.
    ///
    /// ```
    /// use ir68_3d::detail::{Adaptive, DetailBand, Policy};
    /// let normal = [DetailBand::new(1200,1599,0x0ff0),
    ///     DetailBand::new(1600,1999,0x1ff8), DetailBand::new(2000,2399,0x1ff8)];
    /// let heavy = [DetailBand::new(1200,1599,0x1ff8),
    ///     DetailBand::new(1600,1999,0x3ffc), DetailBand::new(2000,2399,0x3ffc)];
    /// let mut view = Adaptive::new();
    /// Policy::STANDARD.update(&mut view, 260_000);
    /// assert!(!view.reduce_banded(&normal,&heavy,1700,32,1200));
    /// Policy::STANDARD.update(&mut view, 330_000);
    /// assert!(view.reduce_banded(&normal,&heavy,1700,32,1200));
    /// assert!(!view.reduce_banded(&normal,&heavy,1700,0,1200));
    /// ```
    #[inline(always)]
    pub fn reduce_banded(self, normal: &[DetailBand;3], heavy: &[DetailBand;3],
                         depth: i16, angle: u8, minimum: i16) -> bool {
        if self.0 == 0 || depth <= 0 || depth < minimum { return false; }
        let table = if self.0 > 4 { heavy } else { normal };
        Budget::restore(4).reduce_three(table, depth, angle)
    }
}

#[cfg(test)]
#[test]
fn banded_selection() {
    let a=[DetailBand::new(10,19,1),DetailBand::new(20,29,2),DetailBand::new(30,39,4)];
    let b=[DetailBand::new(10,19,3),DetailBand::new(20,29,6),DetailBand::new(30,39,12)];
    for n in 0..=8 {
        for z in -2..=41 {
            for angle in 0..=255 {
                let v=Adaptive::restore(n);
                let bit=angle>>4;
                let sector=z/10-1;
                let expected=n!=0 && (13..40).contains(&z)
                    && (sector==bit as i16 || n>4 && sector+1==bit as i16);
                assert_eq!(v.reduce_banded(&a,&b,z,angle,13),expected);
            }
        }
    }
}

/// Niveau dont le coût en colonnes tient dans le tampon de la vue.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DetailLevel {
    High,
    Reduced,
}

/// Sélectionner un niveau **avant** d'écrire dans les listes vidéo.
/// Les coûts sont des bornes supérieures sur le nombre de colonnes après
/// découpage en bandes de 16 pixels. Compter une colonne pour un point.
/// Utiliser des bornes garanties pour le modèle, la profondeur et l'angle.
/// Si un coût est inconnu ou si le niveau est interdit, fournir `u32::MAX`.
///
/// Une préférence pour le niveau réduit ne garantit pas qu'il coûte moins.
/// Si les deux niveaux dépassent la place restante, cette fonction renvoie
/// `None`. Le producteur doit alors différer ou remplacer l'objet.
/// Vérifier ensuite la densité par ligne avec [crate::stream::Profile::choose].
///
/// ```
/// use ir68_3d::detail::{fit_detail, DetailLevel};
/// use ir68_3d::stream::Profile;
/// let profile = Profile::new(256,2);
/// assert_eq!(fit_detail(profile,240,20,16,false),Some(DetailLevel::Reduced));
/// assert_eq!(fit_detail(profile,240,20,u32::MAX,false),None);
/// assert_eq!(fit_detail(profile,240,14,18,true),Some(DetailLevel::High));
/// ```
#[inline(always)]
pub fn fit_detail(profile: crate::stream::Profile, used: u32,
                        high: u32, reduced: u32, prefer_low: bool) -> Option<DetailLevel> {
    let capacity = profile.capacity() as u32;
    if used > capacity { return None; }
    let free = capacity - used;
    // Sur LLVM 19 m68k, une sélection suivie d'un branchement peut
    // réutiliser les drapeaux écrasés par MOVE. Isoler la sortie haute.
    if prefer_low && reduced <= free { return Some(DetailLevel::Reduced); }
    if high <= free {
        #[cfg(target_arch = "m68k")]
        core::hint::black_box(());
        return Some(DetailLevel::High);
    }
    if reduced <= free { return Some(DetailLevel::Reduced); }
    None
}

#[cfg(test)]
#[test]
fn fits_remaining_capacity() {
    for cap in [1u16,76,152,256,361] {
        let profile=crate::stream::Profile::new(cap,2);
        let edge=cap as u32;
        let values=[0,1,edge-1,edge,edge+1,65536,u32::MAX];
        for used in values { for high in values { for low in values {
            for prefer in [true,false] {
                let h=(DetailLevel::High,high);
                let r=(DetailLevel::Reduced,low);
                let order=if prefer { [r,h] } else { [h,r] };
                let expected=order.into_iter().find(|&(_,n)|used as u64+n as u64<=cap as u64);
                assert_eq!(fit_detail(profile,used,high,low,prefer),expected.map(|e|e.0));
            }
        }}}
    }
}

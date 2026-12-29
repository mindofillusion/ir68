//! Aligner les trames PAL et l'audio sur les interruptions vidéo du banc.
//!
//! L'horloge ne suppose jamais que la même image doit être redessinée
//! pour chaque trame de la source. Une image inchangée n'arrête pas le son.
//!
//! ```
//! use ir68_3d::timeline::Pal;
//! let mut time=Pal::new();
//! // À l'origine, la première trame et son premier échantillon sont dus.
//! assert_eq!((time.frame(),time.sample()),(0,0));
//! assert!(!time.advance()); // une période NeoGeo ne suffit pas
//! assert!(time.advance());
//! assert_eq!((time.frame(),time.sample()),(1,882));
//! assert_eq!(time.late_cycles(),165_504);
//! ```
/// Un pas de 202 752 cycles à 12 MHz, un intervalle source de 240 000
/// cycles et 882 paires d'échantillons par trame à 44,1 kHz.
#[repr(C)]
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Pal {frame:u32,sample:u32,phase:u32}
impl Pal {
    pub const SOURCE:u32=240_000;
    pub const REFRESH:u32=202_752;
    pub const SAMPLES:u32=882;
    /// Repartir du début de la séquence, première trame déjà disponible.
    pub const fn new()->Self {Self{frame:0,sample:0,phase:0}}
    /// Indice de la trame à afficher, zéro à l'origine.
    pub const fn frame(&self)->u32 {self.frame}
    /// Première paire audio associée à la trame, modulo 2³².
    /// Il s'agit d'une position de référence. Garder la lecture audio continue.
    pub const fn sample(&self)->u32 {self.sample}
    /// Cycles écoulés depuis le début théorique de la trame courante.
    pub const fn late_cycles(&self)->u32 {self.phase}
    /// Avancer d'un rafraîchissement matériel. Vrai si une nouvelle trame
    /// de la source est due. Interroger séparément son état graphique.
    #[inline(always)]
    pub fn advance(&mut self)->bool {
        self.phase+=Self::REFRESH;
        if self.phase<Self::SOURCE {return false;}
        self.phase-=Self::SOURCE;
        self.frame=self.frame.wrapping_add(1);
        self.sample=self.sample.wrapping_add(Self::SAMPLES);
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact() {
        let mut t=Pal::new();
        for j in 1..=1_000_000u64 {
            let frame=t.frame();
            assert_eq!(t.advance(),j*202752/240000!=frame as u64);
            assert_eq!(t.frame()as u64,j*202752/240000);
            assert_eq!(t.late_cycles()as u64,j*202752%240000);
            assert_eq!(t.sample(),t.frame()*882);
        }
    }
    #[test]
    fn wrap() {
        let mut t=Pal{frame:u32::MAX,sample:u32::MAX,phase:239999};
        assert!(t.advance());
        assert_eq!((t.frame(),t.sample(),t.late_cycles()),(0,881,202751));
        assert_eq!(core::mem::size_of::<Pal>(),12);
    }
}

/// Horloge de simulation indépendante du dessin. Appeler une fois par retour
/// vertical, y compris si la page affichée n'a pas changé. Pour une simulation
/// à 100 Hz, utiliser `FixedHz::<100>::new()`. Chaque pas est dû, dans l'ordre.
/// Conserver les événements d'entrée jusqu'au premier pas qui les consomme.
///
/// Les cadences de jeu existantes restent au choix de l'appelant. Le calcul
/// constant réduit les durées en unités de 768 cycles du MC68000 à 12 MHz.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FixedHz<const HZ: u16> {
    phase: u16,
}

impl<const HZ: u16> FixedHz<HZ> {
    const DEN: u32 = 12_000_000 / 768;
    const INC: u32 = HZ as u32 * (Pal::REFRESH / 768);

    pub const fn new() -> Self {
        assert!(HZ != 0);
        Self { phase: 0 }
    }

    /// Nombre de pas à effectuer pour un rafraîchissement matériel.
    /// La division et le modulo portent uniquement sur des constantes.
    #[inline(always)]
    pub fn advance(&mut self) -> u16 {
        let phase = self.phase + (Self::INC % Self::DEN) as u16;
        let carry = phase >= Self::DEN as u16;
        self.phase = if carry { phase - Self::DEN as u16 } else { phase };
        (Self::INC / Self::DEN) as u16 + carry as u16
    }
}

impl<const HZ: u16> Default for FixedHz<HZ> {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod fixed_tests {
    use super::*;

    #[test]
    fn ratio_and_pal() {
        let mut pal = Pal::new();
        let mut hz50 = FixedHz::<50>::new();
        let mut hz100 = FixedHz::<100>::new();
        let mut total = 0u64;
        for i in 1..=62_500 {
            assert_eq!(hz50.advance(), pal.advance() as u16);
            total += hz100.advance() as u64;
            assert_eq!(total, i*202_752*100/12_000_000);
        }
        assert_eq!(total, 105_600);
        assert_eq!(hz100, FixedHz::new());
        assert_eq!(core::mem::size_of_val(&hz100), 2);
    }

    #[test]
    fn simulation_without_drawing() {
        use crate::{combat::Duel, sortie::State};
        let (mut flight, mut combat) = (State::new(), Duel::new());
        let (mut a, mut b) = (flight, combat);
        let mut clock = FixedHz::<100>::new();
        let mut ticks = 0;
        for group in [5, 6, 7, 1, 2, 7, 6, 5, 7, 7] {
            for _ in 0..group {
                for _ in 0..clock.advance() {
                    let keys = if ticks < 20 { 8 } else { 4 };
                    flight.advance(keys);
                    combat.tick(keys, if ticks == 0 { 8 } else { 0 });
                    ticks += 1;
                }
            }
        }
        for i in 0..(53*202_752/120_000) {
            let keys = if i < 20 { 8 } else { 4 };
            a.advance(keys);
            b.tick(keys, if i == 0 { 8 } else { 0 });
        }
        assert_eq!((flight, combat), (a, b));
    }
}

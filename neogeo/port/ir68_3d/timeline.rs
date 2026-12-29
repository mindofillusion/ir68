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

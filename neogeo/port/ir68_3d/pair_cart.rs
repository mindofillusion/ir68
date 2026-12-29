//! Placement du programme de restitution dans la ROM P1.
//!
//! ```
//! use ir68_3d::pair_cart::Placement;
//! let slot=Placement::new(0x1600);
//! assert_eq!(slot.table(),0x1900);
//! assert!(slot.fits(5390,752,12408));
//! assert!(!slot.fits(6000,752,12408));
//! ```
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Placement(u32);
impl Placement {
    /// Réserver 768 octets de code avant les données de paires.
    /// La P1 commence à zéro, la première page reste réservée au démarrage.
    pub const fn new(entry:u32)->Self {
        assert!(entry>=4096 && entry<=0x100000-768-13056 && entry&1==0);
        Self(entry)
    }
    /// Adresse à déclarer dans [crate::pair_program::Profile].
    pub const fn table(self)->u32 {self.0+768}
    /// Vérifier les tailles, en octets, avant de finaliser la cartouche.
    /// Cette vérification ne remplace pas le contrôle du contenu de la table.
    pub const fn fits(self,p1:u32,code:u32,data:u32)->bool {
        p1<=self.0 && code>0 && code<=768 && code&1==0 &&
            data>=4864 && data<=13056 && data&1==0
    }
    /// Appeler la variante liée. Les valeurs 0 à 64 donnent le nombre
    /// de bandes. Toute autre valeur interdit la publication directe.
    ///
    /// # Safety
    /// Uniquement sur MC68000 avec le programme et la table validés aux
    /// adresses réservées. Les registres de la vue, les deux banques et la
    /// pile doivent respecter le profil IR68. Utiliser une banque inactive.
    #[cfg(target_arch="m68k")]
    #[inline(always)]
    pub unsafe fn render(self,flags:u16)->u32 {
        let f:unsafe extern "C" fn(u32)->u32=core::mem::transmute(self.0 as usize);
        f(flags as u32)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges() {
        let p=Placement::new(4096);
        assert!(p.fits(4096,768,13056));
        for (used,code,data)in [(4097,768,13056),(4096,0,4900),(1,769,5000),
                                 (1,1,5000),(1,8,4862),(1,8,5001),(1,8,13058)] {
            assert!(!p.fits(used,code,data));
        }
    }
}

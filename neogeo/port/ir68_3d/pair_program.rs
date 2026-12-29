//! Contrat de spécialisation des cinq couches de bandes sur MC68000.
//!
//! La section ELF déclare un noyau supplémentaire. Le générateur lit les
//! paramètres grand-boutistes et conserve une version Rust pour les essais
//! différentiels. Une seule déclaration par unité de compilation.
//!
//! ```
//! use ir68_3d::{domain::View, pair_program::Profile};
//! const VIEW: View = View {camera:1,projection:2,layout:3,materials:4,
//!                         x:0,y:0,z:0,table:11};
//! #[used]
//! #[link_section = ".ir68.pairs"]
//! static PLAN: Profile = Profile::new(VIEW, 0x80000, 2048, 12, 27);
//! assert_eq!(PLAN.phase(255,1),36);
//! ```
use crate::domain::View;
/// Cinq couches, trois pages supplémentaires de détail réduit pour les
/// couches 2 à 4. La phase de base est trois fois l'angle plus le décalage.
/// Destiné à l'ABI des banques NeoGeo de 64 bandes du banc IR68.
#[repr(C)]
pub struct Profile {
    version:u16,slots:u16,address:u32,view:View,offset:u16,stride:u16,
}
impl Profile {
    /// L'adresse cartouche est paire, dans la zone programme de 1 Mio.
    /// La vérification de la taille et la réservation de cette zone
    /// reviennent à l'éditeur de liens. Vérifier la table à la construction.
    pub const fn new(view:View,address:u32,slots:u16,offset:u8,stride:u8)->Self {
        assert!(slots==2048 && view.table!=0);
        assert!(address>=0x1000 && address&1==0 && address<=0x100000-13056);
        Self {version:1,slots,address,view,offset:offset as u16,stride:stride as u16}
    }
    /// Phase d'une couche, modulo 256.
    pub const fn phase(&self,angle:u8,layer:u8)->u8 {
        angle.wrapping_mul(3).wrapping_add(self.offset as u8)
            .wrapping_add(layer.wrapping_mul(self.stride as u8))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const V:View=View{camera:1,projection:2,layout:3,materials:4,x:0,y:0,z:0,table:11};
    #[test]
    fn layout() {
        assert_eq!(core::mem::size_of::<Profile>(),28);
        let p=Profile::new(V,0x80000,2048,12,27);
        for j in 0..256 {
            for i in 0..5 {assert_eq!(p.phase(j as u8,i as u8),((j*3+12+i*27)&255)as u8);}
        }
    }
    #[test]
    #[should_panic]
    fn unaligned() {let _=Profile::new(V,0x80001,2048,12,27);}
}

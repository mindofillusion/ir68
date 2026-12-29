//! Publication différentielle des dix tuiles suivant la première tuile
//! d'une bande haute. Le profil écrit neuf numéros identiques puis leur
//! successeur, avec dix attributs nuls. La première tuile, X, Y et le
//! masquage restent du ressort du moteur de sprites.
//!
//! ```
//! use ir68_3d::tails::{Columns, Update};
//! let mut video = Columns::<64>::new();
//! assert_eq!(video.plan(3, 21), Some(Update::Full));
//! // Signaler que les dix tuiles et leurs attributs ont été écrits.
//! assert!(video.published(3, 21));
//! assert_eq!(video.plan(3, 21), Some(Update::Keep));
//! assert_eq!(video.plan(3, 22), Some(Update::Tiles));
//! video.invalidate();
//! assert_eq!(video.plan(3, 21), Some(Update::Full));
//! ```
/// Les dix attributs ne sont réutilisables que si cette plage de VRAM
/// est réservée à l'émetteur depuis la dernière invalidation.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Update {
    /// Dix tuiles et dix attributs avec un pas de un.
    Full,
    /// Dix tuiles avec un pas de deux. Rétablir le pas de un après écriture.
    Tiles,
    /// Les vingt mots sont inchangés.
    Keep,
}
impl Update {
    /// Données seules, sans les écritures d'adresse et de modulo.
    pub const fn words(self)->u16 {
        match self {Self::Full=>20,Self::Tiles=>10,Self::Keep=>0}
    }
}
/// Une entrée de quatre octets par position physique de sprite.
/// Le suivi appartient au périphérique vidéo et reste commun aux deux
/// tampons de préparation. Une colonne masquée conserve ses données.
#[repr(transparent)]
pub struct Columns<const N:usize>([u32;N]);
impl<const N:usize> Columns<N> {
    /// Aucune hypothèse sur le contenu initial de la VRAM.
    pub const fn new()->Self {Self([0;N])}
    /// Après un changement de propriétaire, une réinitialisation de la VRAM
    /// ou un transfert interrompu, repartir avec des écritures complètes.
    pub fn invalidate(&mut self) {self.0.fill(0);}
    /// Retourner le travail requis. La clé est l'emplacement dans la plage
    /// réservée. Rejeter le dernier numéro u16, sans successeur représentable.
    pub fn plan(&self,slot:usize,tile:u16)->Option<Update> {
        if tile==u16::MAX {return None;}
        let old=*self.0.get(slot)?;
        Some(if old==0 {Update::Full}
             else if old==0x10000|tile as u32 {Update::Keep}
             else {Update::Tiles})
    }
    /// Confirmer une publication terminée avec attributs nuls.
    /// Ne jamais appeler lors de la seule préparation d'une banque.
    pub fn published(&mut self,slot:usize,tile:u16)->bool {
        if tile==u16::MAX || slot>=N {return false;}
        self.0[slot]=0x10000|tile as u32;
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lifecycle() {
        let mut c=Columns::<64>::new();
        assert_eq!(core::mem::size_of_val(&c),256);
        assert!(c.plan(64,1).is_none());
        assert!(!c.published(64,0));
        assert!(c.plan(1,65535).is_none());
        assert!(!c.published(1,65535));
        for i in 0..64 {
            assert_eq!(c.plan(i,0).unwrap().words(),20);
            assert!(c.published(i,0));
            assert_eq!(c.plan(i,0).unwrap().words(),0);
            assert_eq!(c.plan(i,65534).unwrap().words(),10);
            assert_eq!(c.plan(i,0),Some(Update::Keep));
        }
        c.invalidate();
        assert_eq!(c.plan(63,0),Some(Update::Full));
    }
    #[test]
    fn shadow_tracks_vram() {
        let mut c=Columns::<8>::new();
        let mut vram=[[0x5555u16;20];8];
        for i in 0..1024 {
            let at=i%8;
            let tile=(i/35)as u16;
            if i%127==0 {vram.fill([0x9999;20]); c.invalidate();}
            let mut expected=[0u16;20];
            for j in 0..10 {expected[2*j]=tile+u16::from(j==9);}
            match c.plan(at,tile).unwrap() {
                Update::Full=>vram[at]=expected,
                Update::Tiles=>for j in 0..10 {vram[at][2*j]=expected[2*j];},
                Update::Keep=>{}
            }
            assert!(c.published(at,tile));
            assert_eq!(vram[at],expected);
        }
    }
}

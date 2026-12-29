//! Contrôler le domaine de validité d'une table avant tout accès.
//!
//! Les identifiants désignent des configurations immuables propres à
//! l'application. Les attribuer sans collision, les changer dès qu'un
//! paramètre couvert change. Les coordonnées sont des translations dans
//! le repère de la caméra, avec la même unité pour la référence et la vue.
//!
//! ```
//! use ir68_3d::domain::{View, Decision};
//! let base = View { camera: 1, projection: 2, layout: 3, materials: 4,
//!                   x: 0, y: 0, z: 0, table: 9 };
//! let mut view = base;
//! assert_eq!(base.decide(&view), Decision::Reuse);
//! view.table = 0;
//! assert_eq!(base.decide(&view), Decision::Draw);
//! view.x = -1;
//! assert_eq!(base.decide(&view), Decision::Replan);
//! ```
/// Identité de la scène et de la table résidente, sur 16 octets.
#[repr(C)]
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct View {
    /// Orientation et conventions de caméra.
    pub camera:u16,
    /// Focale, écran, arrondi, clipping.
    pub projection:u16,
    /// Modèles, ordre des couches, poses relatives, lois angulaires.
    pub layout:u16,
    /// Motifs, palette et conventions d'opacité.
    pub materials:u16,
    /// Décalage horizontal du groupe.
    pub x:i16,
    /// Décalage vertical du groupe.
    pub y:i16,
    /// Décalage en profondeur du groupe.
    pub z:i16,
    /// Identifiant de la table et de son format. Zéro signifie indisponible.
    pub table:u16,
}
/// Choix à effectuer avant d'écrire la première bande.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Decision {
    /// La table est utilisable sous réserve d'une clé valide.
    Reuse,
    /// Recalculer les bandes. Les décisions de visibilité restent valides.
    Draw,
    /// Abandonner aussi les preuves d'occultation et de détail spécifiques à la vue.
    Replan,
}
impl View {
    /// Comparer la référence à la vue courante. Une divergence de géométrie
    /// ou de matériau est prioritaire sur l'absence de table.
    /// Les identifiants ne garantissent pas la validité mémoire de la ROM.
    /// Valider la table avec [crate::replay::Lists::check] à la construction.
    #[inline(always)]
    pub const fn decide(&self,live:&Self)->Decision {
        if self.camera!=live.camera || self.projection!=live.projection ||
           self.layout!=live.layout || self.materials!=live.materials ||
           self.x!=live.x || self.y!=live.y || self.z!=live.z {Decision::Replan}
        else if self.table==0 || self.table!=live.table {Decision::Draw}
        else {Decision::Reuse}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const V:View=View{camera:1,projection:2,layout:3,materials:4,x:-1,y:2,z:5,table:9};
    #[test]
    fn priorities() {
        assert_eq!(core::mem::size_of::<View>(),16);
        assert_eq!(V.decide(&V),Decision::Reuse);
        let empty=View{table:0,..V};
        assert_eq!(empty.decide(&empty),Decision::Draw);
        assert_eq!(V.decide(&empty),Decision::Draw);
        assert_eq!(V.decide(&View{table:10,..V}),Decision::Draw);
        for mut alt in [View{camera:0,..V},View{projection:9,..V},View{layout:4,..V},
              View{materials:5,..V},View{x:0,..V},View{y:i16::MIN,..V},View{z:i16::MAX,..V}] {
            assert_eq!(V.decide(&alt),Decision::Replan);
            alt.table=0;
            assert_eq!(V.decide(&alt),Decision::Replan);
        }
    }
}

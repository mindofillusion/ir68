//! Cas géométriques déterministes du banc. Les unités sont celles de la caméra.
//! La série de validation est exclue de l'apprentissage des dictionnaires.
//! ```
//! use ir68_3d::trials::{Suite, view, obstacle};
//! let eye = view(Suite::Training, 0).unwrap();
//! let wall = obstacle(2).unwrap();
//! assert_eq!(eye.relative(wall[0]).unwrap()[2], wall[0][2]);
//! assert!(view(Suite::Validation, 8).is_none());
//! ```
use crate::Wide;
/// 24 poses publiques de réglage, huit poses réservées aux vérifications.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Suite { Training, Validation }

/// Centre libre sans rotation. Utiliser une transformation de vue en aval.
#[derive(Clone, Copy, Debug)]
pub struct Eye(pub Wide);
impl Eye {
    /// Le dépassement d'un axe rejette le point au lieu de l'enrouler.
    pub fn relative(self,p:Wide)->Option<Wide>{
        Some([p[0].checked_sub(self.0[0])?,p[1].checked_sub(self.0[1])?,
              p[2].checked_sub(self.0[2])?])
    }
}
/// Les deux suites comportent un déplacement latéral et une variation de profondeur.
pub fn view(s:Suite,i:u8)->Option<Eye>{
    let j=i as i32;
    match s {
        Suite::Training if i<24=>Some(Eye([j*24-276,(j*17)%125-62, j*11])),
        Suite::Validation if i<8=>Some(Eye([257-j*61,77-j*19,33+j*37])),
        _=>None,
    }
}
/// Deux panneaux dont l'ordre s'inverse, un obstacle proche, un triangle
/// traversant le plan proche, un objet distant et une surface hors champ.
pub const fn obstacle(i:u8)->Option<[Wide;3]>{
    Some(match i {
        0=>[[-320,-150,550],[320,-150,1024],[0,240,787]],
        1=>[[-320,-150,1024],[320,-150,550],[0,240,787]],
        2=>[[-90,-100,430],[90,-100,430],[0,90,430]],
        3=>[[-30,-20,42],[90,30,360],[-150,50,290]],
        4=>[[-2048,0,12000],[0,1400,12000],[2048,0,12000]],
        5=>[[6000,0,400],[6500,20,500],[6400,40,480]],
        _=>return None,
    })
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn separation(){
        for i in 0..24 { for j in 0..8 {
            assert_ne!(view(Suite::Training,i).unwrap().0,view(Suite::Validation,j).unwrap().0);
        }}
        assert!(Eye([1,0,0]).relative([i32::MIN,0,0]).is_none());
        assert_eq!(obstacle(6),None);
    }
}

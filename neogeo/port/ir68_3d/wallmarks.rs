//! Détails de surface projetés sur la couche FIX.
//!
//! Une plaque est une bande horizontale de tuiles 8 × 8. Son origine
//! se déplace avec le plan qui la porte. La taille du dessin reste
//! constante à l'écran. Employer plusieurs niveaux de détail si le
//! changement d'échelle est important. Le premier échantillon de la
//! plaque correspond au coin haut gauche de sa première tuile.
//!
//! La vérification intervient après la composition des surfaces. Elle
//! protège les contours et les objets d'une autre couleur. Une surface
//! qui en masque une autre avec la même encre reste indiscernable.
//!
//! ```
//! use ir68_3d::{city::Eye16,wallmarks::Panel};
//! let p = Panel{x:0,y:0,z:64,wall:4,first:4050,width:2};
//! let eye = Eye16{x:0,y:0,z:0};
//! assert_eq!(p.address(eye),Some(20*25+11));
//! let mut map=[0x4444;1000];
//! assert!(p.apply(eye,&mut map));
//! assert_eq!(map[20*25+11],0x4000+4050);
//! ```
use crate::city::Eye16;
/// Coordonnées dans le monde, encre du support, première tuile et largeur.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(C)]
pub struct Panel {
    pub x:i16,pub y:i16,pub z:i16,
    pub wall:u16,pub first:u16,pub width:u16,
}
impl Panel {
    /// Index dans le tampon en colonnes, avec 21 rangées visibles et
    /// quatre rangées réservées. Les plaques partielles sont rejetées.
    pub fn address(self,eye:Eye16)->Option<usize>{
        let (x,y)=self.projected(eye)?;
        if x<0 || x+self.width as i64>40{return None}
        Some((25*x+y)as usize)
    }
    /// Intersection avec les bords gauche et droit en cellules entières.
    /// Renvoie l'index de destination dans la carte en colonnes, l'indice
    /// de la première tuile encore visible et le nombre de tuiles restantes.
    /// Les propriétés du panneau d'origine ne changent pas.
    ///
    /// ```
    /// use ir68_3d::{city::Eye16,wallmarks::Panel};
    /// let p=Panel{x:-41,y:0,z:64,wall:4,first:410,width:3};
    /// let e=Eye16{x:0,y:0,z:0};
    /// assert_eq!(p.address(e),None);
    /// assert_eq!(p.visible_cells(e),Some((11,411,2)));
    /// ```
    pub fn visible_cells(self,eye:Eye16)->Option<(usize,u16,u16)>{
        let (x,y)=self.projected(eye)?;
        let start=x.max(0);
        let end=(x+self.width as i64).min(40);
        if end<=start{return None}
        Some(((25*start+y)as usize,self.first+(start-x)as u16,(end-start)as u16))
    }
    fn projected(self,eye:Eye16)->Option<(i64,i64)>{
        if self.wall>=15 || self.width==0 || self.width>40 ||
           self.first>4096-self.width{return None}
        let z=16*self.z as i64-eye.z as i64;
        if !(512..=32767).contains(&z){return None}
        let coord=|p:i16,c:i32|{
            let delta=16*p as i64-c as i64;
            (delta.abs()<=7680).then(||delta*64/z)
        };
        let x=(40+coord(self.x,eye.x)?)>>1;
        let y=(22+coord(self.y,eye.y)?)>>1;
        if !(0..21).contains(&y){return None}
        Some((x,y))
    }
    /// Remplacer seulement les tuiles uniformes attendues. Un refus
    /// laisse intacte la totalité de la plaque, y compris le premier mot.
    pub fn apply(self,eye:Eye16,map:&mut[u16;1000])->bool{
        let Some(at)=self.address(eye)else{return false};
        let count=self.width as usize;
        if (0..count).any(|i|map[at+25*i]!=self.wall*0x1111){return false}
        for i in 0..count{map[at+25*i]=(self.wall<<12)|(self.first+i as u16);}
        true
    }
}
/// Variation d'un intervalle de trois rafraîchissements. L'instant est
/// celui de la présentation courante. Une entrée absente conserve le pas
/// nominal. Le programme peut donc aligner un événement avec une coupe.
///
/// ```
/// use ir68_3d::wallmarks::period;
/// let rules = [(6,4),(10,2)];
/// assert_eq!([period(6,&rules),period(10,&rules),period(12,&rules)],
///            [Some(4),Some(2),Some(3)]);
/// ```
pub fn period(t:u16,rules:&[(u16,u16)])->Option<u16>{
    if rules.windows(2).any(|p|p[0].0>=p[1].0) ||
       rules.iter().any(|&(_,n)|!(2..=5).contains(&n)){return None}
    Some(rules.iter().find(|&&(u,_)|u==t).map_or(3,|p|p.1))
}
#[cfg(test)]
mod tests{
    use super::*;
    const E:Eye16=Eye16{x:0,y:0,z:0};
    const P:Panel=Panel{x:0,y:0,z:64,wall:4,first:4050,width:2};
    #[test]fn atomic(){
        let mut map=[0x4444;1000];map[536]=0x4544;
        let old=map;
        assert!(!P.apply(E,&mut map));assert_eq!(map,old);
        assert!(P.apply(Eye16{x:64,..E},&mut map));
    }
    #[test]fn bounds(){
        for p in [Panel{x:-41,..P},Panel{x:38,..P},Panel{y:20,..P},Panel{z:31,..P},
                  Panel{first:4095,..P},Panel{wall:15,..P},Panel{width:0,..P}]{
            assert_eq!(p.address(E),None)
        }
        assert_eq!(P.address(Eye16{x:i32::MAX,..E}),None);
    }
    #[test]fn ordered(){
        assert_eq!(period(4,&[(4,2),(4,5)]),None);
        assert_eq!(period(4,&[(4,1)]),None);
    }
}

//! Identifiants de surfaces visibles sur la grille de travail.
//!
//! L'octet haut désigne la face qui a écrit le dernier échantillon.
//! L'octet bas reste une encre de 0 à 14. La valeur zéro de l'identifiant
//! est réservée au décor sans panneau. Affecter des numéros différents à
//! deux faces susceptibles de se masquer, même si leurs encres coïncident.
//!
//! ```
//! use ir68_3d::{city::{Eye16,Strip},surface_id::apply,wallmarks::Panel};
//! let eye=Eye16{x:0,y:0,z:0};
//! let mut samples=[0;4000];
//! Strip::face(-5,5,-4,4,64,4).draw_tagged(eye,7,&mut samples).unwrap();
//! let mut map=[0x4444;1000];
//! let p=Panel{x:0,y:0,z:64,wall:4,first:4050,width:2};
//! assert!(!apply(p,eye,8,&samples,&mut map));
//! assert!(apply(p,eye,7,&samples,&mut map));
//! ```
use crate::{city::Eye16,wallmarks::Panel};

/// Vérifier le propriétaire et l'encre des quatre échantillons de chaque
/// cellule avant d'écrire. Le contrôle final du mot FIX protège aussi
/// les panneaux placés précédemment.
pub fn apply(p:Panel,eye:Eye16,owner:u8,buf:&[u16;4000],map:&mut[u16;1000])->bool{
    let Some(at)=p.address(eye)else{return false};
    put(at,p.wall,p.first,p.width,owner,buf,map)
}

/// Comme [apply], en conservant les cellules encore visibles au bord de
/// l'écran. Seule la partie visible participe aux tests d'occultation.
/// Si une cellule visible échoue, aucune écriture n'est effectuée.
pub fn apply_clipped(p:Panel,eye:Eye16,owner:u8,buf:&[u16;4000],map:&mut[u16;1000])->bool{
    let Some((at,first,width))=p.visible_cells(eye)else{return false};
    put(at,p.wall,first,width,owner,buf,map)
}
fn put(at:usize,ink:u16,first:u16,width:u16,owner:u8,buf:&[u16;4000],map:&mut[u16;1000])->bool{
    if owner==0{return false}
    let start=at/25*2+at%25*160;
    let token=(owner as u16)<<8|ink;
    for cell in 0..width as usize{
        if map[at+25*cell]!=ink*0x1111{return false}
        let j=start+2*cell;
        if [j,j+1,j+80,j+81].iter().any(|&i|buf[i]!=token){return false}
    }
    for cell in 0..width as usize{map[at+25*cell]=(ink<<12)|(first+cell as u16);}
    true
}

/// Position horizontale en pixels, puis sélection de l'une des quatre
/// variantes espacées de deux pixels dans la cellule. La première variante
/// se trouve à `p.first`, les trois suivantes sont contiguës à `other`.
/// Les images d'une variante doivent tenir dans la largeur de la plaque.
///
/// ```
/// use ir68_3d::{city::Eye16,wallmarks::Panel,surface_id::phase};
/// let p=Panel{x:1,y:0,z:64,wall:4,first:4050,width:3};
/// let q=phase(p,Eye16{x:0,y:0,z:0},4067).unwrap();
/// assert_eq!(q.first,4070);
/// ```
pub fn phase(mut p:Panel,eye:Eye16,other:u16)->Option<Panel>{
    let at=p.address(eye)?;
    let delta=p.x as i64*16-eye.x as i64;
    let depth=p.z as i64*16-eye.z as i64;
    let pixels=160+delta*256/depth;
    let offset=((pixels-(at/25)as i64*8).clamp(0,7)/2)as u16;
    if offset>0{
        p.first=other.checked_add((offset-1)*p.width)?;
        if p.first>4096-p.width{return None}
    }
    Some(p)
}

/// Colonne d'effet ancrée au-dessus d'un point dans le monde.
/// Les cellules sont lues du bas vers le haut et doivent toutes contenir
/// le ciel attendu. Une colonne masquée ou hors champ reste intacte.
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Column{pub x:i16,pub y:i16,pub z:i16,pub height:u16}
impl Column{
    pub fn draw(self,eye:Eye16,first:u16,sky:u16,map:&mut[u16;1000])->bool{
        if sky>14 || !(1..=21).contains(&self.height) || first>4096-self.height{return false}
        let p=Panel{x:self.x,y:self.y,z:self.z,wall:sky,first,width:1};
        let Some(at)=p.address(eye)else{return false};
        let n=self.height as usize;
        if at%25<n || map[at-n..at].iter().any(|&w|w!=sky*0x1111){return false}
        for j in 0..n{map[at-1-j]=sky<<12|(first+j as u16);}
        true
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    const E:Eye16=Eye16{x:0,y:0,z:0};
    const P:Panel=Panel{x:0,y:0,z:64,wall:4,first:4050,width:3};
    #[test]fn clipping(){
        let mut m=[0x4444;1000];let b=[0x0104;4000];
        let left=Panel{x:-41,..P};let right=Panel{x:38,..P};
        assert!(!apply(left,E,1,&b,&mut m));
        assert!(apply_clipped(left,E,1,&b,&mut m));
        assert_eq!((m[11],m[36],m[61]),(0x4000+4051,0x4000+4052,0x4444));
        assert!(apply_clipped(right,E,1,&b,&mut m));
        assert_eq!(m[986],0x4000+4050);
        assert!(Panel{x:-45,..P}.visible_cells(E).is_none());
        assert!(Panel{x:40,..P}.visible_cells(E).is_none());
        assert!(Panel{first:4095,..left}.visible_cells(E).is_none());
    }
    #[test]fn clipped_hidden(){
        let mut m=[0x4444;1000];let mut b=[0x0104;4000];
        b[22*80+3]=0x0204;
        assert!(!apply_clipped(Panel{x:-41,..P},E,1,&b,&mut m));
        assert_eq!(m,[0x4444;1000]);
    }
    #[test]fn occluded(){
        let mut buf=[0x0104;4000];let mut map=[0x4444;1000];
        let saved=map;
        for i in [1800,1801,1880,1881,1805,1885]{
            buf[i]=0x0204;
            assert!(!apply(P,E,1,&buf,&mut map));
            assert_eq!(map,saved);
            buf[i]=0x0104;
        }
        assert!(apply(P,E,1,&buf,&mut map));
        assert!(!apply(P,E,1,&buf,&mut map));
    }
    #[test]fn boundaries(){
        assert_eq!(phase(P,E,4067).unwrap().first,4050);
        assert!(phase(Panel{x:1,..P},E,4094).is_none());
        assert!(phase(Panel{z:31,..P},E,4067).is_none());
    }
    #[test]fn column(){
        let c=Column{x:0,y:0,z:64,height:4};
        let mut map=[0x1111;1000];map[508]=0x1121;
        assert!(!c.draw(E,4080,1,&mut map));assert_eq!(map[510],0x1111);
        map[508]=0x1111;
        assert!(c.draw(E,4080,1,&mut map));assert_eq!(map[507],0x1ff3);
    }
}

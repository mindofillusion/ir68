//! Composition opaque par ligne et sélection du premier plan.
//!
//! ```
//! use ir68_3d::compositor::{Line,Layer,choose};
//! let mut line=Line::new();
//! line.paint(10,18,1).unwrap();
//! line.paint(16,26,1).unwrap();
//! let mut runs=Vec::new();
//! line.emit(|x,n,c|runs.push((x,n,c)));
//! assert_eq!(runs,[(10,16,1)]);
//! assert_eq!(choose(76,50,30,Some(20),true),Some(Layer::Merged));
//! ```
/// Zéro est transparent. L'indice 4 représente une écriture opaque du fond.
/// Les écritures les plus récentes gagnent, même si elles effacent un objet.
pub struct Line([u8;320]);
impl Default for Line {fn default()->Self{Self::new()}}
impl Line {
    pub const fn new()->Self{Self([0;320])}
    #[inline(always)]
    pub fn clear(&mut self){for v in &mut self.0{*v=0;}}
    /// Intervalle demi-ouvert. Le code appelant doit déjà avoir effectué la coupe.
    /// Renvoie le nombre de pixels recouverts par cette écriture.
    #[inline(always)]
    pub fn paint(&mut self,x:u16,end:u16,color:u8)->Option<u16>{
        if x>=end||end>320||color>3{return None;}
        let s=&mut self.0[x as usize..end as usize];
        let count=s.iter().filter(|&&c|c!=0).count()as u16;
        for v in s{*v=if color==0{4}else{color};}
        Some(count)
    }
    #[inline(always)]
    pub fn pixels(&self)->&[u8;320]{&self.0}
    /// Émet de gauche à droite les tronçons visibles de 1 à 16 pixels.
    #[inline(always)]
    pub fn emit(&self,mut send:impl FnMut(u16,u16,u8)){
        let mut i=0;
        while i<320{
            let c=self.0[i];
            let start=i;i+=1;
            if c==0{continue;}
            while i<320 && i-start<16 && self.0[i]==c{i+=1;}
            send(start as u16,(i-start)as u16,if c==4{0}else{c});
        }
    }
}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(u8)]
pub enum Layer{Direct=0,Merged=1,Fix=2}
/// Borne prudente si toutes les colonnes peuvent tomber sur une même ligne.
/// Soustraire les autres couches avant l'appel. Le FIX est réservé au premier plan.
/// Un plan précalculé ne peut être retenu qu'après comparaison exacte de son entrée.
pub fn choose(free:u16,rear:u16,front:u16,merged:Option<u16>,fix:bool)->Option<Layer>{
    let left=free.min(96).checked_sub(rear)?;
    if front<=left{return Some(Layer::Direct);}
    if matches!(merged,Some(m)if m<=left){return Some(Layer::Merged);}
    if fix{Some(Layer::Fix)}else{None}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn overlap(){
        let mut s=Line::new();
        assert_eq!(s.paint(288,320,2),Some(0));
        assert_eq!(s.paint(300,317,0),Some(17));
        assert_eq!(s.paint(300,321,1),None);
        assert!(s.paint(2,2,1).is_none());
        let mut r=std::vec::Vec::new();
        s.emit(|x,n,c|r.push((x,n,c)));
        assert_eq!(r,[(288,12,2),(300,16,0),(316,1,0),(317,3,2)]);
        s.clear();assert!(s.pixels().iter().all(|&x|x==0));
    }
    #[test]fn capacity(){
        assert_eq!(choose(76,50,26,None,false),Some(Layer::Direct));
        assert_eq!(choose(76,50,27,Some(26),true),Some(Layer::Merged));
        assert_eq!(choose(76,50,27,Some(27),true),Some(Layer::Fix));
        assert_eq!(choose(76,50,27,None,false),None);
        assert_eq!(choose(76,77,1,Some(1),true),None);
        assert_eq!(choose(192,97,0,None,true),None);
    }
    #[test]fn roundtrip(){
        let mut s=Line::new();
        for j in 0..400{
            let x=j*17%320;
            s.paint(x,(x+1+j%39).min(320),(j%4)as u8).unwrap();
            let mut t=Line::new();
            s.emit(|a,n,c|{assert!((1..=16).contains(&n));t.paint(a,a+n,c).unwrap();});
            assert_eq!(s.pixels(),t.pixels());
        }
    }
}

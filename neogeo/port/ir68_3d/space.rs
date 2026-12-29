//! Occultation d'un maillage après rotation 3D et projection en perspective.
//!
//! ```
//! use ir68_3d::space::View;
//! let v=View { basis:[[32767,0,0],[0,32767,0],[0,0,32767]],
//!              origin:[0,0,600], center:[160,100] };
//! assert_eq!(v.vertex([0,0,0],400).unwrap().pixel,[160,100]);
//! ```
use crate::{Matrix,V,projection,coverage::{Triangle,Coverage,HiddenRange}};
/// Les lignes de la matrice Q15 donnent les trois axes caméra.
/// L'origine est exprimée en unités caméra et le centre en pixels.
#[derive(Clone,Copy,Debug)]
pub struct View { pub basis:Matrix, pub origin:V, pub center:[i16;2] }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Vertex { pub camera:V, pub pixel:[i16;2] }
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Reject { Overflow, Depth, Projection, Topology, Flat, Outside }
impl View {
    /// Le masque est formé uniquement de surfaces opaques dont la profondeur
    /// maximale est front_max. Toute égalité de profondeur interdit la preuve.
    pub fn vertex(&self,p:V,front_max:i16)->Result<Vertex,Reject>{
        let mut v=[0;3];
        for i in 0..3 {
            let r=self.basis[i];
            let mut n=0i32;
            for k in 0..3 {
                n=n.checked_add(r[k] as i32*p[k] as i32).ok_or(Reject::Overflow)?;
            }
            let t=i16::try_from(n>>15).map_err(|_|Reject::Overflow)?;
            v[i]=t.checked_add(self.origin[i]).ok_or(Reject::Overflow)?;
        }
        if front_max<64 || v[2]<=front_max {return Err(Reject::Depth);}
        let [x,y]=projection::project(v).map_err(|_|Reject::Projection)?;
        let u=self.center[0].checked_add(x).ok_or(Reject::Overflow)?;
        let w=self.center[1].checked_sub(y).ok_or(Reject::Overflow)?;
        if !(0..320).contains(&u) || !(0..200).contains(&w){return Err(Reject::Outside);}
        Ok(Vertex{camera:v,pixel:[u,w]})
    }
    /// Préparation sans allocation. Un seul calcul par sommet partagé.
    /// Les indices sont dans l'ordre de dessin. Aucun tri en profondeur.
    /// Revenir au dessin général en cas d'erreur, sans réutiliser les sorties.
    pub fn mesh<const N:usize>(&self,points:&[V;N],faces:&[[u16;3]],front_max:i16,
                               screen:&mut [Triangle])->Result<[Vertex;N],Reject>{
        if faces.is_empty() || faces.len()!=screen.len(){return Err(Reject::Topology);}
        let mut projected=[Vertex{camera:[0;3],pixel:[0;2]};N];
        for i in 0..N {projected[i]=self.vertex(points[i],front_max)?;}
        for (face,dst) in faces.iter().zip(screen){
            let mut t=[[0;2];3];
            for j in 0..3 {
                t[j]=projected.get(face[j] as usize).ok_or(Reject::Topology)?.pixel;
            }
            for (i,j) in [(0,1),(1,2),(0,1)] {
                if t[i][1]>t[j][1]{t.swap(i,j);}
            }
            if t[0][1]==t[1][1] || t[1][1]==t[2][1]{return Err(Reject::Flat);}
            *dst=t;
        }
        Ok(projected)
    }
}
/// Une plage n'est valable que pour les mêmes pixels projetés avec un
/// décalage entier horizontal. Un déplacement 3D impose une nouvelle vue.
pub fn interval(mask:&Coverage,projected:&[Triangle],lo:i16,hi:i16)->Option<HiddenRange>{
    HiddenRange::prepare(mask,projected,lo,hi)
}
#[cfg(test)]
mod tests{
    use super::*;
    fn view()->View{View{basis:[[32767,0,0],[0,32767,0],[0,0,32767]],origin:[0,0,600],center:[160,100]}}
    #[test]fn invalid(){
        let mut v=view();
        assert_eq!(v.vertex([0;3],600),Err(Reject::Depth));
        assert_eq!(v.vertex([0,0,-200],400),Err(Reject::Depth));
        assert_eq!(v.vertex([7800,0,0],400),Err(Reject::Outside));
        v.basis[1]=[-32768;3];
        assert_eq!(v.vertex([-32768;3],400),Err(Reject::Overflow));
    }
    #[test]fn shared(){
        let points=[[0,0,0],[0,10,8],[6,20,-7]];
        let mut out=[[[0;2];3];1];
        assert!(view().mesh(&points,&[[0,1,2]],400,&mut out).is_ok());
        assert_eq!(view().mesh(&points,&[[0,1,3]],400,&mut out),Err(Reject::Topology));
        assert_eq!(view().mesh(&points,&[[0,0,1]],400,&mut out),Err(Reject::Flat));
    }
    #[test]fn depth_changes_scale(){
        let mut v=view();
        let a=v.vertex([60,0,0],400).unwrap();
        v.origin[2]+=600;
        let b=v.vertex([60,0,0],400).unwrap();
        assert!(a.pixel[0]>b.pixel[0]);
    }
}

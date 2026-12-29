//! Contours autonomes. La caméra soustrait l’œil puis applique trois lignes Q14.
//! Les triangles indexés restent convexes au découpage. Un indice local est un octet.
//!
//! ```
//! use ir68_3d::scene::{Camera,Contour,render};
//! let camera = Camera::at([0;3]);
//! let vertices = [[-20,0,40],[80,40,200],[0,-60,200]];
//! let mut out = [Contour::EMPTY];
//! render(&camera,&vertices,&[[0,1,2]],&mut [[0;3];3],&mut out).unwrap();
//! assert_eq!(out[0].len,4);
//! ```
use crate::{Matrix,V,visibility::product};

/// Erreurs explicites. Ignorer la sortie partielle en cas d'erreur.
#[repr(u16)]
#[derive(Copy,Clone,Debug,Eq,PartialEq)]
pub enum Fault { Capacity=1, Index=2, Domain=3, Polygon=4 }

/// Unité locale. Chaque composante relative et transformée appartient à ±16383.
/// Les coefficients Q14 sont compris entre -16384 et 16384 inclus.
#[repr(C)]
#[derive(Copy,Clone)]
pub struct Camera { pub eye:V, pub rows:Matrix }
impl Camera {
    /// Axe Z positif vers l'avant et Y positif vers le bas.
    pub const fn at(eye:V)->Self {
        Self{eye,rows:[[16384,0,0],[0,16384,0],[0,0,16384]]}
    }
    #[inline(always)]
    fn convert(&self,p:V)->Result<V,Fault>{
        let mut r=[0;3];
        for ((x,y),d) in p.iter().zip(self.eye.iter()).zip(r.iter_mut()){
            *d=bounded(*x as i32-*y as i32)?;
        }
        let mut out=[0;3];
        for (row,v) in self.rows.iter().zip(out.iter_mut()){
            let n=product(row[0],r[0])+product(row[1],r[1])+product(row[2],r[2]);
            *v=bounded(n>>14)?;
        }
        Ok(out)
    }
}
#[inline(always)]
fn bounded(n:i32)->Result<i16,Fault>{
    if (-16383..=16383).contains(&n) {Ok(n as i16)} else {Err(Fault::Domain)}
}

/// Limites géométriques 0..=320 et 0..=200. La rastérisation exclut le bord
/// inférieur et le bord droit. Le troisième champ conserve la profondeur Z.
#[repr(C)]
#[derive(Copy,Clone,Debug,Eq,PartialEq)]
pub struct Contour { pub len:u16, pub points:[V;8] }
impl Contour {
    pub const EMPTY:Self=Self{len:0,points:[[0;3];8]};
    #[inline(always)]
    fn push(&mut self,v:V)->Result<(),Fault> {
        if let Some(q)=self.points.get_mut(self.len as usize){
            *q=v;self.len+=1;Ok(())
        } else {Err(Fault::Polygon)}
    }
    /// Seuls ces sommets sont définis après la découpe.
    #[inline(always)]
    pub fn vertices(&self)->&[V]{self.points.get(..self.len as usize).unwrap_or(&[])}
}
#[inline(always)]
fn ratio(n:i32,d:u16)->i16{
    // |quotient| <= 32766, d dans 1..=65532.
    #[cfg(target_arch="m68k")]
    unsafe {
        extern "C" {fn ir68_ratio106(n:i32,d:u32)->i32;}
        ir68_ratio106(n,d as u32) as i16
    }
    #[cfg(not(target_arch="m68k"))]
    { (n/d as i32) as i16 }
}
#[inline(always)]
fn margin([x,y,z]:V,k:u16)->i16 {
    match k {0=>z-64,1=>z+x,2=>z-x,3=>z+y,_=>z-y}
}
#[inline(always)]
fn edge(a:V,b:V,da:i16,db:i16,k:u16)->V{
    // Toujours partir de l’intérieur, même si deux faces parcourent
    // l’arête commune en sens inverse.
    let d=(da as i32-db as i32) as u16;
    let mix=|i:i16,j:i16| i+ratio(product(j-i,da),d);
    let z=if k==0 {64} else {mix(a[2],b[2])};
    let x=match k {1=>-z,2=>z,_=>mix(a[0],b[0])};
    let y=match k {3=>-z,4=>z,_=>mix(a[1],b[1])};
    [if k>=3 {x.max(-z).min(z)} else {x},y,z]
}
#[inline(always)]
fn face(t:[V;3],out:&mut Contour)->Result<(),Fault> {
    out.len=0;
    let mask=|[x,y,z]:V| (z<64) as u16 | (((x < -z) as u16)<<1) |
        (((x>z) as u16)<<2) | (((y < -z) as u16)<<3) | (((y>z) as u16)<<4);
    let [m,n,r]=t.map(mask);
    if m&n&r!=0 {return Ok(())}
    let outside = m|n|r;
    if outside==0 {
        for [x,y,z] in t {
            out.push([160+ratio(product(x,160),z as u16),100+ratio(product(y,100),z as u16),z])?;
        }
        return Ok(())
    }
    let mut a=Contour::EMPTY;
    for p in t {a.push(p)?;}
    let mut b=Contour::EMPTY;
    let (mut src,mut dst)=(&mut a,&mut b);
    out.len=0;
    // Avant la première coupe, le masque classe exactement les trois sommets.
    // Les intersections arrondies doivent repasser par tous les plans suivants.
    for k in (outside.trailing_zeros() as u16)..5 {
        let v=src.vertices();
        let Some(&last)=v.last() else { return Ok(()) };
        let mut prev=last;
        let mut dp=margin(prev,k);
        dst.len=0;
        for &p in v {
            let d=margin(p,k);
            if d<0 && dp>0 {dst.push(edge(prev,p,dp,d,k))?;}
            if d>0 && dp<0 {dst.push(edge(p,prev,d,dp,k))?;}
            if d>=0 {dst.push(p)?;}
            prev=p;dp=d;
        }
        core::mem::swap(&mut src,&mut dst);
    }
    if src.len>=3 {
        for &[x,y,z] in src.vertices(){
            out.push([160+ratio(product(x,160),z as u16),100+ratio(product(y,100),z as u16),z])?;
        }
    }
    Ok(())
}
/// Une entrée de sortie par face, de longueur zéro si elle est invisible.
/// Découpe à Z=64 et aux quatre limites du champ. Aucune distance maximale
/// de visibilité dans ce repère local. Utiliser le module clipping en amont.
/// Un maillage plus grand se découpe hors ligne en groupes de faces entières.
/// Conserver les mêmes coordonnées pour chaque sommet partagé entre groupes.
#[inline(always)]
pub fn render(camera:&Camera,vertices:&[V],faces:&[[u8;3]],scratch:&mut[V],out:&mut[Contour])->Result<(),Fault>{
    if vertices.len()>256 || vertices.len()>scratch.len() || faces.len()>out.len(){return Err(Fault::Capacity)}
    for row in &camera.rows {for &c in row {if !(-16384..=16384).contains(&c) {return Err(Fault::Domain)}}}
    for (&p,v) in vertices.iter().zip(scratch.iter_mut()){*v=camera.convert(p)?;}
    for (&[a,b,c],o) in faces.iter().zip(out.iter_mut()){
        let get=|i:u8| if (i as usize)<vertices.len() {
            scratch.get(i as usize).copied().ok_or(Fault::Index)
        }else{Err(Fault::Index)};
        face([get(a)?,get(b)?,get(c)?],o)?;
    }
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn capacity(){
        let c=Camera::at([0;3]);
        let mut o=[Contour::EMPTY];
        let mut s=[[0;3];256];
        assert_eq!(render(&c,&[[0;3];257],&[],&mut s,&mut o),Err(Fault::Capacity));
        assert_eq!(render(&c,&[[0;3];3],&[[0,3,1]],&mut s,&mut o),Err(Fault::Index));
        assert_eq!(render(&c,&[[0;3];3],&[[0,2,1]],&mut s,&mut []),Err(Fault::Capacity));
        assert_eq!(render(&c,&[[0,0,16384]],&[],&mut s,&mut o),Err(Fault::Domain));
    }
    #[test] fn plane(){
        let mut q=Contour::EMPTY;
        face([[0,0,64],[-64,64,64],[64,64,64]],&mut q).unwrap();
        assert_eq!(q.vertices(),&[[160,100,64],[0,200,64],[320,200,64]]);
        face([[-5,0,63],[5,4,0],[0,2,-100]],&mut q).unwrap();
        assert_eq!(q.len,0);
    }
}

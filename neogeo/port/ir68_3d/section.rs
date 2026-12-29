//! Solides convexes qui franchissent le plan proche ou se croisent.
//!
//! Chaque case garde la plus grande profondeur inverse, puis la plus
//! grande encre en cas d’égalité. On peut inverser les appels à
//! [Surface::draw] sans changer l’image. Pour des intervalles disjoints,
//! le chemin léger [crate::solid::depth_order] reste disponible.
//!
//! ~~~
//! use ir68_3d::{section::Surface,solid::{Solid,Style}};
//! let cube=Solid::cuboid([-8,-8,56],[8,8,72]).unwrap();
//! let mut buf=Surface::new();
//! let cut=buf.draw(&cube,[0;3],Style([4,3,4,3,5,5]),6).unwrap();
//! assert!(cut);
//! assert_eq!(buf.ink[22*80+40],6);
//! ~~~
use crate::solid::{Solid,Style,Fault,FACES};
const NEAR:i32=64;
type V=[i32;3];
#[derive(Clone,Copy,Default)]
struct Point { x:i32,y:i32,q:i32 }
impl Point {
    fn new(x:i32,y:i32,q:i32)->Result<Self,Fault>{
        let (x,y)=(640+x,352-y);
        if !(-4096..=4095).contains(&x)||!(-4096..=4095).contains(&y){
            return Err(Fault::Domain)
        }
        Ok(Self{x,y,q})
    }
    fn project([x,y,z]:V)->Result<Self,Fault>{
        let axis=|v:i32|{let a=v*2048/z;(a+a.signum())/2};
        Self::new(axis(x),axis(y),(1<<20)/z)
    }
    // Point du plan Z=64. Orienter systématiquement depuis l’extérieur
    // évite un résultat dépendant du sens de parcours de l’arête.
    fn cut(mut a:V,mut b:V)->Result<Self,Fault>{
        if a[2]>b[2] {core::mem::swap(&mut a,&mut b)}
        let axis=|i:usize|16*a[i]+(16*(b[i]-a[i])*(NEAR-a[2]))/(b[2]-a[2]);
        Self::new(axis(0),axis(1),1<<14)
    }
}

#[derive(Clone,Copy)]
struct Span { l:i32, r:i32, ql:i32, qr:i32 }
const EMPTY:Span=Span{l:4096,r:-4097,ql:0,qr:0};
type Rows=[Span;42];
fn bound(t:i32)->i32 {((t+7)>>4).clamp(0,42)}
fn edge(rows:&mut Rows,mut a:Point,mut b:Point){
    if a.y>b.y {core::mem::swap(&mut a,&mut b)}
    let dy=b.y-a.y;
    for row in bound(a.y)..bound(b.y) {
        let v=16*row+8-a.y;
        let n=(b.x-a.x)*v;
        let x=a.x+n/dy+i32::from(n%dy>0);
        let q=a.q+(b.q-a.q)*v/dy;
        let s=&mut rows[row as usize];
        if x<s.l {s.l=x;s.ql=q;}
        if x>s.r {s.r=x;s.qr=q;}
    }
}

/// Grille 80 × 50, dont 80 × 42 cases avec profondeur. Utiliser une seule
/// instance par vue. Le plan de profondeur occupe 6 720 octets.
pub struct Surface {
    /// Indices de couleur 0 à 14. Les huit dernières lignes sont réservées.
    pub ink:[u16;4000],
    depth:[u16;3360],
}
impl Default for Surface {fn default()->Self {Self::new()}}
impl Surface {
    pub const fn new()->Self {Self{ink:[0;4000],depth:[0;3360]}}
    /// Réinitialiser la zone 3D de la vue. La ligne 22 débute le sol.
    pub fn clear(&mut self,sky:u16,ground:u16)->Result<(),Fault>{
        if sky>14||ground>14{return Err(Fault::Ink)}
        self.ink[..1760].fill(sky);
        self.ink[1760..3360].fill(ground);
        self.depth.fill(0); Ok(())
    }
    /// Inverse de Z multiplié par 2²⁰. Zéro représente le fond.
    pub fn inverse(&self)->&[u16;3360]{&self.depth}
    fn paint(&mut self,rows:&Rows,ink:u16){
        for (y,s) in rows.iter().enumerate(){
            let l=((s.l+7)>>4).max(0);
            let r=((s.r+7)>>4).min(80);
            if l>=r {continue}
            // Le numérateur conserve le signe de la pente sur tout le segment.
            // Interpoler la valeur absolue puis rétablir la troncature vers zéro.
            let delta = s.qr - s.ql;
            let n = (16*l + 8 - s.l) * delta.abs();
            let start = y*80 + l as usize;
            crate::span_step::walk(n, 16*delta.abs(), s.r-s.l, (r-l) as usize, |k, v| {
                let q = (s.ql + if delta < 0 { -v } else { v }) as u16;
                let i = start+k;
                if (q,ink) > (self.depth[i],self.ink[i]) {
                    self.depth[i]=q; self.ink[i]=ink;
                }
            });
        }
    }

    /// Dessiner un hexaèdre convexe fermé en coordonnées monde.
    /// La caméra est translatée par eye, centre optique (160,88).
    /// Domaine après translation, X et Y de −1024 à 1023 et Z de
    /// −4096 à 8191. Refus avant écriture si la projection dépasse la
    /// fenêtre numérique de [crate::solid::Solid::project].
    /// La couleur cap ferme la section à Z=64. Renvoie vrai si la boîte
    /// franchit le plan, y compris si la section est hors écran.
    pub fn draw(&mut self,solid:&Solid,eye:V,style:Style,cap:u16)->Result<bool,Fault>{
        if cap>14||style.0.iter().any(|&v|v>14){return Err(Fault::Ink)}
        let mut xyz=solid.0;
        let mut projected=[Point::default();8];
        let mut inside=0;
        for (i,p) in xyz.iter_mut().enumerate(){
            for j in 0..3{p[j]=p[j].checked_sub(eye[j]).ok_or(Fault::Overflow)?;}
            let [x,y,z]=*p;
            if !(-1024..1024).contains(&x)||!(-1024..1024).contains(&y)
                ||!(-4096..8192).contains(&z){return Err(Fault::Domain)}
            if z>=NEAR {projected[i]=Point::project(*p)?;inside+=1;}
        }
        if inside==0 {return Ok(false)}
        let cut=inside<8;
        let mut faces=[[Point::default();8];6];
        let mut sizes=[0;6];
        if cut {
            // Les deux faces d'une arête partagent la même intersection.
            // Un octet par arête désigne la première copie déjà validée.
            let mut saved = [u8::MAX; 12];
            for (i, ids) in FACES.iter().enumerate() {
                for j in 0..4 {
                    let (a,b) = (ids[j],ids[(j+1)%4]);
                    let keep = xyz[a][2] >= NEAR;
                    if keep { faces[i][sizes[i]]=projected[a]; sizes[i]+=1; }
                    if keep == (xyz[b][2] >= NEAR) { continue; }
                    let edge = if a/4 != b/4 { 8+a%4 }
                               else if (a+1)%4 == b%4 { a } else { b };
                    let at = saved[edge] as usize;
                    faces[i][sizes[i]] = if at == u8::MAX as usize {
                        saved[edge] = (8*i + sizes[i]) as u8;
                        Point::cut(xyz[a],xyz[b])?
                    } else {
                        faces[at/8][at%8]
                    };
                    sizes[i]+=1;
                }
            }
        } else {
            for (i, ids) in FACES.iter().enumerate() {
                faces[i][..4].copy_from_slice(&ids.map(|k| projected[k]));
            }
            sizes.fill(4);
        }
        let mut lid=[EMPTY;42];
        for (i,f) in faces.iter().enumerate(){
            let n=sizes[i];
            if n<3 {continue}
            let area = if !cut {
                crate::span_step::area(core::array::from_fn(|k| [f[k].x, f[k].y]))
            } else {
                let mut area=0;
                for k in 0..n {
                    let (a,b)=(f[k],f[(k+1)%n]);
                    area+=a.x*b.y-b.x*a.y;
                    if a.q==16384 && b.q==16384 { edge(&mut lid,a,b); }
                }
                area
            };
            if area<=0 {continue}
            let mut rows=[EMPTY;42];
            for k in 0..n {edge(&mut rows,f[k],f[(k+1)%n])}
            self.paint(&rows,style.0[i]);
        }
        if cut {self.paint(&lid,cap)}
        Ok(cut)
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn beam(s:i32)->Solid{
        let mut b=Solid::cuboid([-240,-84,1024],[240,84,1088]).unwrap();
        for p in &mut b.0 {p[2]+=p[0]*s}
        b
    }
    #[test] fn crossing(){
        let (mut a,mut b)=(Surface::new(),Surface::new());
        for shift in (-128..128).step_by(7){
            a.clear(1,2).unwrap();b.clear(1,2).unwrap();
            for s in [-1,1] {
                for (u,k) in [(&mut a,s),(&mut b,-s)]{
                    u.draw(&beam(k),[shift,0,0],Style([(6+k)as u16;6]),8).unwrap();
                }
            }
            assert_eq!(a.ink,b.ink);assert_eq!(a.depth,b.depth);
        }
        a.clear(0,0).unwrap();
        for k in [-1,1]{a.draw(&beam(k),[0;3],Style([(6+k)as u16;6]),8).unwrap();}
        assert_eq!((a.ink[22*80+36],a.ink[22*80+44]),(7,5));
    }
    #[test]fn grazing(){
        let mut a=Surface::new();
        let cube=Solid::cuboid([-8,-8,56],[8,8,72]).unwrap();
        for eye in -10..=10 {
            a.clear(1,2).unwrap();
            let cut=a.draw(&cube,[0,0,eye],Style([4;6]),8).unwrap();
            assert_eq!(cut,(-7..=8).contains(&eye));
            assert_eq!(a.ink[22*80+40],if eye>8{2}else if cut {8}else{4});
        }
        let old=a.ink;
        assert_eq!(a.draw(&cube,[0;3],Style([15;6]),1),Err(Fault::Ink));
        assert_eq!(a.draw(&cube,[900,0,0],Style([1;6]),1),Err(Fault::Domain));
        assert_eq!(a.ink,old);
        assert!(a.ink[3360..].iter().all(|&v|v==0));
    }
    #[test]fn cuts_are_symmetric(){
        for z in -128..64 {
            let (a,b)=([12,-4,z],[11,8,65]);
            let (p,q)=(Point::cut(a,b).unwrap(),Point::cut(b,a).unwrap());
            assert_eq!((p.x,p.y,p.q),(q.x,q.y,q.q));
        }
    }
}

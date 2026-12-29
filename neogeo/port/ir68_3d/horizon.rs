//! Occultation opaque par intervalles. Les pixels sont échantillonnés au centre.
//! La mémoire de travail contient uniquement des indices de triangles.
//!
//! ```
//! use ir68_3d::horizon::{Triangle, resolve, EMPTY};
//! let t = Triangle{v:[[0,0,100],[64,0,100],[0,64,100]],id:4,priority:1};
//! let mut line = [EMPTY;320];
//! let stats=resolve(&[t],&mut line,8,|y,x,end,id| {
//!     assert_eq!(id,4); assert!(y<64 && x<end);
//! }).unwrap();
//! assert_eq!(stats.height,1);
//! ```
use crate::V;
/// Aucun triangle ne peut utiliser cet identifiant.
pub const EMPTY:u16=65535;
/// ID stable de face. Priorité supérieure en cas d’égalité des profondeurs.
/// L'opacité physique prime sur la priorité de distance.
#[repr(C)]
#[derive(Copy,Clone,Debug)]
pub struct Triangle {pub v:[V;3],pub id:u16,pub priority:u16}
/// Limites de la vue, nombre de triangles ou de mots insuffisant.
#[derive(Copy,Clone,Debug,Eq,PartialEq)]
pub enum Fault { Domain, Capacity }
/// Indicateurs de charge. Comparaisons compte les évaluations de profondeur.
#[derive(Default,Debug)]
pub struct Stats {
    pub height:usize, pub visits:u64,pub intervals:u64,pub comparisons:u64,
    pub splits:u64,pub emitted:u64,pub mask_skips:u64
}
fn cross(a:V,b:V,c:V)->i32{
    (b[0]-a[0]) as i32*(c[1]-a[1]) as i32-(b[1]-a[1]) as i32*(c[0]-a[0]) as i32
}
fn line(a:V,b:V,y:i32)->(i32,i32,bool){
    let dx=(b[0]-a[0])as i32;
    let dy=(b[1]-a[1])as i32;
    (-2*dy,dx*(2*y+1-2*a[1]as i32)-dy*(1-2*a[0]as i32),dy<0 || (dy==0 && dx>0))
}
impl Triangle {
    fn valid(&self)->bool {
        self.id!=EMPTY && self.v.iter().all(|&[x,y,z]|(0..=320).contains(&x)&&(0..=200).contains(&y)&&(64..=16383).contains(&z))
    }
    fn ordered(&self)->[V;3]{
        let [a,b,c]=self.v;
        if cross(a,b,c)<0 {[a,c,b]}else{self.v}
    }
    fn range(&self,y:i32)->Option<(usize,usize)>{
        let [a,b,c]=self.ordered();
        if cross(a,b,c)==0 {return None;}
        let (mut l,mut r)=(0,320);
        for (u,v) in [(a,b),(b,c),(c,a)] {
            let (dx,f,closed)=line(u,v,y);
            let bias=f-(!closed as i32);
            if dx>0 {l=l.max(-bias.div_euclid(dx));}
            else if dx<0 {r=r.min(1+bias.div_euclid(-dx));}
            else if bias<0 {return None;}
        }
        if l<r {Some((l as usize,r as usize))} else {None}
    }
    fn depth(&self,x:i32,y:i32)->(i64,i64){
        let [a,b,c]=self.ordered();
        // Les trois coefficients de 1/Z partagent un même dénominateur.
        // Au centre d’un pixel couvert, les poids sont positifs et leur
        // somme est 2 × aire orientée, au maximum 128 000.
        let z=a[2] as i64*b[2] as i64*c[2] as i64;
        let mut num=0;
        for (u,v,p) in [(b,c,a),(c,a,b),(a,b,c)]{
            let (dx,f,_)=line(u,v,y);
            num+=(dx*x+f)as i64*(z/p[2]as i64);
        }
        (num,z*cross(a,b,c)as i64*2)
    }
}
/// Grille 20 × 13 en cases de 16 pixels. Le compteur est conservateur.
/// Une case occupée par deux boîtes englobantes exige un test plus fin.
pub fn grid(faces:&[Triangle])->Result<[u16;260],Fault>{
    if faces.len()>65535 {return Err(Fault::Capacity)}
    let mut counts=[0;260];
    for t in faces {
        if !t.valid(){return Err(Fault::Domain)}
        let [a,b,c]=t.v;
        let cells=|k:usize| (a[k].min(b[k]).min(c[k]) as usize/16)..((a[k].max(b[k]).max(c[k]) as usize+15)/16);
        for y in cells(1){for x in cells(0){counts[y*20+x]+=1;}}
    }
    Ok(counts)
}
/// Produire les intervalles (y, début, fin exclusive, id) de haut en bas.
/// Un minimum de 320 mots permet de réduire la bande à une ligne.
/// Le tampon d'entrée et les éventuelles copies de sortie sont à compter séparément.
/// La fonction n'émet rien si les entrées sont invalides.
pub fn resolve(faces:&[Triangle],scratch:&mut[u16],requested:usize,
    mut emit:impl FnMut(u16,u16,u16,u16))->Result<Stats,Fault>{
    let height=requested.min(200).min(scratch.len()/320);
    if height==0 || faces.len()>65535 {return Err(Fault::Capacity)}
    if faces.iter().any(|t|!t.valid()){return Err(Fault::Domain)}
    let mut stats=Stats{height,..Stats::default()};
    for start in (0..200).step_by(height){
        let end=200.min(start+height);
        let work=&mut scratch[..(end-start)*320];
        work.fill(EMPTY);
        for (i,t) in faces.iter().enumerate(){
            stats.visits+=1;
            let [a,b,c]=t.v;
            let first=start.max(a[1].min(b[1]).min(c[1])as usize);
            let last=end.min(a[1].max(b[1]).max(c[1])as usize);
            if first>=last{continue}
            for y in first..last {
                let Some((mut x,r))=t.range(y as i32) else{continue};
                stats.intervals+=1;
                let row=&mut work[(y-start)*320..(y-start+1)*320];
                while x<r {
                    let old=row[x];
                    let mut right=x+1;
                    while right<r && row[right]==old{right+=1;}
                    if old==EMPTY { row[x..right].fill(i as u16); }
                    else {
                        let prev=&faces[old as usize];
                        let [a,b,c]=prev.v;
                        let back=a[2].max(b[2]).max(c[2]);
                        let front=a[2].min(b[2]).min(c[2]);
                        if t.v.iter().all(|p|p[2]>back) {stats.mask_skips+=1;}
                        else if t.v.iter().all(|p|p[2]<front) {row[x..right].fill(i as u16);}
                        else {
                            let mut better=|p:usize|{
                                stats.comparisons+=1;
                                let (n,d)=t.depth(p as i32,y as i32);
                                let (m,e)=prev.depth(p as i32,y as i32);
                                let l=n as i128*e as i128;let r=m as i128*d as i128;
                                l>r || (l==r && (t.priority>prev.priority ||
                                    (t.priority==prev.priority && t.id<prev.id)))
                            };
                            let left=better(x);
                            if right-x==1 || left==better(right-1) {
                                if left {row[x..right].fill(i as u16);}
                            }else{
                                let (mut lo,mut hi)=(x,right-1);
                                while hi-lo>1 {
                                    let mid=(lo+hi)/2;
                                    if better(mid)==left {lo=mid;}else{hi=mid;}
                                }
                                stats.splits+=1;
                                if left {row[x..hi].fill(i as u16);}else{row[hi..right].fill(i as u16);}
                            }
                        }
                    }
                    x=right;
                }
            }
        }
        for (dy,row) in work.chunks_exact(320).enumerate(){
            let id=|j:u16|if j==EMPTY{EMPTY}else{faces[j as usize].id};
            let mut x=0;
            while x<320{
                let face=id(row[x]);
                let mut right=x+1;
                while right<320 && id(row[right])==face{right+=1;}
                if face!=EMPTY{emit((start+dy)as u16,x as u16,right as u16,face);stats.emitted+=1;}
                x=right;
            }
        }
    }
    Ok(stats)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn no_partial(){
        let mut row=[0;320];
        assert_eq!(resolve(&[],&mut row[..319],1,|_,_,_,_|panic!()).unwrap_err(),Fault::Capacity);
        let bad=Triangle{v:[[0,0,63];3],id:5,priority:0};
        assert_eq!(resolve(&[bad],&mut row,1,|_,_,_,_|panic!()).unwrap_err(),Fault::Domain);
    }
    #[test] fn crossing(){
        let a=Triangle{v:[[0,0,64],[320,0,4096],[160,200,512]],id:1,priority:0};
        let b=Triangle{v:[[0,0,4096],[320,0,64],[160,200,512]],id:2,priority:0};
        let mut hits=[0;3];
        let s=resolve(&[a,b],&mut [0;320],1,|_,l,r,i|hits[i as usize]+=r-l).unwrap();
        assert_eq!(hits,[0,16000,16000]);
        assert!(s.splits>0);
    }
}

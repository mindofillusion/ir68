//! Décalcomanie FIX à taille apparente constante pour une courte plage de distances.
//!
//! L’ancrage suit la caméra. Le graphisme en indices de palette est fourni par
//! l’appelant à la compilation. L’encre 15 préserve le fond uni. Seules les
//! cellules encore égales au mot support sont remplacées, les autres restent
//! intactes. Pour distinguer deux surfaces de même couleur, utiliser
//! Sign::draw_tagged avec la grille des propriétaires produite par Strip.
//! Dessiner après les volumes et avant les détails prioritaires.
use crate::city::Eye16;

/// Seize décalages de deux pixels, trois colonnes de quatre tuiles par décalage.
pub const N:usize=16*12;
/// X, Y, profondeur en seizièmes d’unité. Fond FIX complet, contrôlé par égalité.
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Sign {pub x:i16,pub y:i16,pub depth:i16,pub wall:u16}
/// Découper un dessin de 18 × 26 pixels. Indice = 12 × (4 × phase Y + phase X)
/// + 4 × colonne + rangée. Les deux phases vont de 0 à 3.
/// Une tuile entièrement transparente peut être remplacée par le mot nul.
pub fn tile(src:&[u8;18*26],i:usize)->Option<[u8;64]>{
    if i>=N{return None}
    let mut t=[15;64];
    for (p,v) in t.iter_mut().enumerate(){
        let x=(8*(i%12/4)+p%8).wrapping_sub(2*(i/12%4));
        let y=(8*(i%4)+p/8).wrapping_sub(2*(i/48));
        if x<18&&y<26{
            *v=src[18*y+x];
            if *v>15{return None}
        }
    }
    Some(t)
}
impl Sign{
    /// Focale 256, centre (160,88). Arrondi au pixel pair inférieur.
    /// Rejeter une emprise sortant des 40 × 21 tuiles du décor.
    pub fn project(self,eye:Eye16)->Option<(usize,usize)>{
        let d=self.depth as i64-eye.z as i64;
        if d<=0{return None}
        let x=(160+(self.x as i64-eye.x as i64)*256/d)&!1;
        let y=(88+(self.y as i64-eye.y as i64)*256/d)&!1;
        if !(0..296).contains(&x)||!(0..144).contains(&y){return None}
        Some((x as usize,y as usize))
    }
    /// Appliquer jusqu’à douze mots de la table précompilée. Retourner le nombre écrit.
    pub fn draw(self,eye:Eye16,table:&[u16;N],map:&mut[u16;1000])->usize{
        self.apply(eye,table,0,map,|_|true)
    }
    /// Pour un support uni, exiger que les quatre échantillons aient le même
    /// propriétaire non nul et la couleur attendue. Une occultation partielle
    /// bloque cette seule cellule de 8 × 8 pixels. Les autres restent indépendantes.
    pub fn draw_tagged(self,eye:Eye16,table:&[u16;N],owner:u8,buf:&[u16;4000],map:&mut[u16;1000])->usize{
        self.draw_shaded(eye,table,owner,self.wall>>12,buf,map)
    }
    /// Réutiliser les mêmes masques avec une autre encre de fond (0 à 14).
    /// Le mot nul reste vide. La couleur de fond de chaque mot non nul de la
    /// table doit être celle de self.wall. Les indices de motifs sont inchangés.
    pub fn draw_shaded(self,eye:Eye16,table:&[u16;N],owner:u8,shade:u16,buf:&[u16;4000],map:&mut[u16;1000])->usize{
        let ink=self.wall>>12;
        if owner==0||shade>=15||ink>=15||self.wall!=ink*0x1111{return 0}
        let token=((owner as u16)<<8)|shade;
        Self{wall:shade*0x1111,..self}.apply(eye,table,(shade^ink)<<12,map,|at|{
            let j=2*(at/25)+160*(at%25);
            [j,j+1,j+80,j+81].iter().all(|&k|buf[k]==token)
        })
    }
    fn apply(self,eye:Eye16,table:&[u16;N],xor:u16,map:&mut[u16;1000],visible:impl Fn(usize)->bool)->usize{
        let Some((x,y))=self.project(eye)else{return 0};
        let start=12*((x%8)/2+4*(y%8/2));
        let mut n=0;
        for i in 0..12{
            let at=25*(x/8+i/4)+y/8+i%4;
            let cell=&mut map[at];
            let w=table[start+i];
            if w!=0&&*cell==self.wall&&visible(at){*cell=w^xor;n+=1}
        }
        n
    }
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn owner_and_ink(){
        let mut map=[0x6666;1000];
        let mut buf=[0x0106;4000];
        let s=Sign{x:0,y:0,depth:256,wall:0x6666};
        let e=Eye16{x:0,y:0,z:0};
        buf[160*11+40+81]=0x0206;
        assert_eq!(s.draw_tagged(e,&[2;N],0,&buf,&mut map),0);
        assert_eq!(s.draw_tagged(e,&[2;N],1,&buf,&mut map),11);
        assert_eq!(map[511],0x6666);
        let mut m=[0x4444;1000];
        let mut table=[0x6123;N];table[1]=0;
        assert_eq!(s.draw_shaded(e,&table,1,4,&[0x104;4000],&mut m),11);
        assert_eq!(&m[511..513],&[0x4123,0x4444]);
    }
    #[test]fn phase_and_clipping(){
        let mut src=[15;468];src[467]=8;
        assert_eq!(tile(&src,N-1).unwrap()[63],8);
        assert!(tile(&src,N).is_none());
        let s=Sign{x:0,y:0,depth:256,wall:7};
        let eye=Eye16{x:0,y:0,z:0};
        assert_eq!(s.project(eye),Some((160,88)));
        assert!(s.project(Eye16{z:256,..eye}).is_none());
        assert!(s.project(Eye16{y:-56,..eye}).is_none());
        let mut map=[7;1000];map[511]=9;
        let mut table=[2;N];table[1]=0;
        assert_eq!(s.draw(eye,&table,&mut map),10);
        assert_eq!(&map[511..514],&[9,7,2]);
    }
}

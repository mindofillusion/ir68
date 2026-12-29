//! Vue perspective compacte pour la couche FIX. Quatre échantillons de
//! couleur par cellule de 8 × 8 pixels. Coordonnées caméra en unités entières,
//! X vers la droite, Y vers le bas. La focale vaut 48 échantillons.
//!
//! ```
//! use ir68_3d::panels::*;
//! let mut buf = Surface::new();
//! let wall = Panel { left:-20,right:20,top:-10,bottom:10,z:96,
//!                    slope:1,ink:3,velocity:[0;3] };
//! buf.draw(wall,[0;3],0,true).unwrap();
//! assert_eq!(buf.key[25*80+40],96*16+3);
//! let mut map=[0;1000];
//! buf.pack(&mut map);
//! ```
//! Une surface verticale est définie par Z = z + slope × X avant translation.
//! Borner les deux extrémités au domaine avant émission. Les surfaces qui
//! traversent le plan proche doivent être découpées en amont.
pub type Eye=[i16;3];
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Panel {
    pub left:i16,pub right:i16,pub top:i16,pub bottom:i16,
    pub z:i16,pub slope:i16,pub ink:u16,pub velocity:Eye,
}
/// L'index 15 est réservé à la couleur variable de la palette.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Fault{Domain,Near,Ink}
/// Profondeur caméra entière sur douze bits, couleur sur quatre bits.
/// Une égalité de profondeur se départage par le plus petit index.
pub struct Surface{pub key:[u16;4000]}
impl Surface{
    pub const fn new()->Self{Self{key:[0xfff0;4000]}}
    /// Fond plat et, si demandé, damier horizontal à Y = 40.
    pub fn clear(&mut self,eye:Eye,sky:u16,ground:bool)->Result<(),Fault>{
        if sky>14{return Err(Fault::Ink)}
        if !(-32..=24).contains(&eye[1]){return Err(Fault::Domain)}
        self.key.fill(0xfff0|sky);
        if ground{
            for y in 26..50{
                let z=(40-eye[1]as i32)*48/(y-25);
                for x in 0..80{
                    let a=(x-40)*z+eye[0]as i32*48;
                    let b=(z+eye[2]as i32)*48;
                    self.key[(y*80+x)as usize]=(z*16+3+(((a^b)>>11)&1))as u16;
                }
            }
        }
        Ok(())
    }
    /// Le mode sans profondeur sert au témoin de comparaison. Un rejet
    /// de domaine intervient avant la première écriture dans la surface.
    pub fn draw(&mut self,p:Panel,eye:Eye,t:i16,depth:bool)->Result<(),Fault>{
        if p.ink>14{return Err(Fault::Ink)}
        if !(-1..=1).contains(&p.slope)||p.left>p.right||p.top>p.bottom{return Err(Fault::Domain)}
        let shift=|i:usize|p.velocity[i]as i64*t as i64-eye[i]as i64;
        let (a,b)=(p.left as i64+shift(0),p.right as i64+shift(0));
        let (top,bot)=(p.top as i64+shift(1),p.bottom as i64+shift(1));
        let k=p.slope as i64;
        let base=p.z as i64+shift(2)-k*shift(0);
        if [a,b,top,bot].iter().any(|q|q.abs()>640)||!(8..=640).contains(&base){return Err(Fault::Domain)}
        if (base+k*a).min(base+k*b)<32{return Err(Fault::Near)}
        let left=(40+a*48/(base+k*a)).max(0);
        let right=(40+b*48/(base+k*b)).min(79);
        for x in left..=right{
            let z=base*48/(48-k*(x-40));
            let first=(25+top*48/z).max(0);
            let last=(25+bot*48/z).min(49);
            let key=z as u16*16+p.ink;
            for y in first..=last{
                let old=&mut self.key[(80*y+x)as usize];
                if !depth||key<*old{*old=key;}
            }
        }
        Ok(())
    }
    /// L'ordre colonne par colonne est celui de la VRAM. Charger 25 mots
    /// à partir de 0x7002 + 32 × colonne. Le quart supérieur gauche de
    /// chaque motif utilise la couleur 15 de la palette choisie.
    pub fn pack(&self,out:&mut[u16;1000]){
        for x in 0..40{for y in 0..25{
            let j=y*160+x*2;
            let c=|i:usize|self.key[j+i]&15;
            out[x*25+y]=(c(0)<<12)|(c(1)<<8)|(c(80)<<4)|c(81);
        }}
    }
}
/// Génération hors ligne de la banque S de 128 Kio. Les entrées avec
/// un chiffre 15 dans l'index sont inutilisées par le compositeur.
pub fn pattern(index:u16)->[u8;64]{
    let mut tile=[0;64];
    for y in 0..8{for x in 0..8{
        let k=(y/4)*2+x/4;
        tile[8*y+x]=if k==0{15}else{((index>>(12-4*k))&15)as u8};
    }}
    tile
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn packing(){
        let mut s=Surface::new();
        s.key[0]=0x1234;s.key[1]=0x2356;s.key[80]=0x0348;s.key[81]=0x567a;
        let mut map=[0;1000];s.pack(&mut map);
        assert_eq!(map[0],0x468a);
        let a=pattern(map[0]);assert_eq!([a[0],a[4],a[32],a[36]],[15,6,8,10]);
    }
    #[test]fn crossings(){
        let mut s=Surface::new();
        let p=Panel{left:-40,right:40,top:-10,bottom:10,z:100,slope:1,ink:3,velocity:[0;3]};
        let q=Panel{slope:-1,ink:5,..p};
        for pair in [[p,q],[q,p]]{
            s.clear([0;3],1,true).unwrap();
            for w in pair{s.draw(w,[0;3],0,true).unwrap();}
            assert_eq!([s.key[2035]&15,s.key[2040]&15,s.key[2045]&15],[3,3,5]);
        }
        let old=s.key;
        assert_eq!(s.draw(p,[0,0,45],0,true),Err(Fault::Near));
        assert_eq!(s.draw(Panel{ink:15,..q},[0;3],0,true),Err(Fault::Ink));
        assert_eq!(old,s.key);
    }
}

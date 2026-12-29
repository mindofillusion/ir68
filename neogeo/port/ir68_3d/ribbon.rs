//! Bandes sur le plan du sol, projetées par rangée de tuiles FIX.
//!
//! Pour la focale de 256 pixels du banc, une droite du monde
//! `x = side/16 + direction*z/256` fuit vers `160 + direction`.
//! La caméra se déplace en seizièmes d'unité sans rotation.
//! La largeur croît d'un pixel toutes les huit lignes. Préparer les
//! motifs une fois, puis placer seulement les cellules de sol libre.
//!
//! ```
//! use ir68_3d::{ribbon::{Lane,pattern},city::Eye16};
//! let road=Lane{height:416,side:-356,direction:54,extra:2};
//! let slope=road.slope(Eye16{x:0,y:0,z:0}).unwrap();
//! let (x,index)=road.row(slope,0).unwrap();
//! assert_eq!(x,23);
//! assert!(pattern(index+1,4).is_some());
//! ```
use crate::city::Eye16;

/// Nombre de rangées de la bande, de Y écran 112 à 167.
pub const ROWS:usize=7;
/// Cinq pentes, huit décalages et quatre cellules par rangée.
pub const SIZE:usize=ROWS*5*8*4;

/// Une position sous 0xF00 que les trois encres de 0 à 14 d'une tuile
/// ordinaire ne peuvent pas produire. Vérifier également tous les
/// auteurs qui utilisent des indices explicites avant de réaffecter la case.
pub const fn candidate(id:u16)->bool{
    id<0xf00 && (id&15==15 || id&0xf0==0xf0)
}

/// Hauteur de la caméra au-dessus du sol et abscisse à Z nul en
/// seizièmes d'unité. Direction en pixels depuis le point de fuite.
/// `extra` ajoute une marge fixe de zéro à quatre pixels à la largeur.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(C)]
pub struct Lane{pub height:i16,pub side:i16,pub direction:i16,pub extra:u16}
impl Lane{
    /// Pas horizontal pour huit lignes, avec huit bits fractionnaires.
    /// Hors domaine, conserver le tracé géométrique ordinaire.
    pub fn slope(self,eye:Eye16)->Option<i16>{
        let h=self.height as i64-eye.y as i64;
        if h<=0 || self.extra>4{return None}
        let x=self.side as i64-eye.x as i64+((eye.z as i64*self.direction as i64)>>8);
        let step=x*2048/h;
        (-2304..= -1280).contains(&step).then_some(step as i16)
    }
    /// Première colonne signée et index de quatre cellules consécutives.
    /// Arrondir les coordonnées des deux extrémités avant de calculer
    /// la pente pour assurer l'accord des rangées voisines.
    pub fn row(self,step:i16,i:usize)->Option<(i16,usize)>{
        if i>=ROWS || !(-2304..= -1280).contains(&step){return None}
        let q=(160+self.direction as i32)*256+128+(3+i as i32)*step as i32;
        let x=q>>8;
        let k=((q+step as i32)>>8)-x;
        Some((((x>>3)-1)as i16,((i*5+(k+9)as usize)*8+(x&7)as usize)*4))
    }
    /// Écrire les mots précalculés sur le sol uniforme. Le zéro de la
    /// table signifie « conserver ». Les quatre rangées du bas sont protégées.
    pub fn draw(self,eye:Eye16,ground:u16,lut:&[u16;SIZE],map:&mut[u16;1000])->Option<usize>{
        self.draw_layers(eye,&[Layer{base:[ground;ROWS],lut}],map)
    }
    /// Composer plusieurs fonds connus. La première correspondance gagne,
    /// y compris si sa case vaut zéro. Une occultation inconnue reste intacte.
    pub fn draw_layers(self,eye:Eye16,layers:&[Layer<'_>],map:&mut[u16;1000])->Option<usize>{
        let step=self.slope(eye)?;
        let mut writes=0;
        for i in 0..ROWS{
            let (start,index)=self.row(step,i)?;
            for j in 0..4{
                let x=start+j;
                if !(0..40).contains(&x){continue}
                let at=x as usize*25+14+i;
                if let Some(layer)=layers.iter().find(|l|l.base[i]==map[at]){
                    let w=layer.lut[index+j as usize];
                    if w!=0 {map[at]=w;writes+=1;}
                }
            }
        }
        Some(writes)
    }
    /// Motif correspondant à cette largeur de bande.
    pub fn mask(self,index:usize,ink:u8)->Option<[u8;64]>{
        if self.extra>4{return None}
        mask(index,ink,self.extra as i16)
    }
}
/// Variante avec deux pixels de marge. Le fond est l'encre variable 15.
pub fn pattern(index:usize,ink:u8)->Option<[u8;64]>{mask(index,ink,2)}
fn mask(index:usize,ink:u8,extra:i16)->Option<[u8;64]>{
    if index>=SIZE || ink>14{return None}
    let col=(index%4)as i16-1;
    let offset=(index/4%8)as i16;
    let slope=(index/32%5)as i16-9;
    let width=(index/160)as i16+3+extra;
    let mut out=[15;64];
    for y in 0..8{
        let a=offset+((slope*y+4)>>3);
        let b=offset+width+(((slope+1)*y+4)>>3);
        for x in 0..8{
            if (a..b).contains(&(x+col*8)){out[(y*8+x)as usize]=ink;}
        }
    }
    Some(out)
}
#[cfg(test)]
mod tests{
    use super::*;
    const L:Lane=Lane{height:416,side:-356,direction:54,extra:2};
    const E:Eye16=Eye16{x:0,y:0,z:0};
    #[test]fn slots(){
        assert_eq!((0..4096).filter(|&i|candidate(i)).count(),465);
        for w in 0..=u16::MAX{
            if (0..4).all(|s|(w>>(s*4))&15!=15){assert!(!candidate(w&4095));}
        }
    }
    #[test]fn limits(){
        assert_eq!(L.slope(E),Some(-1752));
        assert_eq!(L.slope(Eye16{y:416,..E}),None);
        assert!(L.row(-2305,0).is_none());
        assert!(L.row(-1280,7).is_none());
        assert!(pattern(SIZE,4).is_none());
        assert!(pattern(0,15).is_none());
    }
    #[test]fn continuous(){
        for step in -2304..= -1280{
            for i in 0..ROWS-1{
                let (x,j)=L.row(step,i).unwrap();
                let (u,k)=L.row(step,i+1).unwrap();
                let pos=|x:i16,j:usize|(x+1)*8+(j as i16/4%8);
                assert_eq!(pos(x,j)+((j/32%5)as i16-9),pos(u,k));
            }
        }
    }
    #[test]fn occlusion(){
        let mut map=[0x2222;1000];let table=[0x200f;SIZE];
        map[23*25+14]=0x1234;
        assert_eq!(L.draw(E,0x2222,&table,&mut map),Some(27));
        assert_eq!(map[23*25+14],0x1234);
        for col in map.chunks_exact(25){assert_eq!(&col[21..],&[0x2222;4]);}
    }
}
/// Fond attendu par rangée et table des motifs composés pour ce fond.
pub struct Layer<'a>{pub base:[u16;ROWS],pub lut:&'a[u16;SIZE]}

/// Arête horizontale à profondeur constante. Y en seizièmes d'unité,
/// profondeur en unités entières, limites en cellules FIX.
/// Préparer huit variantes plaçant la séparation aux lignes 0 à 7.
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Lip{pub y:i16,pub depth:i16,pub base:u16,pub row:u16,pub first:u16,pub count:u16}
impl Lip{
    /// Seules les cellules qui portent encore le mot de base sont modifiées.
    /// La projection hors de la rangée choisie désactive le détail.
    pub fn draw(self,eye:Eye16,lut:&[u16;8],map:&mut[u16;1000])->usize{
        let z=self.depth as i64*16-eye.z as i64;
        if z<512 || self.row>=21 || self.first>40 || self.count>40-self.first{return 0}
        let dy=88+(self.y as i64-eye.y as i64)*256/z-8*self.row as i64;
        if !(0..8).contains(&dy){return 0}
        let mut writes=0;
        for col in self.first..self.first+self.count{
            let dst=&mut map[col as usize*25+self.row as usize];
            if *dst==self.base{*dst=lut[dy as usize];writes+=1}
        }
        writes
    }
}

#[cfg(test)]
mod coverage {
    use super::*;
    #[test]fn roof(){
        let mut m=[0x5544;1000];
        let l=Lip{y:116,depth:69,row:14,first:18,count:18,base:0x5544};
        let eye=Eye16{x:0,y:0,z:0};
        m[18*25+14]=0x1234;
        assert_eq!(l.draw(eye,&[0,1,2,3,4,5,6,7],&mut m),17);
        assert_eq!(m[19*25+14],2);
        assert_eq!(m[18*25+14],0x1234);
        assert_eq!(Lip{row:21,..l}.draw(eye,&[0;8],&mut m),0);
    }
    #[test]fn layer_order(){
        let mut m=[0x2222;1000];
        let a=Layer{base:[0x2222;ROWS],lut:&[0;SIZE]};
        let b=Layer{base:[0x2222;ROWS],lut:&[1;SIZE]};
        let road=Lane{height:416,side:-356,direction:54,extra:2};
        assert_eq!(road.draw_layers(Eye16{x:0,y:0,z:0},&[a,b],&mut m),Some(0));
        assert_eq!(m,[0x2222;1000]);
    }
}

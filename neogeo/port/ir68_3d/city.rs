//! Rendu de rues, de façades et de toits sur la grille FIX de 80 × 50.
//!
//! X augmente vers la droite, Y vers le bas et Z vers le fond. La focale
//! est de 64 échantillons. Une surface est délimitée par deux segments
//! parallèles. Projeter leurs extrémités puis balayer les lignes (ou les
//! colonnes pour un mur latéral) évite un test de profondeur par pixel.
//! Émettre les surfaces opaques du fond vers l'avant. Les intersections
//! ou surfaces traversant le plan proche doivent être scindées en amont.
//!
//! ```
//! use ir68_3d::city::{Eye,Strip};
//! let eye = Eye { x: 0, y: 0, z: 0 };
//! let mut buf = [0;4000];
//! let toit = Strip::floor(-12,12,8,64,128,5);
//! toit.draw(eye,&mut buf).unwrap();
//! assert_eq!(buf[26*80+40],5);
//! assert_eq!(buf[30*80+28],5);
//! assert_eq!(buf[30*80+27],0);
//! ```
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Eye{pub x:i16,pub y:i16,pub z:i16}
/// Caméra en seizièmes d'unité. Les coordonnées du monde restent entières.
/// Multiplier uniquement la position de la caméra par 16 lors de la conversion.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Eye16{pub x:i32,pub y:i32,pub z:i32}
impl From<Eye> for Eye16{
    fn from(v:Eye)->Self{Self{x:v.x as i32*16,y:v.y as i32*16,z:v.z as i32*16}}
}
/// Segment horizontal (ligne Y, bornes X) ou vertical (colonne X, bornes Y).
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Edge{pub axis:i16,pub lo:i16,pub hi:i16,pub z:i16}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Strip{pub a:Edge,pub b:Edge,pub ink:u16,pub vertical:u16}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Fault{Near,Domain,Ink}
impl Edge {
    /// L'origine du point de fuite est (40,22). Le quotient signé est
    /// tronqué vers zéro. Le contrôle de domaine précède toute conversion.
    pub fn project(self,eye:Eye,vertical:bool)->Result<[i16;3],Fault>{
        self.project16(eye.into(),vertical)
    }
    /// Projection en conservant la fraction de caméra jusqu'au quotient final.
    pub fn project16(self,eye:Eye16,vertical:bool)->Result<[i16;3],Fault>{
        self.project_scaled::<1>(eye, vertical)
    }
    // Projeter directement à la densité choisie, sans double arrondi.
    pub(crate) fn project_scaled<const SCALE: i64>(self,eye:Eye16,vertical:bool)->Result<[i16;3],Fault>{
        const { assert!(SCALE == 1 || SCALE == 2); }
        let z=self.z as i64*16-eye.z as i64;
        if z<32*16{return Err(Fault::Near)}
        if z>4095*16 || self.lo>self.hi{return Err(Fault::Domain)}
        let (axis,side,a,b)=if vertical{(eye.x,eye.y,40,22)}else{(eye.y,eye.x,22,40)};
        let one=|x:i16,y:i32,c:i64|{
            let d=x as i64*16-y as i64;
            if d.abs()>480*16 {Err(Fault::Domain)}
            else{Ok((c*SCALE+d*(64*SCALE)/z) as i16)}
        };
        Ok([one(self.axis,axis,a)?,one(self.lo,side,b)?,one(self.hi,side,b)?])
    }
}
impl Strip{
    /// Mur frontal, largeur et hauteur inclusives, plan de profondeur constante.
    pub const fn face(l:i16,r:i16,t:i16,b:i16,z:i16,ink:u16)->Self{
        Self{a:Edge{axis:t,lo:l,hi:r,z},b:Edge{axis:b,lo:l,hi:r,z},ink,vertical:0}
    }
    /// Toit, chaussée ou place, bornes en profondeur dans l'ordre souhaité.
    pub const fn floor(l:i16,r:i16,y:i16,z0:i16,z1:i16,ink:u16)->Self{
        Self{a:Edge{axis:y,lo:l,hi:r,z:z0},b:Edge{axis:y,lo:l,hi:r,z:z1},ink,vertical:0}
    }
    /// Mur latéral de cote X constante.
    pub const fn side(x:i16,t:i16,b:i16,z0:i16,z1:i16,ink:u16)->Self{
        Self{a:Edge{axis:x,lo:t,hi:b,z:z0},b:Edge{axis:x,lo:t,hi:b,z:z1},ink,vertical:1}
    }
    /// Conversion au format des dix mots du compilateur.
    pub fn words(self)->[i16;10]{
        let (a,b)=(self.a,self.b);
        [a.axis,a.lo,a.hi,a.z,b.axis,b.lo,b.hi,b.z,self.ink as i16,self.vertical as i16]
    }
    /// Interpolation en virgule fixe avec 4 bits fractionnaires. En cas
    /// d'aplatissement sur une seule ligne, conserver la première arête.
    pub fn draw(self,eye:Eye,buf:&mut[u16;4000])->Result<(),Fault>{
        self.draw16(eye.into(),buf)
    }
    /// Même grille de sortie que draw, déplacement au seizième d'unité.
    pub fn draw16(self,eye:Eye16,buf:&mut[u16;4000])->Result<(),Fault>{
        self.draw_tagged(eye,0,buf)
    }
    /// Conserver l'identifiant de la face dans l'octet haut. La valeur
    /// zéro donne la sortie classique. Les lecteurs de motifs doivent
    /// isoler l'encre avant tout accès à une table.
    pub fn draw_tagged(self,eye:Eye16,owner:u8,buf:&mut[u16;4000])->Result<(),Fault>{
        if self.ink>14{return Err(Fault::Ink)}
        if self.vertical>1{return Err(Fault::Domain)}
        let v=self.vertical==1;
        let mut a=self.a.project16(eye,v)?;
        let mut b=self.b.project16(eye,v)?;
        if a[0]>b[0]{core::mem::swap(&mut a,&mut b);}
        let (rows,cols)=if v{(80,50)}else{(50,80)};
        let start = a[0].max(0);
        let stop = b[0].min(rows-1);
        if start > stop { return Ok(()); }
        let n = (b[0]-a[0]).max(1) as i32;
        // Initialiser les pentes Q4 à la première ligne réellement visible.
        let delta = |i: usize| {
            let d = b[i] as i32 - a[i] as i32;
            if d == 0 || a[0] == b[0] { 0 } else { d*16/n }
        };
        let (dl,dr) = (delta(1),delta(2));
        let skip = (start-a[0]) as i32;
        let mut left = a[1] as i32*16 + skip*dl;
        let mut right = a[2] as i32*16 + skip*dr;
        let ink = self.ink | ((owner as u16)<<8);
        for row in start..=stop {
            let l = (left>>4).max(0);
            let r = (right>>4).min(cols-1);
            if l <= r {
                if v {
                    for col in l..=r { buf[col as usize*80 + row as usize] = ink; }
                } else {
                    let at = row as usize*80;
                    buf[at+l as usize..=at+r as usize].fill(ink);
                }
            }
            left += dl;
            right += dr;
        }
        Ok(())
    }
}
/// Temps d'une prise de vue mesuré en rafraîchissements NeoGeo.
/// Le dernier intervalle peut être prolongé pour respecter une coupe.
/// Les durées et les pas doivent être positifs.
#[inline(always)]
pub const fn span(left:u16,step:u16)->u16{
    if left<step || left-step<step {left} else {step}
}
#[cfg(test)]
mod tests{
    use super::*;
    const O:Eye=Eye{x:0,y:0,z:0};
    #[test]fn subunit(){
        let a=Edge{axis:0,lo:1,hi:2,z:64};
        assert_eq!(a.project(O,false),Ok([22,41,42]));
        let q=Eye16{x:1,y:0,z:0};
        assert_eq!(a.project16(q,false),Ok([22,40,41]));
        assert_eq!(a.project16(Eye16{x:i32::MIN,..q},false),Err(Fault::Domain));
        assert_eq!(a.project16(Eye16{z:i32::MIN,..q},false),Err(Fault::Domain));
    }
    #[test]fn axes(){
        let mut buf=[0;4000];
        let mut a=Strip::side(-20,-8,6,64,128,2);
        a.draw(O,&mut buf).unwrap();
        assert_eq!((buf[14*80+20],buf[18*80+30],buf[16*80+30]),(2,2,0));
        core::mem::swap(&mut a.a,&mut a.b);
        let mut rev=[0;4000];a.draw(O,&mut rev).unwrap();assert_eq!(rev,buf);
    }
    #[test]fn reject(){
        let mut b=[7;4000];
        for s in [Strip::floor(0,8,0,50,31,3),Strip::face(5,4,0,9,38,5),
                  Strip::side(481,0,10,64,210,1),Strip::face(0,8,0,9,100,15)]{
            assert!(s.draw(O,&mut b).is_err());assert!(b.iter().all(|x|*x==7));
        }
    }
    #[test]fn cuts(){
        for n in 1..=500{
            let mut left=n;
            while left!=0{
                let d=span(left,3);
                assert!(d<=5 && (d>=3 || n<3));
                left-=d;
            }
        }
    }
}
/// Motif FIX générique pour une paire de rangées de fenêtres.
/// L'indice 15 du premier quadrant est résolu par la palette lors de
/// l'affichage. Sans connaissance de cette encre, seules les bandes
/// contiguës sur la rangée inférieure peuvent être amincies sans ambiguïté.
/// Réserver les numéros 0xf00 à 0xfff aux tuiles d'interface si aucune
/// surface ne consomme l'encre 15. La banque occupe toujours 128 Kio.
///
/// ```
/// use ir68_3d::city::lintel;
/// let tile = lintel(0x499, 9);
/// assert_eq!(&tile[40..47], &[9;7]);
/// assert_eq!(tile[47],4);
/// assert_eq!(&tile[56..64], &[4;8]);
/// ```
pub fn lintel(index:u16,light:u8)->[u8;64]{
    let mut tile=crate::panels::pattern(index);
    let bg=tile[7];
    if light>0 && light<15 && bg!=15 && bg!=light && tile[56]==light && tile[63]==light {
        for y in [4,7]{
            tile[y*8..y*8+8].fill(bg);
        }
        tile[47]=bg;
        tile[55]=bg;
    }
    tile
}
/// Numéro FIX réservé à une tuile 8 × 8 d'une bande d'instruments.
/// Le rangement colonne par colonne correspond aux écritures VRAM.
/// Retourne None pour tout dépassement de la réserve de 256 motifs.
pub const fn instrument(x:u16,y:u16,height:u16)->Option<u16>{
    let pos=x as u32*height as u32+y as u32;
    if y>=height || pos>=256 {None} else {Some(0xf00+pos as u16)}
}
#[cfg(test)]
mod motifs{
    use super::*;
    #[test]fn reserve(){
        assert_eq!(instrument(63,3,4),Some(4095));
        assert_eq!(instrument(64,0,4),None);
        assert_eq!(instrument(0,4,4),None);
        assert_eq!(instrument(0,0,0),None);
        assert_eq!(instrument(65535,65534,65535),None);
    }
    #[test]fn untouched(){
        for n in 0..3840{
            let m=lintel(n,9);
            assert!(m.iter().all(|&x|x<=15));
            if n&255!=0x99{assert_eq!(m,crate::panels::pattern(n))}
        }
    }
}

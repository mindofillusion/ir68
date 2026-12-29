//! Lecture et contrôle de quatre plans de bits consécutifs de 320 × 200.
//! L'ordre des octets est indépendant du processeur hôte.
//!
//! ```
//! use ir68_3d::planes::Planes;
//! let mut buf=[0u8;32000];
//! buf[16000] = 0x80;
//! let image=Planes::new(&buf).unwrap();
//! assert_eq!(image.index(0,0),Some(4));
//! ```
pub struct Planes<'a>(&'a [u8]);
#[derive(Debug,PartialEq,Eq)]
pub struct Difference{
    pub pixels:u32,
    /// Première différence dans l'ordre des lignes.
    pub first:Option<[u16;2]>,
}
impl<'a> Planes<'a>{
    pub const fn new(raw:&'a [u8])->Option<Self>{
        if raw.len()==32000 {Some(Self(raw))}else{None}
    }
    /// Index de palette, de 0 à 15. Aucun accès hors de l'écran.
    pub fn index(&self,x:u16,y:u16)->Option<u8>{
        if x>=320 || y>=200 {return None;}
        let offset=y as usize*40+x as usize/8;
        let mut index=0;
        for i in 0..4 {
            index|=((self.0[offset+i*8000]>>(7-x%8))&1)<<i;
        }
        Some(index)
    }
    /// Une différence sur plusieurs plans compte pour un seul pixel.
    pub fn compare(&self,other:&Self)->Difference{
        let mut d=Difference{pixels:0,first:None};
        for offset in 0..8000 {
            let mut changed=0u8;
            for i in 0..4 {
                let p=offset+8000*i;
                changed|=self.0[p]^other.0[p];
            }
            if changed!=0{
                d.pixels+=changed.count_ones();
                if d.first.is_none(){
                    d.first=Some([(offset%40*8) as u16+changed.leading_zeros() as u16,
                                  (offset/40)as u16]);
                }
            }
        }
        d
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn last_pixel(){
        let mut x=[0;32000];
        for i in 0..4{x[i*8000+7999]=1;}
        let y=Planes::new(&x).unwrap();
        assert_eq!(y.index(319,199),Some(15));
        assert_eq!(y.index(320,199),None);
        assert_eq!(y.index(0,200),None);
        assert!(Planes::new(&x[..31999]).is_none());
        let z=Planes::new(&[0;32000]).unwrap();
        assert_eq!(y.compare(&z),Difference{pixels:1,first:Some([319,199])});
        assert_eq!(y.compare(&y).first,None);
    }
    #[test]fn every_bit(){
        let mut p=[0u8;32000];
        p[..8000].fill(0xff);
        let x=Planes::new(&p).unwrap();
        let y=Planes::new(&[0;32000]).unwrap();
        assert_eq!(x.compare(&y).pixels,64000);
    }
}

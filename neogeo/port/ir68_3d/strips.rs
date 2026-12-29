//! Une ligne opaque de 16 pixels par sprite, réduite horizontalement par SCB2.
//! Le reste de la tuile est transparent, mais occupe encore 15 lignes du LSPC.
//!
//! ```
//! use ir68_3d::strips::{strip,Occupancy};
//! let s=strip(120,80,7,0,true).unwrap();
//! assert_eq!(s,[4,0x06ff,0xcc01,120<<7]);
//! let mut load=Occupancy::new();
//! assert!(load.reserve(80,17));
//! assert_eq!(load.peak(),2);
//! ```
/// Mots SCB1 (numéro), SCB2, SCB3, SCB4. La palette affecte au 4 la
/// couleur du fond pour que les segments noirs effacent les précédents.
pub fn strip(x:u16,y:u16,width:u16,color:u16,shrink:bool)->Option<[u16;4]>{
    if !(1..=16).contains(&width)||x>320-width||y>=200||color>3{return None;}
    let c=if color==0{4}else{color};
    let (id,zoom)=if shrink{(c,width*256-1)}else{((c-1)*16+width,4095)};
    Some([id,zoom,((512-24-y)<<7)|1,x<<7])
}

pub struct Occupancy{
    columns:u16,
    peak:u16,
    rows:[u16;215],
}
impl Default for Occupancy{fn default()->Self{Self::new()}}
impl Occupancy{
    pub const fn new()->Self{Self{columns:0,peak:0,rows:[0;215]}}
    pub const fn peak(&self)->u16{self.peak}
    pub const fn columns(&self)->u16{self.columns}
    /// Refus sans modification au-delà des limites. Une intersection isolée
    /// de largeur nulle couvre un pixel selon la convention de Frontier.
    pub fn reserve(&mut self,y:u16,width:u16)->bool{
        if y>=200||width>320{return false;}
        let n=(width.max(1)+15)/16;
        let window=&mut self.rows[y as usize..y as usize+16];
        if self.columns+n>381||window.iter().any(|&v|v+n>96){return false;}
        for r in window{*r+=n;self.peak=self.peak.max(*r);}
        self.columns+=n;
        true
    }
}
/// Génération de C-ROM entrelacée, emplacement 0 transparent.
#[cfg(not(target_arch="m68k"))]
pub fn bank(shrink:bool)->std::vec::Vec<u8>{
    let mut result=std::vec![0;128];
    for c in 1..=4{
        for width in (if shrink{16}else{1})..=16{
            let mut p=[0u8;256];p[..width].fill(c);
            result.extend(crate::tiles::sprite(&p).unwrap());
        }
    }
    result
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn limits(){
        let mut a=Occupancy::new();
        for _ in 0..96{assert!(a.reserve(0,0));}
        assert!(!a.reserve(15,1));
        assert!(a.reserve(16,1));
        assert_eq!((a.peak(),a.columns()),(96,97));
        assert!(a.reserve(199,320));
        assert!(!a.reserve(200,1));
        assert!(strip(319,199,2,1,true).is_none());
        assert!(strip(0,0,0,0,false).is_none());
        assert!(strip(319,199,1,1,true).is_some());
        assert_eq!((bank(true).len(),bank(false).len()),(640,8320));
    }
    #[test]fn total(){
        let mut a=Occupancy::new();
        for i in 0..381{assert!(a.reserve((i%5)*16,3));}
        assert!(!a.reserve(192,2));
        assert_eq!(a.columns(),381);
    }
}
/// Tampon de 20 × 25 blocs 16 × 8. Les lignes du plan bas occupent les
/// 16 premiers octets d'un bloc, celles du plan haut les 16 suivants.
/// L'ordre des octets est celui du MC68000. Les couleurs vont de 0 à 3.
///
/// ```
/// use ir68_3d::strips::Pairs;
/// let mut ram=[0;16000];
/// let mut p=Pairs(&mut ram);
/// p.draw(15,17,0,1).unwrap();
/// assert_eq!((p.0[1],p.0[32]),(1,128));
/// ```
pub struct Pairs<'a>(pub &'a mut [u8;16000]);
impl Pairs<'_>{
    /// Écrit les intersections selon la convention de fill::Span.
    /// La couleur 0 efface aussi les pixels des segments précédents.
    pub fn draw(&mut self,left:u16,right:u16,y:u16,color:u8)->Option<()>{
        if color>3||y>=200{return None;}
        let span=crate::fill::Span::crossings(left,right,color)?;
        let base=640*(y as usize/8)+2*(y as usize%8);
        #[inline(never)]
        fn pair(buf: &mut [u8; 16000], j: usize, mask: u16, color: u8) {
            crate::fill::word(buf, j, mask, color);
            crate::fill::word(buf, j + 16, mask, color >> 1);
        }
        span.masks(|i, mask| pair(self.0, base + 32 * i, mask, color));
        Some(())
    }
}
#[cfg(test)]
#[test]
fn pairs60(){
    let mut ram=[0u8;16000];let mut p=Pairs(&mut ram);
    p.draw(319,319,199,3).unwrap();
    assert_eq!((p.0[15983],p.0[15999]),(1,1));
    assert!(p.draw(319,319,199,4).is_none());
    p.draw(319,319,199,0).unwrap();
    assert!(p.0.iter().all(|&x|x==0));
}

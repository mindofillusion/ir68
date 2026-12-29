//! Segments opaques dans quatre plans contigus, 320 × 200, bit fort à gauche.
//!
//! ```
//! use ir68_3d::{fill::Span,planes::Planes};
//! let mut buf=[0;32000];
//! Span::new(15,18,5).unwrap().paint(&mut buf,7).unwrap();
//! let p=Planes::new(&buf).unwrap();
//! assert_eq!(p.index(17,7),Some(5));
//! assert_eq!(p.index(18,7),Some(0));
//! ```
#[inline(never)]
pub(crate) fn word<const N: usize>(buf: &mut [u8; N], j: usize, mask: u16, bit: u8) {
    let old = u16::from_be_bytes([buf[j], buf[j + 1]]);
    let ink = 0u16.wrapping_sub((bit & 1) as u16);
    let [hi, lo] = ((old & !mask) | (ink & mask)).to_be_bytes();
    buf[j] = hi;
    buf[j + 1] = lo;
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Span { x:u16, end:u16, color:u8 }
impl Span {
    /// Intervalle [x, end). L'appelant coupe la ligne au préalable.
    pub const fn new(x:u16,end:u16,color:u8)->Option<Self>{
        if x>=end || end>320 || color>=16 {None} else {Some(Self{x,end,color})}
    }
    /// Coupe un intervalle signé [x, end) aux bords de la ligne.
    /// Renvoie None pour une couleur invalide ou un intervalle devenu vide.
    /// Les intersections égales n'ont pas la convention de `crossings`.
    pub fn clipped(x: i16, end: i16, color: u8) -> Option<Self> {
        Self::new(x.max(0) as u16, end.clamp(0, 320) as u16, color)
    }
    /// Convention des paires d'intersections. Deux abscisses égales donnent un point.
    pub const fn crossings(x:u16,right:u16,color:u8)->Option<Self>{
        if x>=320 || right>=320 || x>right {return None;}
        Self::new(x,if x==right {x+1} else {right},color)
    }
    /// Masques grand-boutistes des mots de 16 pixels touchés sur la ligne.
    pub fn masks(self,mut write:impl FnMut(usize,u16)){
        // Deux masques de bord et une plage ouverte de mots pleins.
        // Éviter la progression booléenne de RangeInclusive sur LLVM 19 m68k.
        let first = (self.x / 16) as usize;
        let last = ((self.end - 1) / 16) as usize;
        let left = u16::MAX >> (self.x & 15);
        let right = u16::MAX << (15 - ((self.end - 1) & 15));
        if first == last {
            write(first, left & right);
            return;
        }
        write(first, left);
        for i in first + 1..last {
            write(i, u16::MAX);
        }
        write(last, right);
    }
    /// Modifie en place uniquement les pixels désignés. Aucune allocation.
    pub fn paint(self,buf:&mut [u8;32000],y:u16)->Option<()>{
        if y>=200{return None;}
        #[inline(never)]
        fn planes(buf: &mut [u8; 32000], j: usize, mask: u16, color: u8) {
            word(buf, j, mask, color);
            word(buf, j + 8000, mask, color >> 1);
            word(buf, j + 16000, mask, color >> 2);
            word(buf, j + 24000, mask, color >> 3);
        }
        let base = 40 * y as usize;
        self.masks(|i, mask| planes(buf, base + i * 2, mask, self.color));
        Some(())
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn clipping() {
        assert_eq!(Span::clipped(i16::MIN, i16::MAX, 15), Span::new(0, 320, 15));
        assert_eq!(Span::clipped(-2, 1, 0), Span::new(0, 1, 0));
        assert_eq!(Span::clipped(319, 321, 1), Span::new(319, 320, 1));
        for (x, end) in [(-8, -1), (-1, 0), (1, 1), (12, 3), (320, 321)] {
            assert_eq!(Span::clipped(x, end, 2), None);
        }
        assert_eq!(Span::clipped(0, 1, 16), None);
    }
    #[test]fn masks(){
        for x in 0..320 {for right in x..320 {
            let mut count=0;
            Span::crossings(x,right,7).unwrap().masks(|i,m|{
                assert!(i<20 && m!=0);
                count+=m.count_ones() as u16;
            });
            assert_eq!(count,(right-x).max(1));
        }}
    }
    #[test]fn guard(){
        let mut b=[0xff;32000];
        assert!(Span::new(0,0,1).is_none());
        assert!(Span::new(319,321,1).is_none());
        assert!(Span::new(0,320,16).is_none());
        assert!(Span::crossings(4,3,7).is_none());
        let s=Span::crossings(319,319,4).unwrap();
        assert_eq!(s.paint(&mut b,200),None);
        assert!(b.iter().all(|&x|x==255));
        s.paint(&mut b,199).unwrap();
        assert_eq!([b[7999],b[15999],b[23999],b[31999]],[254,254,255,254]);
    }
}

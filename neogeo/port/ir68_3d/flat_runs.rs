//! Remplissage indexé des faces déjà projetées. Chaque bande appartient à une
//! seule face. Aucune fusion entre faces, aucun raccord aux contours voisins.
//! Les coordonnées sont entières, le bord droit est exclu.
//!
//! ```
//! use ir68_3d::flat_runs::{Span,band};
//! let rows = [Span::new(1,2,6).unwrap(), Span::new(2,3,6).unwrap()];
//! let (b,n) = band(&rows,8,4).unwrap();
//! assert_eq!((n,b.dx,b.dw),(2,1,-1));
//! ```
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Span { pub y:u16, pub x:u16, pub end:u16 }

impl Span {
    pub fn new(y:u16,x:u16,end:u16)->Option<Self>{
        (end>x).then_some(Self{y,x,end})
    }
}

/// Bande dont les deux bords avancent à pas entiers constants.
/// Chaque ligne doit être attestée dans la liste d'entrée.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Band { pub first:Span,pub count:u16,pub dx:i16,pub dw:i16 }

/// Prend le plus long préfixe exact, sans combler de ligne absente.
/// Renvoie None pour une première ligne hors cadre ou vide.
pub fn band(rows:&[Span],width:u16,height:u16)->Option<(Band,usize)> {
    let a=*rows.first()?;
    let valid=|r:Span| r.x<r.end && r.end<=width && r.y<height;
    if !valid(a) { return None; }
    let mut b=Band{first:a,count:1,dx:0,dw:0};
    let mut prev=a;
    for &r in &rows[1..] {
        if !valid(r) || prev.y+1!=r.y {break;}
        let dx=r.x as i32-prev.x as i32;
        let dw=r.end as i32-prev.end as i32-dx;
        let (Ok(dx),Ok(dw))=(i16::try_from(dx),i16::try_from(dw)) else {break};
        if b.count==1 { b.dx=dx; b.dw=dw; }
        if (dx,dw)!=(b.dx,b.dw) {break;}
        b.count+=1;
        prev=r;
    }
    Some((b,b.count as usize))
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn gaps(){
        let a=Span::new(0,0,1).unwrap();
        for r in [Span{y:2,..a},a,Span{y:1,end:8,..a}]{
            assert_eq!(band(&[a,r],4,4).unwrap().1,1);
        }
        assert!(band(&[a],0,1).is_none());
        assert!(Span::new(0,1,1).is_none());
    }
    #[test] fn break_on_change(){
        let rows=[1,2,3,5].map(|x|Span::new(if x==5{3}else{x-1},x,7).unwrap());
        assert_eq!(band(&rows,8,4).unwrap().1,3);
    }
}

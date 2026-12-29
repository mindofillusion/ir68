//! Index compact pour un parcours de profondeurs consécutives.
//!
//! Trois zones se suivent dans l'ordre des Z croissants. La première
//! nécessite une capture aux angles sans équivalence. La deuxième
//! autorise le tracé réduit à tous les angles. La dernière offre le dessin
//! direct et réserve le tracé réduit aux angles certifiés.
//!
//! Les limites de zone sont des nombres de plans, pas des distances.
//! Chacune peut être vide. Toute modification de caméra ou de modèle
//! exige un nouvel étalonnage.
//!
//! ```
//! use ir68_3d::{edges::Plane,pose_index::Path,range_index::Range};
//! let p=|z| Plane::new(z,[2,-2],[1,-1]);
//! let map=Range::new([p(15),p(16),p(17)],1,1).unwrap();
//! let xy=Plane::pack(2,1);
//! assert_eq!(map.path(15,0,xy,false),Some(Path::Capture));
//! assert_eq!(map.path(16,0,xy,false),Some(Path::DirectEquivalent));
//! assert_eq!(map.path(17,0,xy,false),Some(Path::DirectHigh));
//! assert_eq!(map.path(18,0,xy,false),None);
//! ```
use crate::{edges::Plane,pose_index::Path};

/// Table continue de 12 + 16 × N octets. Lier une seule statique
/// `IR68_RANGE` en section `.ir68.range`.
#[repr(C)]
pub struct Range<const N:usize> {
    version:u16, count:u16, capture:u8, whole_end:u8, check:u16,
    first:u32, xy:[[u32;4];N],
}
impl<const N:usize> Range<N> {
    /// Fournir 1 à 255 profondeurs positives consécutives croissantes.
    /// Les `capture` premières acceptent la capture, les `whole` suivantes
    /// acceptent le premier plan réduit à tout angle. Valider ces deux
    /// propriétés sur les tracés de référence avant de construire la table.
    pub const fn new(planes:[Plane;N],capture:u8,whole:u8)->Option<Self> {
        if N==0 || N>255 || (capture as usize + whole as usize)>N {return None;}
        let first=planes[0].z;
        if first==0 || first>u32::MAX-(N-1)as u32 {return None;}
        let whole_end=capture+whole;
        let mut xy=[[0;4];N];
        let mut sum=N as u32+capture as u32+257*whole_end as u32;
        let mut i=0;
        while i<N {
            if planes[i].z!=first+i as u32 {return None;}
            xy[i]=*planes[i].positions();
            i+=1;
        }
        let mut j=0;
        while j<4+N*16 {
            let v=if j<4 {first} else {xy[(j-4)>>4][((j-4)>>2)&3]};
            sum=sum.wrapping_add((j+1)as u32*((v>>(24-8*(j&3)))&255));
            j+=1;
        }
        Some(Self{version:0x7901,count:N as u16,capture,whole_end,check:sum as u16,first,xy})
    }
    /// Première profondeur incluse. Sur cible, soustraire cette constante
    /// par `wrapping_sub` puis comparer le résultat à N en non signé.
    pub const fn first(&self)->u32 {self.first}
    /// Nombre de plans autorisant la capture du premier plan.
    pub const fn captures(&self)->u32 {self.capture as u32}
    /// Premier indice après la zone entièrement simplifiable.
    pub const fn whole_end(&self)->u32 {self.whole_end as u32}
    /// Tableau réservé aux accès directs après contrôle des indices.
    pub const fn positions(&self)->&[[u32;4];N] {&self.xy}
    /// Chercher les coordonnées par profondeur et par angle de 0 à 255.
    pub const fn lookup(&self,z:u32,j:u32)->Option<u32> {
        let k=z.wrapping_sub(self.first);
        if k>=N as u32 || j>255 {return None;}
        Some(self.xy[k as usize][(j&3)as usize])
    }
    /// Choisir la voie autorisée par le profil et l'équivalence de l'angle.
    /// Une pose invalide ne doit pas être dessinée avec ce profil.
    pub const fn path(&self,z:u32,j:u32,xy:u32,equivalent:bool)->Option<Path> {
        if let Some(expected)=self.lookup(z,j) {
            if expected!=xy {return None;}
            let k=z-self.first;
            Some(if equivalent {Path::DirectEquivalent}
                 else if k<self.captures() {Path::Capture}
                 else if k<self.whole_end() {Path::DirectEquivalent}
                 else {Path::DirectHigh})
        } else {None}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const fn p(z:u32)->Plane {Plane::new(z,[42,-43],[50,-51])}
    #[test]
    fn rejects() {
        assert!(Range::new([],0,0).is_none());
        assert!(Range::new([p(1),p(1)],0,0).is_none());
        assert!(Range::new([p(1),p(3)],0,0).is_none());
        assert!(Range::new([p(u32::MAX),p(1)],0,0).is_none());
        assert!(Range::new([p(1),p(2)],255,1).is_none());
        assert!(Range::new([p(1);256],0,0).is_none());
    }
    #[test]
    fn limits() {
        let t=Range::new([p(u32::MAX)],0,0).unwrap();
        assert_eq!(t.lookup(0,0),None);
        assert_eq!(t.lookup(u32::MAX,255),p(1).xy(255));
        assert_eq!(t.lookup(u32::MAX,256),None);
        let full=Range::new(core::array::from_fn::<Plane,255,_>(|i|p(1+i as u32)),0,255).unwrap();
        assert_eq!(full.lookup(255,0),p(255).xy(0));
        assert_eq!(full.lookup(256,0),None);
    }
    #[test]
    fn intervals() {
        assert_eq!(core::mem::size_of::<Range<6>>(),108);
        for n in 0..=6 {
            for w in 0..=6-n {
                let t=Range::new([p(5),p(6),p(7),p(8),p(9),p(10)],n,w).unwrap();
                for j in 0..256 {
                    for z in 5..=10 {
                        let valid=p(z).xy(j).unwrap();
                        let result=if z<5+n as u32 {Path::Capture}
                            else if z<5+(n+w)as u32 {Path::DirectEquivalent}
                            else {Path::DirectHigh};
                        assert_eq!(t.path(z,j,valid,false),Some(result));
                        assert_eq!(t.path(z,j,valid,true),Some(Path::DirectEquivalent));
                        assert_eq!(t.path(z,j,valid^1,true),None);
                    }
                }
            }
        }
    }
}

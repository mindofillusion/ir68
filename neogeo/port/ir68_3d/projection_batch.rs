//! Lots de points caméra à profondeur comparable.
//!
//! Pour une scène immuable, regrouper les points par [Band::classify] puis
//! transférer les triples X,Y,Z originaux. Une caméra mobile impose un nouveau
//! classement. [project] vérifie le contrat et conserve la voie générale.
//!
//! ```
//! use ir68_3d::projection_batch::{Band, project};
//! use ir68_3d::perspective::wide;
//! let p = [612_034, -92_045, 4_800_000];
//! let band = Band::classify(p);
//! assert_eq!(project(p, band), wide(p));
//! assert!(project([12, 0, 63], band).is_err());
//! ```
use crate::{perspective::wide, projection::{Point, Reject, INVERSE}};

/// Pour un point intérieur, la seule normalisation nécessaire est le
/// décalage commun des trois axes. Un point extérieur emprunte [wide].
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Band {
    Deep(u8),
    General,
}

impl Band {
    #[inline(always)]
    pub fn classify([x,y,z]:[i32;3]) -> Self {
        if z < 16384 || x <= -z || x > z || y <= -z || y > z {
            return Self::General;
        }
        Self::Deep((17-z.leading_zeros()) as u8)
    }
}

/// # Safety
/// `Band::classify(p)` doit valoir `Band::Deep(shift)`. Un lot ne doit
/// contenir que des points validés pour ce décalage. La sortie est centrée.
#[inline(always)]
pub unsafe fn deep_unchecked([x,y,z]:[i32;3], shift:u32) -> Point {
    // 16384 <= z >> shift <= 32767. L'indice est donc dans 256..=511.
    let factor = *INVERSE.get_unchecked(((z as u32) >> (shift+6)) as usize);
    let axis = |v:i32| (crate::visibility::product((v >> shift) as i16,factor) >> 21) as i16;
    [axis(x),axis(y)]
}

pub fn project(p:[i32;3], band:Band) -> Result<Point,Reject> {
    if let Band::Deep(shift) = band {
        if Band::classify(p) == band {
            return Ok(unsafe { deep_unchecked(p, shift as u32) });
        }
    }
    wide(p)
}

/// Projection groupée pour une surface 320 × 168, mots XY en ordre 68000.
/// # Safety
/// Fournir n triples consécutifs de la même bande Deep(shift), validés par
/// [Band::classify], et n mots de sortie alignés, disjoints de la source.
/// Pour des points dynamiques non classés utiliser [project].
#[inline(always)]
pub unsafe fn write_band(p:*const i32, out:*mut u32, n:u32, shift:u32) {
    write_centered::<160,84>(p,out,n,shift)
}

#[inline(always)]
unsafe fn write_centered<const X:i16,const Y:i16>(mut p:*const i32, mut out:*mut u32, mut n:u32, shift:u32) {
    while n!=0 {
        let v = deep_unchecked([*p,*p.add(1),*p.add(2)],shift);
        let [x,y]=crate::projection::screen(v,[X,Y]);
        *out=((x as u16 as u32)<<16)|(y as u16 as u32);
        p=p.add(3);
        out=out.add(1);
        n-=1;
    }
}

// Un bloc spécialisé dans le crate appelant, y compris en --emit=obj.
#[inline(never)]
unsafe extern "C" fn run<const X:i16,const Y:i16>(p:*const i32,out:*mut u32,n:u32,s:u32) {
    write_centered::<X,Y>(p,out,n,s)
}

#[inline(never)]
fn scalar<const X:i16,const Y:i16>(p:[i32;3])->u32 {
    match wide(p) {
        Ok(v)=>{
            let [x,y]=crate::projection::screen(v,[X,Y]);
            ((x as u16 as u32)<<16)|(y as u16 as u32)
        }
        Err(_)=>0x80028002
    }
}

/// Projection dynamique sans allocation, dans l’ordre des entrées. Le résultat
/// est un mot X:Y par point. La valeur 0x80028002 indique un rejet. En cas de
/// tailles différentes la fonction renvoie false sans écrire. Le centre usuel
/// de la surface 320 × 168 est (160,84).
///
/// ```
/// use ir68_3d::projection_batch::project_many;
/// let mut xy=[0;3];
/// assert!(project_many::<160,84>(&[[0,0,18000],[0,0,19000],[0,0,32]], &mut xy));
/// assert_eq!(xy,[0x00a00054,0x00a00054,0x80028002]);
/// ```
#[inline(always)]
pub fn project_many<const X:i16,const Y:i16>(points:&[[i32;3]], out:&mut [u32])->bool {
    if points.len()!=out.len() {return false;}
    let mut i=0;
    while i<points.len() {
        let p=points[i];
        if let Band::Deep(s)=Band::classify(p) {
            let begin=i;
            i+=1;
            while i<points.len() && Band::classify(points[i])==Band::Deep(s) {i+=1;}
            // Les deux tranches disjointes ont la même longueur. Chaque
            // triplet de cette plage vient de passer le contrôle de bande.
            unsafe {
                run::<X,Y>(points.as_ptr().add(begin).cast(),out.as_mut_ptr().add(begin),
                           (i-begin) as u32,s as u32);
            }
        } else {
            out[i]=scalar::<X,Y>(p);
            i+=1;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dynamic() {
        let data=[[0,0,32],[-9,31,19000],[222,11,19001],[90,-3,41555],[0,0,1024],[-16384,40,16384]];
        let mut out=[1;6];
        assert!(!project_many::<160,84>(&data[..5],&mut out));
        assert_eq!(out,[1;6]);
        assert!(project_many::<160,84>(&data,&mut out));
        for (p,value) in data.into_iter().zip(out) {
            let [x,y]=wide(p).map(|v|crate::projection::screen(v,[160,84])).unwrap_or([-32766;2]);
            assert_eq!(value,((x as u16 as u32)<<16)|(y as u16 as u32));
        }
    }
    #[test]
    fn boundaries() {
        for s in 0..=16 {
            for z in [16384<<s, (32767<<s) | ((1<<s)-1)] {
                for x in [-z,-z+1,0,z] {
                    for y in [-z,-z+1,0,z] {
                        let p = [x,y,z];
                        assert_eq!(project(p,Band::classify(p)),wide(p));
                    }
                }
            }
        }
        for z in [i32::MIN,63,64,16383,16384,i32::MAX] {
            let p = [1,-1,z];
            assert_eq!(project(p,Band::Deep(255)),wide(p));
        }
    }
}

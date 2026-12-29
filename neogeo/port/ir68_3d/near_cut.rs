//! Intersection entière du plan proche du jeu (routine relative $1D420).
//! Les arguments sont orientés, d'abord le sommet derrière le plan, puis
//! celui du côté visible. Le test et les décalages négatifs sont significatifs.
//!
//! ```
//! use ir68_3d::near_cut::crossing;
//! assert_eq!(crossing([-112178,-89600,-205956],[82747,-89600,774192]), Some([-4291,5684]));
//! assert_eq!(crossing([0,0,65],[1,1,80]),None);
//! ```
#[inline(always)]
pub fn crossing(a:[i32;3],b:[i32;3])->Option<[i16;2]>{
    if a[2]>=64 || b[2]<64{return None;}
    let [mut x,mut y,mut z]=a;
    let mut dx=b[0].wrapping_sub(x);
    let mut dy=b[1].wrapping_sub(y);
    let mut dz=b[2].wrapping_sub(z) as u32;
    loop {
        dx >>= 1;
        dy >>= 1;
        // Empêche une réécriture de la boucle qui écrase les indicateurs
        // entre SUB et BCC dans le générateur m68k de LLVM 19.
        dz=core::hint::black_box(dz >> 1);
        if dz==0{break;}
        if z<=64 {
            x=x.wrapping_add(dx);
            y=y.wrapping_add(dy);
            z=z.wrapping_add(dz as i32);
        }else{
            x=x.wrapping_sub(dx);
            y=y.wrapping_sub(dy);
            z=z.wrapping_sub(dz as i32);
        }
    }
    if (x<<2)>>2==x && (y<<2)>>2==y {x<<=2; y<<=2;}
    while x.unsigned_abs()>=7936 || y.unsigned_abs()>=7936 { x>>=1; y>>=1; }
    Some([160+x as i16,84-y as i16])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roads_pal8442() {
        let edges = [
            ([-112178,-89600,-205956],[82747,-89600,774192],[-4291,5684]),
            ([-96110,-89600,-209152],[98815,-89600,770996],[-3247,5684]),
            ([-349181,-89600,-158815],[-154256,-89600,821333],[-4803,1484]),
            ([-357215,-89600,-157217],[-162290,-89600,822931],[-4933,1484]),
            ([140893,-89600,-256293],[335818,-89600,723855],[6156,2884]),
            ([148927,-89600,-257891],[343852,-89600,722257],[6417,2884]),
        ];
        for (a,b,point) in edges {
            assert_eq!(crossing(a,b),Some(point));
            assert_eq!(crossing(b,a),None);
        }
    }
    #[test]
    fn depth_limits() {
        assert_eq!(crossing([0,0,63],[0,0,64]),Some([160,84]));
        assert_eq!(crossing([1,1,63],[2,2,63]),None);
        assert_eq!(crossing([1,1,64],[2,2,64]),None);
    }
}

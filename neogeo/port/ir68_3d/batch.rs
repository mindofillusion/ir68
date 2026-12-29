//! Traitement de lots de 128 sommets au maximum. Les entrées et la sortie
//! sont disjointes. La partie de sortie située après le lot reste intacte.
//!
//! ```
//! use ir68_3d::batch::{Block, blend_transform};
//! let a: Block = [[0; 3]; 128];
//! let b: Block = [[8, -8, 2]; 128];
//! let mut out: Block = [[99; 3]; 128];
//! let m = [[16384, 0, 0], [0, 16384, 0], [0, 0, 16384]];
//! blend_transform(&a, &b, &m, 128, 1, &mut out);
//! assert_eq!(out[0], [2, -2, 0]);
//! assert_eq!(out[1], [99; 3]);
//! ```
use crate::{Matrix,V};
pub type Block = [V; 128];

#[inline(always)]
fn mix(x:i16,y:i16,t:i32)->i16 {
    let a=(x as i32)*(256-t);
    let b=(y as i32)*t;
    (a.wrapping_add(b)>>8) as i16
}

#[inline(always)]
fn step(p:V,col:V)->i16 {
    let mul=|x:i16,y:i16| (x as i32)*(y as i32);
    (mul(p[0],col[0]).wrapping_add(mul(p[1],col[1])).wrapping_add(mul(p[2],col[2]))>>15) as i16
}

/// Interpolation Q8 de min(count, 128) points. Le poids t est borné entre 0 et 256.
#[no_mangle]
pub extern "C" fn blend(a:&Block,b:&Block,t:i32,count:u16,out:&mut Block){
    let t=t.clamp(0,256);
    for i in 0..usize::from(count.min(128)){
        out[i]=[mix(a[i][0],b[i][0],t),mix(a[i][1],b[i][1],t),mix(a[i][2],b[i][2],t)];
    }
}

/// Transformation Q15 par lignes. Sommes modulo 2³² et troncature sans saturation.
#[no_mangle]
pub extern "C" fn transform(a:&Block,m:&Matrix,count:u16,out:&mut Block){
    for i in 0..usize::from(count.min(128)){
        out[i]=[step(a[i],m[0]),step(a[i],m[1]),step(a[i],m[2])];
    }
}

/// Interpoler puis transformer, avec troncature Q8 avant la transformation.
/// Aucun tableau temporaire. Le poids t est borné entre 0 et 256.
#[no_mangle]
pub extern "C" fn blend_transform(a:&Block,b:&Block,m:&Matrix,t:i32,count:u16,out:&mut Block){
    let t=t.clamp(0,256);
    for i in 0..usize::from(count.min(128)){
        let p=[mix(a[i][0],b[i][0],t),mix(a[i][1],b[i][1],t),mix(a[i][2],b[i][2],t)];
        out[i]=[step(p,m[0]),step(p,m[1]),step(p,m[2])];
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{transform_q15, lerp_q8};

    #[test]
    fn scalar_equivalence() {
        let a = [[-32768, 32767, -1]; 128];
        let b = [[32767, -32768, 256]; 128];
        let m = [[-32768; 3], [32767; 3], [32767, -32768, 1]];
        for t in [i32::MIN, -1, 0, 1, 128, 255, 256, 257, i32::MAX] {
            let mut p = [0; 3];
            let mut q = [0; 3];
            lerp_q8(&a[0], &b[0], t.clamp(0, 256) as i16, &mut p);
            transform_q15(&m, &p, &mut q);
            for n in [0, 1, 127, 128, 129, u16::MAX] {
                let mut mix = [[99; 3]; 128];
                let mut tr = mix;
                let mut fused = mix;
                blend(&a, &b, t, n, &mut mix);
                transform(&mix, &m, n, &mut tr);
                blend_transform(&a, &b, &m, t, n, &mut fused);
                assert_eq!(tr, fused);
                for i in 0..128 {
                    assert_eq!(mix[i], if i < n as usize { p } else { [99; 3] });
                    assert_eq!(tr[i], if i < n as usize { q } else { [99; 3] });
                }
            }
        }
    }
}


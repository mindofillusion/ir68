//! Collisions et tir instantané sur une grille Q8. Le dessin ne participe pas aux tests.
use crate::{index, open, Map};

pub const MISS: u16 = 0xffff;

/// Le rayon du corps est fourni par le jeu, zéro indique une case libre.
/// Le déplacement est borné à 127 unités par axe. Le rayon total d'un contact
/// doit rester inférieur à 128 pour que le centre appartienne à la case testée.
/// Les deux extrémités du bord avant doivent passer. Glissement X puis Y.
#[inline(always)]
pub fn slide_body(map: &Map, from: (u16,u16), delta: (i16,i16), radius: u16,
                  body: impl Fn(&[u8;8])->u16, mul: impl Fn(i32,i32)->i32) -> (u16,u16) {
    if from.0>=16384 || from.1>=16384 || radius>127 ||
       delta.0.unsigned_abs()>127 || delta.1.unsigned_abs()>127 { return from }
    let r=radius as i32;
    let mut x=from.0 as i32;
    let mut y=from.1 as i32;
    let clear=|x:i32,y:i32,dx:i32,dy:i32| {
        let a=x+dx;
        let b=y+dy;
        if a<r || b<r || a+r>=16384 || b+r>=16384 { return false }
        let edge=|u:i32,v:i32,face:usize| {
            if u<0 || v<0 || u>=16384 || v>=16384 { return false }
            if ((u^(u+dx)) | (v^(v+dy)))<256 { return true }
            let cell=unsafe { map.get_unchecked(index(u as u16,v as u16)) };
            open(cell[face])
        };
        if dx!=0 {
            let (u,f)=if dx>0 {(x+r,1)} else {(x-r,3)};
            if !edge(u,y-r,f) || !edge(u,y+r,f) { return false }
        } else {
            let v=if dy>0 {y+r} else {y-r};
            // Sur 68000, SLE produit 255. Prélever le bit de signe
            // du déplacement borné sans élargir le masque comme un booléen.
            let f=((dy as u16 >> 14) & 2) as usize;
            if !edge(x-r,v,f) || !edge(x+r,v,f) { return false }
        }
        let size=body(unsafe { map.get_unchecked(index(a as u16,b as u16)) }) as i32;
        if size==0 { return true }
        let range=(r+size).min(127);
        let u=(a&255)-128;
        let v=(b&255)-128;
        if mul(u,u)+mul(v,v)>=mul(range,range) { return true }
        // Un acteur apparu en chevauchement peut s'écarter du centre.
        if dx!=0 { mul(u-dx,dx)>=0 } else { mul(v-dy,dy)>=0 }
    };
    if delta.0!=0 && clear(x,y,delta.0 as i32,0) { x+=delta.0 as i32 }
    if delta.1!=0 && clear(x,y,0,delta.1 as i32) { y+=delta.1 as i32 }
    (x as u16,y as u16)
}

/// Premier disque coupé dans le sens du tir. Les murs et les portes fermées
/// arrêtent le rayon. Un coin exact doit être libre par les deux chemins.
/// Direction et norme ont la même unité (par exemple Q12 pour le pistolet).
/// Chaque composante et la norme sont bornées à 16384. Les rayons sont <128.
/// Renvoie un indice de cellule ou MISS. Un seul objet centré par cellule.
#[inline(always)]
pub fn first(map: &Map, from: (u16,u16), direction: (i16,i16), norm: u16, steps: u16,
             body: impl Fn(&[u8;8])->u16, mul: impl Fn(i32,i32)->i32) -> u16 {
    let x=from.0 as i32;
    let y=from.1 as i32;
    let dx=direction.0 as i32;
    let dy=direction.1 as i32;
    if x>=16384 || y>=16384 || norm==0 || norm>16384 ||
        dx.abs()>16384 || dy.abs()>16384 || (dx==0 && dy==0) { return MISS }
    let mut i=((y>>8)<<6)+(x>>8);
    let (sx,h,fx)=if dx<0 {(-1,3,x&255)} else {(1,1,256-(x&255))};
    let (sy,v,fy)=if dy<0 {(-64,2,y&255)} else {(64,0,256-(y&255))};
    let mut tx=if dx==0 {1<<29} else {mul(fx,dy.abs())};
    let mut ty=if dy==0 {1<<29} else {mul(fy,dx.abs())};
    let mut left=steps;
    loop {
        let cell=unsafe { map.get_unchecked(i as usize) };
        let r=body(cell) as i32;
        if r!=0 {
            let u=((i&63)<<8)+128-x;
            let w=((i>>6)<<8)+128-y;
            if mul(u,dx)+mul(w,dy)>0 && (mul(u,dy)-mul(w,dx)).abs()<=mul(r,norm as i32) {
                return i as u16
            }
        }
        if left==0 { return MISS }
        left-=1;
        let cross_x=tx<=ty;
        let cross_y=ty<=tx;
        if cross_x && (!open(cell[h]) || ((i^(i+sx))&64)!=0) { return MISS }
        if cross_y && (!open(cell[v]) || i+sy<0 || i+sy>=4096) { return MISS }
        if cross_x && cross_y {
            let a=unsafe { map.get_unchecked((i+sx) as usize) };
            let b=unsafe { map.get_unchecked((i+sy) as usize) };
            if !open(a[v]) || !open(b[h]) { return MISS }
        }
        if cross_x { i+=sx; tx+=dy.abs()<<8 }
        if cross_y { i+=sy; ty+=dx.abs()<<8 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn mul(a:i32,b:i32)->i32 { a*b }
    fn radius(c:&[u8;8])->u16 { c[4] as u16 }
    const C:usize=32*64+32;
    const P:(u16,u16)=(8320,8320);
    #[test]
    fn first_target_and_cover() {
        let mut m=[[0;8];4096];
        m[C+1][4]=40;
        m[C+2][4]=64;
        let fire=|m:&Map,y| first(m,(8320,y),(4096,0),4096,16,radius,mul);
        for y in 8255u16..=8385 {
            let d=y.abs_diff(8320);
            let want=if d<=40 {(C+1) as u16} else if d<=64 {(C+2) as u16} else {MISS};
            assert_eq!(fire(&m,y),want);
        }
        m[C][1]=10;
        assert_eq!(fire(&m,8320),MISS);
        m[C][1]=0;
        assert_eq!(fire(&m,8320),(C+1) as u16);
        assert_eq!(first(&m,P,(-4096,0),4096,32,radius,mul),MISS);
    }
    #[test]
    fn no_corner_leak() {
        for mask in 0..16 {
            let mut m=[[0;8];4096];
            m[C+65][4]=48;
            for (bit,(i,f)) in [(C,0),(C,1),(C+64,1),(C+1,0)].into_iter().enumerate() {
                if mask&(1<<bit)!=0 {m[i][f]=10;}
            }
            assert_eq!(first(&m,P,(2896,2896),4096,2,radius,mul),
                if mask==0 {(C+65) as u16} else {MISS});
        }
    }
    #[test]
    fn all_directions_against_disks() {
        let mut m=[[0;8];4096];
        for i in 0..4096 {
            if (i*37+i/64*13)%11==0 && i!=C {m[i][4]=32+((i%5)*8) as u8;}
        }
        for k in 0..256 {
            let t=std::f64::consts::TAU*k as f64/256.;
            let dx=(4096.*t.cos()).round() as i32;
            let dy=(4096.*t.sin()).round() as i32;
            let mut expected=MISS;
            let mut best=i32::MAX;
            for (i,c) in m.iter().enumerate() {
                if c[4]==0 {continue}
                let u=(i as i32%64-32)*256;
                let v=(i as i32/64-32)*256;
                let d=u*dx+v*dy;
                if d>0 && d<best && (u*dy-v*dx).abs()<=4096*c[4] as i32 {
                    best=d;expected=i as u16;
                }
            }
            assert_eq!(first(&m,P,(dx as i16,dy as i16),4096,130,radius,mul),expected);
        }
    }
    #[test]
    fn body_and_corners() {
        let mut m=[[0;8];4096];
        m[C+1][4]=48;
        let go=|m:&Map,p,d| slide_body(m,p,d,48,radius,mul);
        assert_eq!(go(&m,(8480,8320),(24,16)),(8480,8336));
        assert_eq!(go(&m,(8500,8320),(-24,0)),(8476,8320));
        m[C+64][1]=2;
        assert_eq!(go(&m,(8390,8420),(17,17)),(8390,8437));
        assert_eq!(go(&m,(48,48),(-1,-1)),(48,48));
        assert_eq!(go(&m,(16335,16335),(1,1)),(16335,16335));
    }
    #[test]
    fn approach_each_face() {
        for (f,dx,dy) in [(0,0,1),(1,1,0),(2,0,-1),(3,-1,0)] {
            let mut m=[[0;8];4096];
            let p=((8320+dx*56) as u16,(8320+dy*56) as u16);
            let d=(52*dx,52*dy);
            // Le déplacement franchit le bord du disque mais pas son centre.
            m[C][f]=24;
            assert_eq!(slide_body(&m,p,d,48,radius,mul),p);
            m[C][f]=0;
            assert_eq!(slide_body(&m,p,d,48,radius,mul),
                ((p.0 as i32+d.0 as i32) as u16,(p.1 as i32+d.1 as i32) as u16));
        }
    }
    #[test]
    fn bounded_grid() {
        let mut m=[[0;8];4096];
        m[63][4]=48;m[64][4]=48;
        assert_eq!(first(&m,(128,384),(-1,0),1,100,radius,mul),MISS);
        assert_eq!(first(&m,(63*256+128,128),(1,0),1,100,radius,mul),MISS);
        assert_eq!(first(&m,P,(0,0),1,16,radius,mul),MISS);
        assert_eq!(first(&m,P,(1,0),1,0,radius,mul),MISS);
        assert_eq!(first(&m,P,(i16::MIN,0),1,16,radius,mul),MISS);
    }
}

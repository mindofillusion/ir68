//! Détails de façades et de chaussées sans colonne de sprite.
//!
//! Travailler après composition des surfaces opaques. Un mot FIX décrit
//! quatre échantillons de 4 × 4 dans l'ordre haut gauche, haut droit,
//! bas gauche, bas droit. Le filtre choisit un motif 8 × 8. Son encre 15
//! désigne toujours la couleur de fond portée par le mot de palette.
//! Les autres encres sont directes. Ne jamais filtrer un mot déjà filtré.
//!
//! Les fenêtres utilisent le jaune 9. Sur le fond 4, la forme de base
//! est plus fidèle aux longues bandes, conserver le motif initial. Les feux rouges, flammes, panneaux
//! complexes et le noir conservent leurs contours. Un coin bicolore est
//! une hypothèse de pente. Désactiver le filtre sur les arêtes droites
//! qui doivent conserver des angles nets.
//!
//! ```
//! use ir68_3d::facade::{remap, pattern};
//! let word = remap(0x99ee);
//! assert_eq!(word >> 12, 14);
//! let tile = pattern(word & 4095).unwrap();
//! assert_eq!(tile[8], 9);
//! assert_eq!(tile[63], 15);
//! assert_eq!(remap(0x1245), 0x1245);
//! ```
use crate::city::Strip;

/// Les 96 positions précédentes appartiennent aux instruments.
pub const FIRST:u16=0xf60;
const LIGHT:u16=9;
const WALLS:[u16;4]=[5,6,8,14];
const RELIEF:[u16;9]=[1,2,3,4,5,6,8,13,14];
const CORNERS:u16=FIRST+16*WALLS.len() as u16;
pub const END:u16=CORNERS+4*RELIEF.len() as u16;

/// Décision pure. Laisser passer le mot d'origine en cas de doute.
pub fn remap(w:u16)->u16{
    let q=[w>>12,(w>>8)&15,(w>>4)&15,w&15];
    if q.contains(&LIGHT){
        let Some(&base)=q.iter().find(|&&c|c!=LIGHT) else{return w};
        let Some(k)=WALLS.iter().position(|&c|c==base) else{return w};
        let mut mask=0;
        for c in q{
            if c!=base && c!=LIGHT{return w}
            mask=mask*2+u16::from(c==LIGHT);
        }
        return (base<<12)|(FIRST+16*k as u16+mask);
    }
    let base=if q[0]==q[1]{q[0]}else{q[2]};
    if !RELIEF.contains(&base) || q.iter().filter(|&&c|c==base).count()!=3{return w}
    let Some(i)=q.iter().position(|&c|c!=base) else{return w};
    let Some(k)=RELIEF.iter().position(|&c|c==q[i]) else{return w};
    (base<<12)|(CORNERS+4*k as u16+i as u16)
}

/// Génération hors ligne. Les indices en dehors de la réserve restent intacts.
pub fn pattern(index:u16)->Option<[u8;64]>{
    if !(FIRST..END).contains(&index){return None}
    let mut tile=[15;64];
    for y in 0..8{for x in 0..8{
        if index<CORNERS{
            let k=(index-FIRST)/16;
            let mask=(index-FIRST)%16;
            // Les façades latérales ont une légère inclinaison.
            for row in 0..2{
                let q=row*2+x/4;
                if mask & (8>>q)==0{continue}
                let (top,height)=match WALLS[k as usize]{
                    
                    8=>(if row==0{0}else{4-x/4},3),
                    _=>(row*4+1,2)
                };
                if (top..top+height).contains(&y) && (k!=2 || x!=7){
                    tile[y*8+x]=LIGHT as u8;
                }
            }
        }else{
            let i=index-CORNERS;
            let u=if i&1!=0{7-x}else{x};
            let v=if i&2!=0{7-y}else{y};
            if u+v<=4{tile[y*8+x]=RELIEF[(i/4) as usize] as u8}
        }
    }}
    Some(tile)
}

/// Bandeaux lumineux émis au même Z que la façade. Les hauteurs se
/// mesurent dans le repère du monde. Appeler après la face concernée
/// et avant les objets situés plus près de la caméra.
///
/// ```
/// use ir68_3d::facade::windows;
/// let mut rows = Vec::new();
/// assert!(windows(-8, -2, 0, 3, 5, 96, |s| rows.push(s)));
/// assert_eq!(rows[4].a.axis, 12);
/// ```
pub fn windows(l:i16,r:i16,top:i16,pitch:u16,count:u16,z:i16,mut emit:impl FnMut(Strip))->bool{
    if l>r || pitch==0 || count==0 || z<32 || z>4095 || l< -480 || r>480 ||
        top< -480 || top as i64+(count as i64-1)*pitch as i64>480{return false}
    for i in 0..count{
        let y=(top as i32+i as i32*pitch as i32)as i16;
        emit(Strip::face(l,r,y,y,z,LIGHT));
    }
    true
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn ranges(){
        assert!(END<=4096);
        for w in 0..=u16::MAX{
            let r=remap(w);
            if r==w{continue}
            assert!(r>>12<15);
            let tile=pattern(r&4095).unwrap();
            let q=[w>>12,w>>8&15,w>>4&15,w&15];
            for v in tile{assert!(q.contains(&(if v==15{r>>12}else{v as u16})))}
        }
    }
    #[test]fn protected(){
        for n in [0x4991,0x114b,0x11a1,0x4422,0xffff,0x0f01,0x0000]{
            assert_eq!(remap(n),n);
        }
        assert_eq!(pattern(0xf5f),None);
    }
    #[test]fn bounded(){
        assert!(!windows(0,4,479,2,2,64,|_|panic!()));
        assert!(!windows(1,0,20,1,1,64,|_|panic!()));
        assert!(!windows(1,4,0,u16::MAX,u16::MAX,64,|_|panic!()));
    }
}
/// Voie oblique ou rampe horizontale entre deux sections parallèles.
/// Chaque section donne le centre X, la demi-largeur et la profondeur Z.
/// Les deux segments peuvent avoir des largeurs différentes.
///
/// ```
/// use ir68_3d::facade::road;
/// let rue=road((-4,2,80),(16,2,208),26,4).unwrap();
/// assert_eq!((rue.a.lo,rue.b.hi),(-6,18));
/// ```
pub fn road(a:(i16,u16,i16),b:(i16,u16,i16),y:i16,ink:u16)->Option<Strip>{
    let edge=|(x,r,z):(i16,u16,i16)|{
        if (x as i32).abs()+r as i32>480 || !(32..=4095).contains(&z){return None}
        Some(crate::city::Edge{axis:y,lo:x-r as i16,hi:x+r as i16,z})
    };
    if ink>14 || !( -480..=480).contains(&y){return None}
    Some(Strip{a:edge(a)?,b:edge(b)?,vertical:0,ink})
}
#[cfg(test)]
mod streets {
    use super::*;
    #[test]fn extremes(){
        assert_eq!(road((0,65535,64),(1,3,200),0,1),None);
        assert_eq!(road((0,3,64),(i16::MIN,3,200),0,1),None);
        assert_eq!(road((0,3,31),(0,3,200),0,1),None);
    }
}

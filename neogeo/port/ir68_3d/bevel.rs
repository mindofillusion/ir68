//! Diagonales à deux couleurs sur le plan FIX, sans nouvelle banque.
//! Les quadruplets ordinaires conservent leurs indices. Un indice de
//! tuile F00 à F3E réserve quatre orientations de triangle.
//!
//! ~~~
//! use ir68_3d::bevel::{encode,pattern};
//! let w=encode(0x4333);
//! assert_eq!(w,0x4f03);
//! assert_eq!(pattern(w&4095)[0],15);
//! assert_eq!(pattern(w&4095)[7],3);
//! ~~~

/// Entrée de la table de substitution indexée par les quatre couleurs
/// 0 à 14, du coin supérieur gauche au coin inférieur droit. La couleur
/// isolée devient la couleur 15 de la palette sélectionnée.
/// Le fond 0 et les configurations ambiguës restent inchangés.
pub const fn encode(word:u16)->u16{
    let (a,b,c,d)=(word>>12,(word>>8)&15,(word>>4)&15,word&15);
    if a==0||b==0||c==0||d==0||a==15||b==15||c==15||d==15{return word}
    if a==b && b==c && c==d { return word }
    if b==c && c==d {return (a<<12)|0xf00|b}
    if a==c && c==d {return (b<<12)|0xf10|a}
    if a==b && b==d {return (c<<12)|0xf20|a}
    if a==b && b==c {return (d<<12)|0xf30|a}
    word
}

/// Construire les 4096 motifs hors ligne. Les indices normaux reprennent
/// la disposition des quatre quadrants de 114N.
pub fn pattern(index:u16)->[u8;64]{
    let index=index&4095;
    let mut tile=[0;64];
    for y in 0..8 {for x in 0..8{
        let k=(y/4)*2+x/4;
        tile[8*y+x]=if (0xf00..0xf40).contains(&index) {
            let dx=if index&16==0{x}else{7-x};
            let dy=if index&32==0{y}else{7-y};
            if dx+dy<5 {15}else{(index&15)as u8}
        }else if k==0{15}else{((index>>(12-4*k))&15)as u8};
    }}
    tile
}
/// Carte FIX en colonnes. La substitution facultative demande une
/// continuité diagonale au-delà de la tuile. Les tuiles du pourtour et
/// de la zone réservée restent intactes. Chaque entrée doit valoir 0 à 14.
pub fn pack(grid:&[u16;4000],out:&mut[u16;1000],diagonal:bool){
    for x in 0..40 {for y in 0..25 {
        let i=y*160+x*2;
        let c=|j:usize|grid[i+j]&15;
        let w=(c(0)<<12)|(c(1)<<8)|(c(80)<<4)|c(81);
        let mut candidate=w;
        if diagonal && x>0 && x<39 && y>0 && y<20 {
            let t=encode(w);
            if t!=w {
                let col=((t>>4)&1)as i32;
                let row=((t>>5)&1)as i32;
                let idx=i as i32+row*80+col;
                let step=2*col-1-80*(2*row-1);
                if grid[(idx+step)as usize]&15==t>>12 || grid[(idx-step)as usize]&15==t>>12{
                    candidate=t;
                }
            }
        }
        out[x*25+y]=candidate;
    }}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn exhaustive(){
        let mut changed=0;
        for w in 0..=u16::MAX{
            let colors=[12,8,4,0].map(|n|(w>>n)&15u16);
            if colors.contains(&15){continue}
            let e=encode(w);
            if e!=w{changed+=1;}
            let tile=pattern(e);
            for (j,p) in [18,21,42,45].iter().enumerate(){
                let c=tile[*p]as u16;
                assert_eq!(if c==15{e>>12}else{c},colors[j],"{w:04x}");
            }
        }
        assert_eq!(changed,4*14*13);
    }
}
#[cfg(test)]
mod protected {
    use super::*;
    #[test]fn right_angles(){
        let mut g=[2;4000];
        let mut out=[0;1000];
        for y in 7..27 {for x in 9..31 {g[y*80+x]=11;}}
        pack(&g,&mut out,true);
        let mut plain=[0;1000];
        pack(&g,&mut plain,false);
        assert_eq!(out,plain);
        g[6*80+10]=11;
        pack(&g,&mut out,true);
        assert_ne!(out,plain);
        assert!(out.iter().any(|w|w&0xf00==0xf00));
    }
}

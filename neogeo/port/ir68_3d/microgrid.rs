//! Projection d’hexaèdres sur une grille de 160 × 84 cases de 2 × 2 pixels.
//! Le plan FIX conserve sa fenêtre 320 × 168 et sa banque de 128 Kio.
//! Les coordonnées de la vue sont celles de [crate::solid::View].
//!
//! ~~~
//! use ir68_3d::{microgrid::{Grid,encode},solid::{Solid,Style}};
//! let cube=Solid::cuboid([-128,-128,1024],[128,128,1280]).unwrap();
//! let view=cube.project([0;3],[160,88]).unwrap();
//! let mut grid=Grid::new();
//! grid.draw(&view,Style([4,3,4,3,5,5])).unwrap();
//! assert_eq!(grid.0[44*160+80],4);
//! assert_eq!(encode([4;16]).unwrap(),0x4001);
//! ~~~
use crate::solid::{View,Style,Fault,Quarter,FACES};

/// Motifs à deux encres. Le premier échantillon donne la palette.
/// Le bit i−1 désigne l’encre secondaire pour l’échantillon i.
/// Les 87 demi-plans distincts sont complétés par des angles et bandes.
pub const MASKS:[u16;96]=[
    0x0000,0x0004,0x0006,0x0007,0x0044,0x0046,0x0047,0x0066,
    0x0067,0x0078,0x0444,0x0446,0x0466,0x0467,0x0780,0x0800,
    0x0880,0x0888,0x1111,0x1800,0x1880,0x1888,0x1980,0x1988,
    0x19e6,0x2222,0x3800,0x3880,0x3980,0x3988,0x4000,0x4400,
    0x4440,0x4444,0x4446,0x4466,0x4467,0x4666,0x4667,0x4677,
    0x6000,0x6400,0x6440,0x6444,0x6600,0x6640,0x6644,0x6664,
    0x6666,0x6667,0x6677,0x6777,0x7000,0x7400,0x7600,0x7640,
    0x7644,0x7664,0x7666,0x7764,0x7766,0x7776,0x7777,0x7800,
    0x7880,0x7980,0x7988,0x7b80,0x7b88,0x7b98,0x7c00,0x7e00,
    0x7e40,0x7f00,0x7f40,0x7f60,0x7f64,0x7f66,0x7f76,0x7f77,
    0x7f80,0x7f88,0x7f98,0x7fb8,0x7fc0,0x7fe0,0x7fe4,0x7fe6,
    0x7ff0,0x7ff4,0x7ff6,0x7ff7,0x7ff8,0x7ffc,0x7ffe,0x7fff,
];

/// Générer la table hors ligne. À égalité, retenir le plus petit masque.
pub fn nearest(bits:u16)->u8 {
    let mut best=16; let mut id=0;
    for (i,&m) in MASKS.iter().enumerate(){
        let d=crate::mask16::distance(bits & 32767, m);
        if d<best {best=d;id=i as u8;if d==0{break}}
    }
    id
}
/// Une tuile 8 × 8. Entrées en ordre de lecture, quatre lignes de quatre.
/// Les couleurs 1 à 14 sont opaques. L’indice de tuile 0 est réservé.
pub fn encode(tile:[u8;16])->Result<u16,Fault>{
    convert(tile,nearest)
}
fn convert(tile:[u8;16],lookup:impl FnOnce(u16)->u8)->Result<u16,Fault>{
    if tile.iter().any(|&v|v==0||v>14){return Err(Fault::Ink)}
    let a=tile[0];
    let mut b=0;
    let mut mask=0;
    for (i,&v) in tile.iter().enumerate().skip(1){
        if v==a{continue}
        if b!=0&&v!=b{
            let [r,l,s]=[3,12,15].map(|i|tile[i]as u16-1);
            return Ok(((a as u16)<<12)|(1345+(r*14+l)*14+s))
        }
        b=v;mask|=1<<(i-1);
    }
    let id=if b==0{1}else{1+(b as u16-1)*96+lookup(mask)as u16};
    Ok(((a as u16)<<12)|id)
}
/// Générer les 4096 motifs d’une banque S. La palette n remplace
/// l’entrée 15 par la couleur n. Les indices 1 à 14 sont invariants.
pub fn pattern(index:u16)->[u8;64]{
    let n=index&4095;
    let mut out=[0;64];
    if n==0||n>4088{return out}
    for y in 0..8{for x in 0..8{
        let i=(y/2)*4+x/2;
        out[y*8+x]=if n<=1344{
            let shape=MASKS[((n-1)%96)as usize];
            if i==0||shape&(1<<(i-1))==0 {15}else{(1+(n-1)/96)as u8}
        }else{
            let j=n-1345;
            [15,1+j/196,1+(j/14)%14,1+j%14][(y/4)*2+x/4]as u8
        };
    }}
    out
}

/// Tampon de 13 440 octets. Chaque case contient une encre 1 à 14.
pub struct Grid(pub [u8;13440]);
impl Default for Grid { fn default()->Self {Self::new()} }
fn crossing(mut a:Quarter,mut b:Quarter,y:i32)->Option<i32>{
    if a[1]>b[1]{core::mem::swap(&mut a,&mut b)}
    if y<i32::from(a[1])||y>=i32::from(b[1]){return None}
    let dy=i32::from(b[1])-i32::from(a[1]);
    let dx=i32::from(b[0])-i32::from(a[0]);
    let n=(i32::from(a[0])+4)*dy+(y-i32::from(a[1]))*dx-1;
    Some((n/(8*dy)).clamp(0,160))
}
impl Grid{
    pub const fn new()->Self{Self([1;13440])}
    pub fn clear(&mut self,sky:u8,ground:u8)->Result<(),Fault>{
        if [sky,ground].iter().any(|&c|c==0||c>14){return Err(Fault::Ink)}
        self.0[..7040].fill(sky);self.0[7040..].fill(ground);Ok(())
    }
    /// Rendu du fond vers l’avant, sans tampon de profondeur. Reprendre
    /// les mêmes sommets et le même ordre de visibilité que pour 114N.
    pub fn draw(&mut self,view:&View,style:Style)->Result<u8,Fault>{
        if style.0.iter().any(|&c|c==0||c>14){return Err(Fault::Ink)}
        let mut mask=0;
        for (face,f) in FACES.iter().enumerate(){
            let p=f.map(|k|view.points()[k]);
            let mut area=0;
            let (mut top,mut end)=(84,0);
            for k in 0..4{
                let [x,y]=p[k].map(i32::from);
                let [r,b]=p[(k+1)%4].map(i32::from);
                area+=x*b-y*r;
                let row=((y+3)>>3).clamp(0,84);
                top=top.min(row);end=end.max(row);
            }
            if area<=0{continue}
            for row in top..end{
                let (mut l,mut r)=(160,0);
                for k in 0..4{
                    if let Some(x)=crossing(p[k],p[(k+1)%4],8*row+4){
                        l=l.min(x);r=r.max(x);
                    }
                }
                if l<r {
                    self.0[(row*160+l)as usize..(row*160+r)as usize].fill(style.0[face]as u8);
                    mask|=1<<face;
                }
            }
        }
        Ok(mask)
    }
    /// Retourne les seize échantillons d’une tuile de la zone active.
    pub fn tile(&self,x:usize,y:usize)->Option<[u8;16]>{
        if x>=40||y>=21{return None}
        Some(core::array::from_fn(|i|self.0[640*y+4*x+160*(i/4)+i%4]))
    }
    /// 40 colonnes de 25 mots. Les quatre dernières tuiles restent vides.
    pub fn pack(&self,out:&mut[u16;1000],lookup:&[u8;32768])->Result<(),Fault>{
        for x in 0..40{for y in 0..25{
            out[x*25+y]=if let Some(tile)=self.tile(x,y){
                convert(tile,|m|lookup[m as usize])?
            }else{0};
        }}
        Ok(())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::solid::Solid;
    fn read(w:u16)->[u8;16]{
        let t=pattern(w);
        core::array::from_fn(|i|{let v=t[(i/4)*16+(i%4)*2];if v==15{(w>>12)as u8}else{v}})
    }
    #[test]fn masks(){
        for m in MASKS{
            let t=core::array::from_fn(|i|if i>0&&m&(1<<(i-1))!=0{14}else{1});
            assert_eq!(read(encode(t).unwrap()),t);
        }
        for i in 0..32768{
            let t=core::array::from_fn(|j|if j>0&&i&(1<<(j-1))!=0{3}else{11});
            let w=encode(t).unwrap();
            assert!(w&4095<=1344);
            assert!(read(w).iter().all(|&c|c==3||c==11));
        }
    }
    #[test]fn quadrants(){
        for n in 1345..=4088 {
            let t=read(n|0x9000);
            assert_eq!(read(encode(t).unwrap()),t);
        }
        assert_eq!(encode([15;16]),Err(Fault::Ink));
        assert_eq!(encode([0;16]),Err(Fault::Ink));
    }
    #[test]fn exact(){
        let b=Solid::cuboid([-128,-128,1024],[128,128,1280]).unwrap();
        let mut g=Grid::new();
        let v=b.project([0;3],[160,88]).unwrap();
        g.draw(&v,Style([4;6])).unwrap();
        assert_eq!(g.0.iter().filter(|&&c|c==4).count(),32*32);
        assert!(g.tile(40,0).is_none());
        assert!(g.tile(0,21).is_none());
    }
}

#[path="micro_lines.rs"]
mod lines;
/// Même carte FIX que [pattern], mais les frontières qui admettent
/// un séparateur rectiligne sont échantillonnées sur les 64 pixels.
/// Le type de banque est choisi lors de la construction de la cartouche.
/// Les angles et les tuiles multicolores gardent leur motif discret.
pub fn line_pattern(index:u16)->[u8;64]{
    let n=index&4095;
    if !(1..=1344).contains(&n){return pattern(n)}
    let [a,b,t]=lines::LINES[((n-1)%96)as usize];
    if a==0&&b==0{return pattern(n)}
    core::array::from_fn(|i|{
        let x=2*(i%8)as i16-1;
        let y=2*(i/8)as i16-1;
        if a*x+b*y>t {1+((n-1)/96)as u8}else{15}
    })
}

#[cfg(test)]
mod profile{
    use super::*;
    #[test]fn plateaus(){
        for c in 1..=14{
            let w=encode([c;16]).unwrap();
            assert!(line_pattern(w).iter().all(|&a|a==15));
        }
        for i in 1..=1344{
            let m=line_pattern(i);
            assert!(m.iter().all(|&a|a==15||a==1+((i-1)/96)as u8));
        }
        for i in 1345..4096{assert_eq!(line_pattern(i),pattern(i))}
    }
}

/// La tuile FIX ne sait pas conserver toutes les couleurs. L’appelant
/// doit respecter le budget, réduire les détails ou garder la vue précédente.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum PackError { Ink, Capacity }

/// 96 petites primitives. Quatre primitives par tuile insuffisante.
/// Les quatre tableaux sont les numéros C, les palettes, les Y et les X.
pub struct Exact {
    pub map:[u16;1000],
    pub sprites:[[u16;96];4],
    pub used:usize,
}
impl Default for Exact {fn default()->Self{Self::new()}}
impl Exact{
    pub const fn new()->Self{Self{map:[0;1000],sprites:[[0;96];4],used:0}}
    /// Pic de bandes actives sur une ligne, zones transparentes comprises.
    pub fn peak(&self)->usize{
        let mut lines=[0u8;192];
        for &y in &self.sprites[2][..self.used]{
            let row=496-((y>>7)as usize);
            for v in &mut lines[row..row+16]{*v+=1;}
        }
        lines.iter().copied().max().unwrap_or(0)as usize
    }
}
/// Une tuile C contient quatre carrés de deux pixels de côté. Sa palette
/// porte l’encre du carré supérieur gauche. Le reste reste transparent.
pub fn patch(index:u16)->[u8;256]{
    let mut tile=[0;256];
    if !(1..=2744).contains(&index){return tile}
    let n=index-1;
    let inks=[15,1+n/196,1+(n/14)%14,1+n%14];
    for y in 0..4 {for x in 0..4 {tile[16*y+x]=inks[(y/2)*2+x/2]as u8;}}
    tile
}
/// 0..95 si le masque existe, 255 sinon. Construire une fois en ROM.
pub fn exact_index(bits:u16)->u8{
    MASKS.binary_search(&bits).map(|k|k as u8).unwrap_or(255)
}
impl Grid{
    /// Grille sans perte à la résolution de 160 × 84. Employer la banque
    /// [pattern], la banque [patch] et une table générée par [exact_index].
    /// Ne publier le tampon qu’en cas de succès. La limite est explicite.
    pub fn pack_exact(&self,out:&mut Exact,lookup:&[u8;32768])->Result<(),PackError>{
        out.used=0;
        out.sprites=[[0;96];4];
        for x in 0..40 {for y in 0..25 {
            let at=x*25+y;
            out.map[at]=0;
            let Some(t)=self.tile(x,y)else{continue};
            if t.iter().any(|&v|v==0||v>14){return Err(PackError::Ink)}
            let mut bits=0;let mut b=0;let mut binary=true;
            for (i,&v) in t.iter().enumerate().skip(1){
                if v==t[0]{continue}
                if b!=0&&v!=b{binary=false;break}
                b=v;bits|=1<<(i-1);
            }
            let m=lookup[bits]as usize;
            if binary&&m<96&&MASKS[m]==bits as u16 {
                let k=if b==0{1}else{1+(b as u16-1)*96+m as u16};
                out.map[at]=((t[0]as u16)<<12)|k;
                continue
            }
            if out.used+4>96{return Err(PackError::Capacity)}
            for q in 0..4 {
                let i=(q/2)*8+(q%2)*2;
                let [a,b,c,e]=[0,1,4,5].map(|off|u16::from(t[i+off]));
                let k=out.used;
                out.sprites[0][k]=1+((b-1)*14+c-1)*14+e-1;
                out.sprites[1][k]=a<<8;
                out.sprites[2][k]=(((496-8*y-4*(q/2))as u16)<<7)|1;
                out.sprites[3][k]=((8*x+4*(q%2))as u16)<<7;
                out.used+=1;
            }
        }}
        Ok(())
    }
}
#[test]
fn nearest_keeps_first_match_and_ignores_palette() {
    for bits in 0..=0x7fffu16 {
        let expected = MASKS.iter().enumerate()
            .min_by_key(|(_, m)| (bits ^ **m).count_ones())
            .unwrap().0 as u8;
        assert_eq!(nearest(bits), expected);
        assert_eq!(nearest(bits | 0x8000), expected);
    }
}

#[cfg(test)]
mod lossless{
    use super::*;
    #[test]fn junctions(){
        let mut g=Grid::new();
        let lut=core::array::from_fn(|i|exact_index(i as u16));
        let mut frame=Exact::new();
        for j in 0..25{
            let i=4*j;
            g.0[i]=4;g.0[i+1]=5;g.0[i+160]=3;
            let result=g.pack_exact(&mut frame,&lut);
            if j<24{
                result.unwrap();assert_eq!(frame.used,4*(j+1));
                assert_eq!(frame.peak(),frame.used);
                let sprite=patch(frame.sprites[0][j*4]);
                assert_eq!([sprite[0],sprite[2],sprite[32],sprite[34]],[15,5,3,1]);
            }else{assert_eq!(result,Err(PackError::Capacity));}
        }
    }
}

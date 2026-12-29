//! Conversion des pixels de travail en mots FIX, après le test de profondeur.
//!
//! Chaque mot de travail contient la profondeur dans les douze bits forts
//! et l'encre dans les quatre bits faibles. Former une tuile 8 × 8 à
//! partir d'un carré de quatre échantillons, en ordre de lecture.
//! La table de paires est destinée à la ROM programme. La conserver hors
//! de la pile du 68000. Pour un support sans table, utiliser directement
//! [tile]. Les 16 palettes de [broadcast] forment un groupe indépendant.
//!
//! ```
//! use ir68_3d::fixpack::{pair, tile};
//! let p = [0x112a, 0x223b, 0x334c, 0x445d];
//! assert_eq!(tile(p), 0xabcd);
//! assert_eq!(pair(0xfafb), 0xab);
//! ```

/// Le MC68000 charge les octets de poids faible avec MOVEP.W sur les
/// adresses impaires successives espacées de deux octets.
pub const MASK:u16=0x0f0f;
pub const SIZE:usize=MASK as usize+1;
#[inline(always)]
pub const fn pair(bytes:u16)->u8{
    (((bytes >> 4)&0xf0) | (bytes&15)) as u8
}
#[inline(always)]
pub const fn tile(p:[u16;4])->u16{
    (p[0]<<12)|((p[1]&15)<<8)|((p[2]&15)<<4)|(p[3]&15)
}
/// Construire hors cible. Les trous permettent un adressage direct après
/// masquage, sans décalage d'index supplémentaire.
pub const fn pairs()->[u8;SIZE]{
    let mut out=[0;SIZE];
    let mut i=0;
    while i<SIZE {out[i]=pair(i as u16);i+=1;}
    out
}
/// Nombre de mots stockés pour la variante à préfixe partagé.
pub const STREAM:usize=14+2*16+1;
/// Détecter quatorze couleurs communes aux seize palettes, conserver les
/// deux autres dans l'ordre inverse des palettes puis la couleur de fond.
/// Revenir à la copie directe si une seule des couleurs communes change.
///
/// ```
/// use ir68_3d::fixpack::broadcast;
/// let mut ram = [0u16;257];
/// ram[15]=0x1234;
/// ram[255]=0x6789;
/// ram[256]=0xf000;
/// let stream=broadcast(&ram).unwrap();
/// assert_eq!([stream[15],stream[45],stream[46]],[0x6789,0x1234,0xf000]);
/// ram[16]=1;
/// assert!(broadcast(&ram).is_none());
/// ```
pub fn broadcast(src:&[u16;257])->Option<[u16;STREAM]>{
    let mut data=[0;STREAM];
    data[..14].copy_from_slice(&src[..14]);
    for (i,palette) in src[..256].chunks_exact(16).rev().enumerate(){
        if palette[..14]!=data[..14]{return None}
        data[14+i*2..16+i*2].copy_from_slice(&palette[14..]);
    }
    data[46]=src[256];
    Some(data)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn exhaustive(){
        let lut=pairs();
        for v in 0..=u16::MAX{
            let p=[0xfff0|(v>>12),0xfed0|(v>>8&15),0xaba0|(v>>4&15),0x1110|(v&15)];
            let load=|a:u16,b:u16|lut[(((a<<8)| (b&255))&MASK)as usize];
            assert_eq!(u16::from_be_bytes([load(p[0],p[1]),load(p[2],p[3])]),tile(p));
            assert_eq!(tile(p),v);
            assert_eq!(lut[(v&MASK)as usize],pair(v));
        }
    }
    #[test]fn every_position(){
        for n in 0..257{
            let mut original=[0;257];
            original[n]=1;
            assert_eq!(broadcast(&original).is_some(),n==256 || n%16>=14);
        }
    }
    #[test]fn invert(){
        let src=core::array::from_fn(|i|if i%16<14 && i<256 {i as u16%16}else{0x6000+i as u16});
        let data=broadcast(&src).unwrap();
        for i in 0..16{
            assert_eq!(&data[..14],&src[i*16..i*16+14]);
            assert_eq!(&data[44-2*i..46-2*i],&src[i*16+14..i*16+16]);
        }
        assert_eq!(data[46],src[256]);
    }
}

/// Lignes à initialiser avant le calcul des surfaces. Réduire ce nombre
/// uniquement si le sol écrit les 80 colonnes des 24 dernières lignes,
/// même en présence d'un plan entièrement vide.
///
/// ```
/// use ir68_3d::fixpack::{clear_rows, phase};
/// assert_eq!((clear_rows(true),clear_rows(false)),(26,50));
/// assert_eq!(phase(-1,1,1),false);
/// ```
pub const fn clear_rows(full_floor:bool)->u16{if full_floor{26}else{50}}

/// Le damier choisit une teinte via le bit 11 de la coordonnée.
/// La translation modulo 65536 du 68000 est volontaire.
pub const fn phase(start:i16,stride:i16,column:u16)->bool{
    let u=(start as u16).wrapping_add((stride as u16).wrapping_mul(column));
    u&2048!=0
}
#[cfg(test)]
mod floor_tests{
    use super::*;
    #[test]fn sign_bit(){
        for u in 0..=u16::MAX{
            for step in [0,1,-1,48,1536,32767,i16::MIN]{
                let base=u<<4;
                let inc=(step as u16)<<4;
                for x in [0,1,39,79]{
                    let sign=base.wrapping_add(inc.wrapping_mul(x))&0x8000!=0;
                    assert_eq!(phase(u as i16,step,x),sign);
                }
            }
        }
    }
}

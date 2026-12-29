//! Décisions partagées entre plusieurs panneaux et angles.
//!
//! Chaque entrée contient les limites à vérifier et deux masques disjoints.
//! Les bits de poids faible écartent des objets. Ceux de l'octet suivant
//! choisissent le niveau réduit. Le code appelant garantit que le panneau
//! est opaque et que la scène correspond à la calibration.
//!
//! ```
//! use ir68_3d::{edges::EdgeMap,witness::Witness};
//! let mut direct=[true;256];
//! direct[0]=false;
//! let map=EdgeMap::ordered([[54,65],[104,115]], [0;256], direct).unwrap();
//! let mut index=[255;128];
//! index[0]=0;
//! // Le premier objet est caché, le second simplifiable si [54,110) est opaque.
//! let w=Witness::new(&map,[0,0],1,index,[(54,210,513)]).unwrap();
//! assert_eq!(w.choose(0,54,110),Some(513));
//! assert_eq!(w.choose(0,54,109),None);
//! assert_eq!(w.choose(1,54,110),None);
//! ```
//!
//! Avec un résultat absent, reprendre le dessin complet ou appliquer un
//! sélecteur général. Ne jamais ignorer une vérification de bord.
//! Le constructeur vérifie le format et la correspondance avec EdgeMap.
//! Il faut valider séparément les dessins et les pixels qui diffèrent.
use crate::edges::EdgeMap;

/// Dictionnaire de N décisions pour une fenêtre de 1 à 128 angles.
/// Exposer IR68_WITNESS dans la section `.ir68.witness`.
#[repr(C)]
pub struct Witness<const N:usize> {
    version:u16, count:u16, shifts:[u8;2], len:u8, objects:u8,
    check:u16, reserved:u16,
    words:[u32;N], indices:[u8;128],
}
impl<const N:usize> Witness<N> {
    /// Décalages pairs pour les angles pairs puis impairs, modulo 256.
    /// La fenêtre doit correspondre aux angles de capture de la carte.
    /// Compléter les cases inutilisées par 255. Chaque triplet donne
    /// (gauche maximale, marge droite maximale depuis 320, masques).
    pub const fn new(map:&EdgeMap,shifts:[u8;2],len:u8,indices:[u8;128],
                     entries:[(u8,u8,u16);N])->Option<Self> {
        if N==0 || N>128 || len==0 || len>128 || (shifts[0]|shifts[1])&1!=0 {return None;}
        let mask=map.edges()[320] as u16;
        let objects=mask.count_ones()as u8;
        let mut words=[0;N];
        let mut sum=N as u32+3*shifts[0]as u32+5*shifts[1]as u32+7*len as u32+11*mask as u32;
        let mut i=0;
        while i<N {
            let (l,r,m)=entries[i];
            if m&!(mask|(mask<<8))!=0 || m&(m>>8)!=0 {return None;}
            let hi=(l as u32)*256+r as u32;
            words[i]=(hi<<16)|m as u32;
            sum+=(2*i+13)as u32*hi+(2*i+15)as u32*m as u32;
            i+=1;
        }
        let mut used=0u128;
        i=0;
        while i<256 {
            let Some(route)=map.route(i as u32)else{return None;};
            let index=(i as u8).wrapping_add(shifts[i&1]);
            if (index<len)==route.direct {return None;}
            if index<len {
                let code=indices[index as usize]as usize;
                if code>=N {return None;}
                let (l,r,m)=entries[code];
                if l as u16+r as u16>=320 && (m&255!=0 || (m>>8)&!(route.reduced as u16)!=0) {return None;}
                used|=1u128<<code;
            }
            sum+=(i+17)as u32*map.levels()[i]as u32;
            i+=1;
        }
        if used.count_ones()!=N as u32 {return None;}
        i=0;
        while i<128 {
            if i>=len as usize && indices[i]!=255 {return None;}
            sum+=(2*i+19)as u32*indices[i]as u32;
            i+=1;
        }
        i=0;
        while i<322 {
            sum+=(i+23)as u32*map.edges()[i]as u32;
            i+=1;
        }
        Some(Self{version:0x8201,count:N as u16,shifts,len,objects,
             check:sum as u16,reserved:0,words,indices})
    }
    /// Exiger une seule occurrence du dictionnaire et de ses indices
    /// dans la P1 liée et dans sa représentation en cartouche.
    /// Cette option ne change ni les seuils ni les décisions.
    /// Utiliser la statique de la section pour toutes les lectures,
    /// y compris le calcul de la position de l'angle.
    pub const fn single_copy(mut self)->Self {
        if self.version==0x8201 {
            self.version=0x8301;
            self.check^=0x8301;
        }
        self
    }
    /// Accès direct pour les lectures volatiles en ROM.
    pub const fn words(&self)->&[u32;N] {&self.words}
    /// Codes de la fenêtre. Ne jamais déréférencer 255.
    pub const fn indices(&self)->&[u8;128] {&self.indices}
    /// Position de l'angle dans la fenêtre de capture.
    pub const fn slot(&self,j:u32)->Option<usize> {
        if j>255 {return None;}
        let p=(j as u8).wrapping_add(self.shifts[(j&1)as usize]);
        if p>=self.len {None}else{Some(p as usize)}
    }
    /// Lire un panneau capturé après validation de la pose et de l'opacité.
    /// La fermeture renvoie (colonne gauche, largeur doublée). Elle est
    /// ignorée si la voie est directe ou l'angle invalide. Un retour nul
    /// prescrit le dessin complet, y compris si le panneau est invalide.
    /// Les mots de 16 bits suivent le format de cover::Segment.
    ///
    /// ```
    /// use ir68_3d::{edges::EdgeMap,witness::Witness};
    /// let mut direct=[true;256];
    /// direct[0]=false;
    /// let map=EdgeMap::ordered([[54,65]],[0;256],direct).unwrap();
    /// let mut keys=[255;128];
    /// keys[0]=0;
    /// let w=Witness::new(&map,[0,0],1,keys,[(54,255,1)]).unwrap();
    /// assert_eq!(w.from_capture(0,|| (54,22)),1);
    /// assert_eq!(w.from_capture(0,|| (54,23)),0);
    /// assert_eq!(w.from_capture(1,|| unreachable!()),0);
    /// ```
    #[inline(always)]
    pub fn from_capture(&self,j:u32,read:impl FnOnce()->(u16,u16))->u32 {
        use core::ptr::read_volatile as get;
        let Some(index)=self.slot(j) else {return 0;};
        let (x,doubled)=read();
        let width=doubled>>1;
        if doubled==0 || doubled&1!=0 {return 0;}
        // slot garantit index < len <= 128. Le constructeur impose code < N.
        // Les limites occupent les deux octets de poids fort. Le masque
        // occupe le demi-mot de poids faible, aligné comme le mot initial.
        unsafe {
            let code=get(self.indices.as_ptr().add(index));
            let entry=self.words.as_ptr().add(code as usize).cast::<u8>();
            let be=cfg!(target_endian="big");
            let left=get(entry.add(if be{0}else{3}))as u16;
            if x>left {return 0;}
            let margin=get(entry.add(if be{1}else{2}))as u16;
            // x <= 255 et width <= 32 767. Une droite > 320 donne une
            // différence modulaire supérieure à toute marge sur un octet.
            if 320u16.wrapping_sub(x+width)>margin {return 0;}
            get(entry.add(if be{2}else{0}).cast::<u16>())as u32
        }
    }
    /// Lire un panneau semi-ouvert. Some(0) représente une décision
    /// valide de tout dessiner au niveau haut.
    pub const fn choose(&self,j:u32,left:u32,right:u32)->Option<u16> {
        if left>=right || right>320 {return None;}
        let Some(i)=self.slot(j)else{return None;};
        let word=self.words[self.indices[i]as usize];
        if left>word>>24 || 320-right>((word>>16)&255) {return None;}
        Some(word as u16)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn map()->EdgeMap {
        let mut direct=[true;256];
        direct[254]=false;direct[253]=false;
        EdgeMap::ordered([[10,20],[40,50]],[2;256],direct).unwrap()
    }
    #[test]
    fn guards() {
        let mut keys=[255;128];keys[0]=0;keys[1]=1;
        let w=Witness::new(&map(),[2,4],2,keys,[(10,250,513),(255,255,512)]).unwrap();
        assert_eq!(core::mem::size_of::<Witness<24>>(),236);
        for j in 0..512 {assert_eq!(w.slot(j),match j{254=>Some(0),253=>Some(1),_=>None});}
        for a in 0..322 {
            for b in 0..322 {
                assert_eq!(w.choose(254,a,b),if a<=10 && (70..=320).contains(&b){Some(513)}else{None});
            }
        }
        assert_eq!(w.choose(253,0,320),Some(512));
    }
    #[test]
    fn one_copy() {
        let mut keys=[255;128];keys[0]=0;keys[1]=1;
        let base=|| Witness::new(&map(),[2,4],2,keys,[(10,250,513),(255,255,512)]).unwrap();
        let first=base().single_copy();
        let next=base().single_copy().single_copy();
        assert_eq!(next.version,0x8301);
        assert_eq!(first.check,next.check);
        assert_eq!(first.check^base().check,0x8301);
        for j in 0..=256 {assert_eq!(next.choose(j,1,80),base().choose(j,1,80));}
    }
    #[test]
    fn captured_words() {
        let mut keys=[255;128];keys[0]=0;keys[1]=1;
        let w=Witness::new(&map(),[2,4],2,keys,[(10,250,513),(255,255,512)]).unwrap();
        for j in [253,254] {
            for x in [0u16,10,11,255,256,320,65535] {
                for d in 0..=u16::MAX {
                    let gold=if d&1==0 {w.choose(j,x as u32,x as u32+(d>>1)as u32).unwrap_or(0)}else{0};
                    assert_eq!(w.from_capture(j,||(x,d)),gold as u32);
                }
            }
        }
        for j in [0,252,255,256,u32::MAX] {assert_eq!(w.from_capture(j,||unreachable!()),0);}
    }
    #[test]
    fn reject() {
        let mut k=[255;128];k[0]=0;k[1]=0;
        let f=|s,l,v,x|Witness::new(&map(),s,l,v,[x]).is_none();
        assert!(f([1,4],2,k,(0,0,0)));
        assert!(f([4,4],2,k,(0,0,0)));
        assert!(f([2,4],3,k,(0,0,0)));
        for m in [257,4,1024,65535] {assert!(f([2,4],2,k,(0,0,m)));}
        for m in [1,256] {assert!(f([2,4],2,k,(255,255,m)));}
        assert!(Witness::new(&map(),[2,4],2,k,[(0,0,1),(0,0,2)]).is_none());
        k[3]=0;assert!(f([2,4],2,k,(0,0,0)));
        k[3]=255;k[1]=1;assert!(f([2,4],2,k,(0,0,0)));
    }
}

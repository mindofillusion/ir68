
//! Restitution de couches dont les angles suivent une progression fixe.
//!
//! Chaque couche possède une page de 256 angles. Les pages de détail
//! réduit suivent les pages normales à partir de la couche FIRST_LOW.
//! Les bits 0 à 7 du masque omettent une couche, les bits 8 à 15 demandent
//! son détail réduit. Les autres bits sont réservés à l'appelant.
//!
//! ```
//! use ir68_3d::{layers::layers, replay::Lists};
//! // Deux couches, la seconde a deux niveaux. Toutes les clés
//! // désignent ici le même triplet, uniquement pour cet exemple.
//! let mut table = [768u16;772];
//! table[768..].copy_from_slice(&[1, 12, 0x320, 0x80]);
//! let lists = Lists::<false>::check(&table,768).unwrap();
//! let mut out = [0;1600];
//! let end = layers::<2,1,27,false,1>(&lists,250,0x201,&mut out,64);
//! assert_eq!(end, Some(1));
//! assert_eq!(out[0],12);
//! ```
use crate::replay::Lists;

/// Écrire dans une banque inactive, à partir de la bande zéro.
/// La première phase est un octet. Chaque phase suivante avance de STEP
/// modulo 256, même si une couche est omise. N est compris entre 1 et 8.
/// FIRST_LOW = N signifie qu'aucune page de détail réduit n'existe.
/// Sur échec, abandonner le lot entier. Le préfixe peut avoir été écrit.
/// Le contexte de caméra, les modèles et les translations fixes doivent
/// être validés par l'appelant avant de sélectionner la table.
#[inline(always)]
pub fn layers<const N: usize,const FIRST_LOW: usize,const STEP: u8,
              const INDEXED: bool,const U: usize>(
    lists:&Lists<'_,INDEXED>, mut phase:u8, flags:u16,
    out:&mut[u16],limit:usize
)->Option<usize> {
    if N==0 || N>8 || FIRST_LOW>N || limit>64 || out.len()<1536+limit
        || !matches!(U,1|2|4|8) {return None;}
    // Contrôler les demandes impossibles avant la boucle. Sur la cible
    // m68k, calculer la page sans branchement évite une perte du CCR
    // observée avec rustc 1.85.1 entre CMP et BEQ.
    if ((flags>>8)&!flags)&((1u16<<FIRST_LOW)-1)!=0 {return None;}
    let mut used=0;
    let mut mask=flags;
    let mut i=0;
    while i<N {
        if mask&1==0 {
            let low=(mask>>8)&1;
            // Garder le bit matérialisé. LLVM 19 retransforme sinon
            // le produit par trois en sélection conditionnelle.
            #[cfg(target_arch="m68k")]
            let low=core::hint::black_box(low);
            let page=i+low as usize*(N-FIRST_LOW);
            used=lists.append::<U>(page*256+phase as usize,out,used,limit)?;
        }
        mask>>=1;
        phase=phase.wrapping_add(STEP);
        i+=1;
    }
    Some(used)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn phases_and_mask() {
        let mut rom=[0u16;768*5];
        for i in 0..768 {
            let p=768+4*i;
            rom[i]=p as u16;
            rom[p]=1;
            rom[p+1]=i as u16;
        }
        let t=Lists::<false>::check(&rom,768).unwrap();
        let mut out=[0;1600];
        let mut run=|mask,cap| {
            let end=layers::<2,1,27,false,1>(&t,250,mask,&mut out,cap);
            (end,out[0],out[1])
        };
        assert_eq!(run(0,2),(Some(2),250,277));
        assert_eq!(run(512,2),(Some(2),250,533));
        assert_eq!(run(513,1).1,533);
        assert_eq!(run(3,0).0,Some(0));
        assert_eq!(run(0,1).0,None);
        assert_eq!(run(256,2).0,None);
        assert_eq!(run(0,65).0,None);
        assert!(layers::<9,9,0,false,1>(&t,0,0,&mut out,64).is_none());
        assert!(layers::<1,2,0,false,1>(&t,0,0,&mut out,64).is_none());
    }
}

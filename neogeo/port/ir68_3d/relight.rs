//! Transitions réversibles sur une carte FIX en colonnes, sans allocation.
//!
//! Construire la liste à partir de deux rendus du même point de vue. La carte
//! appartient au moteur jusqu’à la prochaine reconstruction. Toute modification
//! de la caméra, du modèle ou du décor sous-jacent invalide la liste.
//! En cas d’erreur reconstruire la vue entière. Les cellules hors liste ne
//! sont jamais lues lors de la mise à jour.
//!
//! ~~~
//! use ir68_3d::relight::{Change,between,apply};
//! let mut map=[0u16;1000];
//! let mut lit=map;
//! lit[25]=0x1234;
//! let mut storage=[Change::default(); 2];
//! let patch=between(&map,&lit,&mut storage).unwrap();
//! assert_eq!(patch[0].offset,50);
//! apply(&mut map,patch,true).unwrap();
//! assert_eq!(map,lit);
//! apply(&mut map,patch,false).unwrap();
//! assert_eq!(map,[0;1000]);
//! ~~~
#[repr(C)]
#[derive(Default,Clone,Copy,Debug,Eq,PartialEq)]
pub struct Change {
    /// Décalage en octets depuis le premier mot, deux octets par case.
    pub offset:u16,
    /// Mot complet, palette comprise, à l’état initial.
    pub dark:u16,
    /// Mot complet à l’état éclairé.
    pub lit:u16,
}
#[derive(Debug,Eq,PartialEq)]
pub enum Error { Capacity, Reserved, Invalid, Stale }
/// Compile la différence entre deux cartes de 40 × 25 cases. Les quatre
/// dernières lignes sont réservées au tableau de bord. En cas d’erreur,
/// ne pas utiliser la zone de travail, qui peut avoir été partiellement remplie.
pub fn between<'a>(a:&[u16;1000],b:&[u16;1000],out:&'a mut [Change])->Result<&'a [Change],Error>{
    let mut n=0;
    for i in 0..1000 {
        if a[i]==b[i]{continue}
        if i%25>=21{return Err(Error::Reserved)}
        *out.get_mut(n).ok_or(Error::Capacity)?=Change{offset:2*i as u16,dark:a[i],lit:b[i]};
        n+=1;
    }
    Ok(&out[..n])
}
/// Vérifie toute la liste avant la première écriture. Utiliser true pour
/// aller vers lit et false pour revenir vers dark. Une liste vide est valide.
pub fn apply(map:&mut [u16;1000],changes:&[Change],forward:bool)->Result<(),Error>{
    let mut next=0;
    for &Change{offset,dark,lit} in changes{
        if offset<next || offset%2!=0 || offset>=2000 || dark==lit{return Err(Error::Invalid)}
        let i=offset as usize/2;
        if i%25>=21{return Err(Error::Reserved)}
        if map[i] != if forward{dark}else{lit}{return Err(Error::Stale)}
        next=offset+2;
    }
    for c in changes {map[c.offset as usize/2]=if forward{c.lit}else{c.dark};}
    Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn guards(){
        let a=[0;1000];let mut b=a;let mut s=[Change::default();1];
        assert_eq!(between(&a,&b,&mut s),Ok(&[][..]));
        b[42]=2;b[41]=3;
        assert_eq!(between(&a,&b,&mut s),Err(Error::Capacity));
        b[21]=1;assert_eq!(between(&a,&b,&mut s),Err(Error::Reserved));
    }
    #[test] fn atomic(){
        let mut a=[0;1000];
        let first=Change{offset:4,dark:0,lit:1};
        for offset in [0,4,7,42,1998,2000,u16::MAX]{
            assert!(apply(&mut a,&[first,Change{offset,..first}],true).is_err());
            assert_eq!(a,[0;1000]);
        }
        let last=Change{offset:1990,dark:3,..first};
        assert_eq!(apply(&mut a,&[first,last],true),Err(Error::Stale));
        assert_eq!(a,[0;1000]);
        assert_eq!(apply(&mut a,&[Change::default()],true),Err(Error::Invalid));
    }
    #[test] fn full(){
        let mut a=[0;1000];let mut b=a;
        for i in 0..1000{if i%25<21{b[i]=0xf000+i as u16;}}
        let mut s=[Change::default();840];
        let c=between(&a,&b,&mut s).unwrap();assert_eq!(c.len(),840);
        apply(&mut a,c,true).unwrap();assert_eq!(a,b);
        assert_eq!(apply(&mut a,c,true),Err(Error::Stale));
        apply(&mut a,c,false).unwrap();assert_eq!(a,[0;1000]);
    }
}

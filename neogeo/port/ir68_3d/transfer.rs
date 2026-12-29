//! Transferts différentiels de mots vers les plans vidéo Neo Geo.
//!
//! ```
//! use ir68_3d::transfer::{changes, Run};
//! let old = [0, 0, 0, 0, 0];
//! let new = [7, 0, 1, 0, 0];
//! let mut list = Vec::new();
//! changes(Some(&old), &new, 1, |r| list.push(r)).unwrap();
//! assert_eq!(list, [Run { start: 0, len: 3 }]);
//! ```

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub struct Run {
    pub start: u16,
    pub len: u16,
}
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum Error { Length, Address }

/// Nombre de mots inchangés à conserver au prix d'une ouverture de série.
/// Utiliser des coûts exprimés dans la même unité et à pas constant.
pub const fn gap(word:u32, run:u32) -> u16 {
    if word==0 { return u16::MAX }
    let n=run/word;
    if n>u16::MAX as u32 { u16::MAX } else { n as u16 }
}

/// Émet les intervalles en ordre croissant. Au plus `gap` mots non modifiés
/// peuvent séparer deux différences dans un intervalle. Si une autre couche a
/// réutilisé la destination, passer None pour réécrire toute la plage.
pub fn changes(old: Option<&[u16]>, new: &[u16], gap: u16,
               mut emit: impl FnMut(Run)) -> Result<(), Error> {
    match old {
        Some(prior) if prior.len()==new.len() =>
            changes_by(new.len(),gap,|i|prior[i]!=new[i],emit),
        None if new.len()<=u16::MAX as usize => {
            if !new.is_empty() { emit(Run { start:0,len:new.len() as u16 }) }
            Ok(())
        }
        _ => Err(Error::Length),
    }
}

/// Comparer les sources dans leur représentation native. Les indices en
/// mots sont consultés une seule fois dans l'ordre, de zéro à len exclu.
#[inline]
pub fn changes_by(len:usize, gap:u16, mut changed:impl FnMut(usize)->bool,
                  mut emit:impl FnMut(Run)) -> Result<(),Error> {
    if len>u16::MAX as usize { return Err(Error::Length) }
    let mut start=None;
    let mut last=0;
    for i in 0..len as u16 {
        if !changed(i as usize) { continue }
        if let Some(first)=start {
            if i-last-1>gap {
                emit(Run {start:first,len:last-first+1});
                start=Some(i);
            }
        } else {
            start=Some(i);
        }
        last=i;
    }
    if let Some(first)=start { emit(Run {start:first,len:last-first+1}); }
    Ok(())
}

/// Adresse VRAM en mots, avec vérification de la dernière écriture.
/// Les deux banques sont disjointes. Un transfert ne peut pas franchir leur limite.
pub fn address(base: u16, step: u16, r: Run) -> Result<u16, Error> {
    last_address(base,step,r)?;
    Ok(base + r.start * step)
}

/// Dernière écriture de la série. La banque basse contient 32768 mots,
/// donc même au pas minimal aucun indice relatif supérieur à 32767 ne tient.
#[inline]
pub fn last_address(base:u16, step:u16, r:Run) -> Result<u16,Error> {
    if r.len==0 || step==0 || step>32767 { return Err(Error::Address) }
    let end=r.start as u32 + r.len as u32 - 1;
    if end>32767 { return Err(Error::Address) }
    let distance=match step {
        1 => end,
        64 => end<<6,
        128 => end<<7,
        _ => end * step as u32,
    };
    let last=base as u32+distance;
    let limit=if base<0x8000 {0x8000} else {0x8800};
    if last>=limit { return Err(Error::Address) }
    Ok(last as u16)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay() {
        for mask in 0..1024 {
            let mut a = [0u16;10];
            let mut b = a;
            for i in 0..10 { b[i] = ((mask >> i) & 1) as u16; }
            for gap in [0,1,2,65535] {
                a.fill(0);
                changes(Some(&[0;10]), &b, gap, |r| {
                    let i = r.start as usize;
                    let j = i+r.len as usize;
                    a[i..j].copy_from_slice(&b[i..j]);
                }).unwrap();
                assert_eq!(a,b);
            }
        }
    }
    #[test]
    fn limits() {
        let r = Run { start: 1, len: 2 };
        assert_eq!(address(0x7003,32,r),Ok(0x7023));
        assert_eq!(address(0x7ffe,1,r),Err(Error::Address));
        assert_eq!(address(0x87ff,1,r),Err(Error::Address));
        assert_eq!(changes(Some(&[0]),&[],0, |_| panic!()),Err(Error::Length));
        assert_eq!(changes(None,&[],0, |_| panic!()),Ok(()));
    }
}

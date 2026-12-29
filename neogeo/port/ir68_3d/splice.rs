//! Raccord entre un lecteur à pas de trois rafraîchissements et des
//! événements à dates libres. Le lecteur garde son nombre de pas.
//! Un événement qui tombe dans la fenêtre courante déplace la présentation
//! jusqu'à sa date exacte. La fenêtre suivante repart de son origine.
//! Les coûts de préparation doivent être revérifiés sur les pas raccourcis.
//!
//! ```
//! use ir68_3d::splice::{present, delay};
//! assert_eq!(present(195,196),196);
//! assert_eq!(present(198,262),198);
//! assert_eq!(delay(196,198),Some(2));
//! ```

/// Origine de la fenêtre et prochaine échéance dans le même référentiel.
/// Les dates sont cycliques sur 16 bits. Une échéance hors des trois
/// prochains instants ne décale pas la présentation. Le lecteur de ce
/// banc travaille entre 0 et 1 618, sans traverser le retour à zéro.
#[inline(always)]
pub const fn present(base:u16,due:u16)->u16{
    if due.wrapping_sub(base)<3 {due} else {base}
}
/// Intervalle valide, entre 1 et 5 rafraîchissements.
pub const fn delay(now:u16,next:u16)->Option<u16>{
    if next>now && next-now<=5{Some(next-now)}else{None}
}
/// Correspondance entre deux banques FIX. Une forme déjà commune ne
/// demande pas de déplacement. Sinon, conserver le numéro de palette et
/// réserver une entrée dans la banque partagée. Les deux indices sont
/// des indices de tuile sur douze bits.
///
/// ```
/// use ir68_3d::splice::retarget;
/// assert_eq!(retarget(0x4299,0x299,0xfc6),Some(0x4fc6));
/// assert_eq!(retarget(0x4298,0x299,0xfc6),Some(0x4298));
/// ```
pub const fn retarget(word:u16,from:u16,to:u16)->Option<u16>{
    if from>=4096 || to>=4096{return None}
    if word&4095==from {Some((word&0xf000)|to)}else{Some(word)}
}
/// Intervalle de prise de vue d'une poursuite. Les transitions entre
/// vitesses ne déplacent jamais la fin de la scène.
pub const fn pursuit(t:u16,length:u16)->u16{
    if t>=length{return 0}
    let period=if t<168{12}else if t<348{15}else{24};
    if length-t<period {length-t}else{period}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn monotonie(){
        for n in (0u16..65000).step_by(3){
            for a in 0..3{for b in 0..3{
                assert_eq!(delay(present(n,n+a),present(n+3,n+3+b)),Some(3+b-a));
            }}
            assert_eq!(present(n,n+3),n);
        }
        assert_eq!(delay(9,8),None);
        assert_eq!(delay(1,7),None);
    }
    #[test]fn bank(){
        for w in 0..=u16::MAX{
            let x=retarget(w,0x499,0xfc8).unwrap();
            assert_eq!(x>>12,w>>12);
            assert_eq!(x==w,w&4095!=0x499);
        }
        assert_eq!(retarget(0,4096,0),None);
        assert_eq!(retarget(0,1,4096),None);
    }
    #[test]fn end(){
        let mut t=0;
        while t<663{let d=pursuit(t,663);assert!(d>=3);t+=d}
        assert_eq!(t,663);
    }
}

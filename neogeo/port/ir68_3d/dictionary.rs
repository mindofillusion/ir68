//! Dictionnaire de motifs NeoGeo. Un index de six octets par entrée reste
//! séparé des plans graphiques. Les mots sont en ordre grand-boutiste.
//!
//! ```
//! use ir68_3d::dictionary::{Budget,Index,Policy};
//! let bytes = [0,0,0,15,0,0, 0,0,0,23,0,1];
//! let table = Index::read(&bytes,2).unwrap();
//! assert_eq!(table.candidate(23),Some(1));
//! assert_eq!(table.candidate(22),None);
//! assert_eq!(Budget::STANDARD.planes(),524288);
//! assert_eq!(Budget::STANDARD.index(),24576);
//! assert!(Policy::STANDARD.accept(3,8,false));
//! assert!(!Policy::STANDARD.accept(3,1,true));
//! ```

/// Budget graphique hors index. Le premier emplacement transparent est compté.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Budget(u16);
impl Budget {
    pub const STANDARD:Self=Self(4096);
    pub const fn from_kib(kib:u16)->Option<Self>{
        match kib {256=>Some(Self(2048)),512=>Some(Self::STANDARD),1024=>Some(Self(8192)),_=>None}
    }
    pub const fn slots(self)->usize{self.0 as usize}
    pub const fn planes(self)->usize{self.slots()*128}
    pub const fn index(self)->usize{self.slots()*6}
}

/// Limite locale de composition. Le planificateur vidéo doit encore vérifier
/// les limites cumulées de toutes les colonnes sur chaque ligne.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Policy {pub layers:u8,pub errors:u16}
impl Policy {
    pub const STANDARD:Self=Self{layers:4,errors:8};
    /// Refuser toute altération protégée, même quand le coût semble faible.
    pub const fn accept(self,used:usize,errors:u16,protected_changed:bool)->bool{
        used<=self.layers as usize && errors<=self.errors && !protected_changed
    }
}
/// Vérifier le format et l’ordre à la construction. Le générateur garantit
/// que chaque numéro de tuile apparaît une seule fois.
pub struct Index<'a>(&'a [u8]);
impl<'a> Index<'a>{
    pub fn read(data:&'a [u8],slots:usize)->Option<Self>{
        if slots==0||slots>8192||data.len()!=6*slots{return None;}
        let v=Self(data);
        let mut last=None;
        for i in 0..slots{
            let (key,slot)=v.entry(i)?;
            if slot as usize>=slots||last.is_some_and(|k|k>=key){return None;}
            last=Some(key);
        }
        Some(v)
    }
    fn entry(&self,i:usize)->Option<(u32,u16)>{
        let r=self.0.get(i*6..i*6+6)?;
        Some((u32::from_be_bytes([r[0],r[1],r[2],r[3]]),u16::from_be_bytes([r[4],r[5]])))
    }
    /// Une signature inconnue peut se confondre avec une clé chargée.
    /// Vérifier les plans sur l’hôte avant d'autoriser une nouvelle géométrie.
    pub fn candidate(&self,key:u32)->Option<u16>{
        let (mut lo,mut hi)=(0,self.0.len()/6);
        while lo<hi{
            let mid=(lo+hi)/2;
            let (v,i)=self.entry(mid)?;
            if v==key{return Some(i);}
            if v<key{lo=mid+1;}else{hi=mid;}
        }
        None
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn limits(){
        assert_eq!(Budget::from_kib(257),None);
        assert_eq!(Budget::from_kib(1024).unwrap().index(),49152);
        assert!(!Policy::STANDARD.accept(5,0,false));
        assert!(!Policy::STANDARD.accept(4,9,false));
    }
    #[test]fn malformed(){
        assert!(Index::read(&[0;12],2).is_none());
        assert!(Index::read(&[0,0,0,1,0,1],1).is_none());
        assert!(Index::read(&[1;5],1).is_none());
        assert!(Index::read(&[],0).is_none());
    }
}

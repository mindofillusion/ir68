//! Sélection de poses étalonnées sans division et sans recherche linéaire.
//!
//! Chaque profondeur positive possède quatre positions XY fournies par
//! [Plane]. Le constructeur choisit trois bits consécutifs de Z donnant
//! une case distincte à chaque profondeur. La comparaison de Z en entier
//! reste obligatoire, même lorsque la case candidate est occupée.
//!
//! ```
//! use ir68_3d::{edges::Plane,pose_index::{Planes,Path}};
//! const A:Plane=Plane::new(100,[40,-40],[12,-13]);
//! const B:Plane=Plane::new(200,[80,-80],[25,-25]);
//! const P:Planes=Planes::new([A,B],100).unwrap();
//! assert_eq!(P.lookup(200,3),Some(Plane::pack(-80,-25)));
//! assert_eq!(P.lookup(201,3),None);
//! assert_eq!(P.path(200,3,Plane::pack(-80,-25),false),Some(Path::DirectHigh));
//! assert_eq!(P.path(100,0,Plane::pack(40,12),false),Some(Path::Capture));
//! ```
//!
//! Seuls les plans dont l'étalonnage respecte les mêmes fenêtres de
//! simplification peuvent partager ce profil. Au-delà de la dernière
//! profondeur de capture, la voie directe doit accepter les tracés hauts.
//! Les autres paramètres du modèle et de la caméra restent à contrôler.
use crate::edges::Plane;

/// Décision de premier plan. Une voie directe ne garantit pas à elle seule
/// que l'image du niveau réduit est identique.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Path {
    /// Capturer le premier plan pour tester les objets situés derrière.
    Capture,
    /// Émettre en ordre de dessin et préserver tous les détails.
    DirectHigh,
    /// Émettre en ordre de dessin avec un premier plan simplifiable.
    DirectEquivalent,
}

/// Profil de 172 octets à placer dans une seule statique publique
/// `IR68_PLANES` de la section `.ir68.planes`.
#[repr(C)]
pub struct Planes {
    version:u16, shift:u16, count:u16, check:u16, last:u32,
    keys:[u32;8], positions:[u32;32],
}
impl Planes {
    /// Accepte de un à huit plans. Renvoyer None si aucun décalage entre
    /// 0 et 29 ne sépare tous les Z. Dans ce cas séparer les familles de
    /// poses ou continuer à employer le chemin général.
    pub const fn new<const N:usize>(planes:[Plane;N],last:u32)->Option<Self> {
        if N==0 || N>8 {return None;}
        let mut shift=0u16;
        while shift<=29 {
            let mut used=0u16;
            let mut keys=[planes[0].z;8];
            let mut positions=[0u32;32];
            let mut i=0;
            while i<N {
                let p=planes[i];
                let k=((p.z>>shift)&7)as usize;
                if p.z==0 || used&(1<<k)!=0 {break;}
                used|=1<<k;
                keys[k]=p.z;
                let mut j=0;
                while j<4 {
                    positions[k*4+j]=p.positions()[j];
                    j+=1;
                }
                i+=1;
            }
            if i==N {
                let mut sum=shift as u32+N as u32;
                let mut j=0;
                while j<41 {
                    let v=if j==0 {last} else if j<=8 {keys[j-1]} else {positions[j-9]};
                    let mut b=0;
                    while b<4 {
                        sum+=(j*4+b+1)as u32*((v>>(24-8*b))&255);
                        b+=1;
                    }
                    j+=1;
                }
                return Some(Self{version:0x7801,shift,count:N as u16,check:sum as u16,last,keys,positions});
            }
            shift+=1;
        }
        None
    }
    /// Décalage calculé à la compilation. Le conserver constant sur cible.
    pub const fn shift(&self)->u16 {self.shift}
    /// Dernier Z susceptible de nécessiter une capture.
    pub const fn last(&self)->u32 {self.last}
    /// Accès brut pour le code cible. Les cases vides reprennent la première
    /// clé, dont la case calculée est nécessairement différente.
    pub const fn keys(&self)->&[u32;8] {&self.keys}
    /// Quatre coordonnées empaquetées par case, à lire après validation du Z.
    pub const fn positions(&self)->&[u32;32] {&self.positions}
    /// Lire le couple XY signé ou refuser une profondeur ou un angle inconnu.
    pub const fn lookup(&self,z:u32,angle:u32)->Option<u32> {
        let k=((z>>self.shift)&7)as usize;
        if self.keys[k]!=z || angle>255 {return None;}
        Some(self.positions[k*4+(angle&3)as usize])
    }
    /// Vérifier les coordonnées avant d'utiliser la fenêtre angulaire
    /// `equivalent`. Elle doit être certifiée sur tous les plans.
    pub const fn path(&self,z:u32,angle:u32,xy:u32,equivalent:bool)->Option<Path> {
        if let Some(expected)=self.lookup(z,angle) {
            if xy!=expected {return None;}
            Some(if equivalent {Path::DirectEquivalent}
                 else if z>self.last {Path::DirectHigh} else {Path::Capture})
        } else {None}
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const fn p(z:u32)->Plane {Plane::new(z,[1,-1],[2,-2])}
    #[test]
    fn collisions() {
        assert!(Planes::new([],0).is_none());
        assert!(Planes::new([p(4),p(4)],0).is_none());
        assert!(Planes::new([p(1),p(2),p(1025),p(1026)],0).is_none());
        assert!(Planes::new([p(1);9],0).is_none());
        let index=Planes::new([p(1),p(0x80000001)],1).unwrap();
        assert_eq!(index.shift(),29);
        assert_eq!(index.lookup(0x80000001,255),Some(Plane::pack(-1,-2)));
        assert_eq!(index.lookup(1,256),None);
    }
    #[test]
    fn all_keys() {
        let map=Planes::new([p(1050),p(1100),p(1150),p(1175),p(1250),p(1500)],1150).unwrap();
        assert_eq!(map.shift(),5);
        assert_eq!(core::mem::size_of::<Planes>(),172);
        for z in 0..=65535 {
            assert_eq!(map.lookup(z,1).is_some(),[1050,1100,1150,1175,1250,1500].contains(&z));
        }
        assert_eq!(map.path(1150,0,Plane::pack(1,2),false),Some(Path::Capture));
        assert_eq!(map.path(1150,0,Plane::pack(1,2),true),Some(Path::DirectEquivalent));
        assert_eq!(map.path(1175,0,Plane::pack(1,2),false),Some(Path::DirectHigh));
        assert_eq!(map.path(1175,0,Plane::pack(1,3),true),None);
        assert_eq!(map.path(1175+65536,0,Plane::pack(1,2),true),None);
    }
    #[test]
    fn full_index() {
        let t=Planes::new([p(1),p(2),p(3),p(4),p(5),p(6),p(7),p(8)],0).unwrap();
        for j in 0..256 {
            for z in 1..=8 {assert_eq!(t.lookup(z,j),p(z).xy(j));}
        }
        assert_eq!(t.lookup(0,0),None);
    }
}

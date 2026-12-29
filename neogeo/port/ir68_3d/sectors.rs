//! Enveloppes angulaires conservatrices pour la vue 320 × 168.
//!
//! Chaque objet possède 32 secteurs de huit angles. Pour les objets à
//! deux niveaux de détail, 16 secteurs de seize angles supplémentaires
//! décrivent la zone de différence entre les deux rendus. Les angles
//! sont des entiers locaux de 0 à 255. L'origine de l'objet, son échelle,
//! les autres rotations, la caméra et la palette doivent correspondre à
//! l'étalonnage.
//!
//! ```
//! use ir68_3d::{depth::{Span, Draw},sectors::{Table,pack,choose}};
//! let full=Span::new(100,115).unwrap();
//! let smaller=Span::new(102,114).unwrap();
//! assert_eq!(pack(full,smaller),Some(0x21));
//! let mut rows=[0x21;48];
//! rows[32..].fill(0x75);
//! let table=Table::new(1,1,rows);
//! let panel=Span::new(107,110).unwrap();
//! // Seuls les pixels 107 à 109 diffèrent. Le panneau les recouvre.
//! assert_eq!(choose(panel,full,&table,0,Some(0),16),Draw::Equivalent);
//! assert_eq!(choose(panel,full,&table,0,None,16),Draw::High);
//! assert_eq!(choose(smaller,full,&table,0,None,16),Draw::Hidden);
//! ```
//!
//! La zone des différences doit englober tout pixel dont la couleur **ou
//! la présence** change. Les deux rendus doivent rester dans l'enveloppe
//! de l'objet. Ne supprimer que le dessin. Les mises à jour du modèle,
//! du son et des collisions restent indépendantes.
use crate::depth::{Draw,Span};

/// Réserver cet octet aux secteurs de différences toujours vides.
pub const EMPTY:u8=255;

/// Encoder deux retraits de quatre bits. Une saturation élargit la zone
/// et préserve donc la prudence du test. Le code 255 reste réservé.
pub const fn pack(global:Span,local:Span)->Option<u8> {
    if !global.covers(local) {return None;}
    let (a,b)=global.edges();
    let (x,y)=local.edges();
    let l=if x-a>15 {15} else {x-a};
    let r=if b-y>15 {15} else {b-y};
    let value=(l*16+r) as u8;
    Some(if value==EMPTY {254} else {value})
}

/// Restituer la zone conservatrice. Un code vide ou une combinaison
/// invalide ne doit jamais provoquer l'élimination d'un objet.
pub const fn unpack(global:Span,code:u8)->Option<Span> {
    let (a,b)=global.edges();
    let right=(code&15) as u32;
    if code==EMPTY || right>=b {return None;}
    Span::new(a+(code>>4) as u32,b-right)
}

/// Bloc en lecture seule, en-tête de huit octets puis N octets de données.
/// Une seule instance dans la section ELF. Le lieur vérifie la table, les
/// relocalisations vers ses données et sa présence dans la P1 finale.
///
/// ```
/// use ir68_3d::sectors::Table;
/// #[used]
/// #[no_mangle]
/// #[link_section = ".ir68.sectors"]
/// pub static IR68_TABLE:Table<32>=Table::new(1,0,[0;32]);
/// assert_eq!(IR68_TABLE.object(0,255),Some(0));
/// ```
#[repr(C)]
pub struct Table<const N:usize> {
    version:u16,objects:u16,differences:u16,check:u16,data:[u8;N],
}
impl<const N:usize> Table<N> {
    /// Ranger d'abord les lignes de 32 octets par objet, puis les lignes
    /// de 16 octets par paire de niveaux. Les indices sont indépendants.
    /// Les contraintes sont vérifiées à la compilation pour une statique.
    pub const fn new(objects:u16,differences:u16,data:[u8;N])->Self {
        assert!(objects>0 && differences<=objects);
        assert!(N==objects as usize*32+differences as usize*16);
        let mut i=0;
        let mut check=0u16;
        while i<N {
            assert!(i>=objects as usize*32 || data[i]!=EMPTY);
            check=check.wrapping_add(((i+1) as u16).wrapping_mul(data[i] as u16));
            i+=1;
        }
        Self{version:0x7401,objects,differences,check,data}
    }
    /// Associer les angles opposés dans chaque case de différence.
    /// La case i couvre les angles 8i à 8i+7 et leurs opposés à +128.
    /// Préparer l'union des deux zones avant de les encoder. Si l'une est
    /// vide, la case profite de la précision de huit angles sans surcoût ROM.
    ///
    /// ```
    /// use ir68_3d::sectors::Table;
    /// let mut data=[0;48];
    /// data[33]=0x23;
    /// let t=Table::folded(1,1,data);
    /// assert_eq!(t.difference(0,8),Some(0x23));
    /// assert_eq!(t.difference(0,136),Some(0x23));
    /// assert_eq!(t.difference(0,16),Some(0));
    /// ```
    pub const fn folded(objects:u16,differences:u16,data:[u8;N])->Self {
        let mut t=Self::new(objects,differences,data);
        t.version=0x7602;
        t.check^=0x7602;
        t
    }
    /// Dimensions des lignes d'objets et des différences à angles opposés.
    /// Les profils à seize angles contigus renvoient None.
    pub const fn folded_shape(&self)->Option<(u16,u16)> {
        if self.version==0x7602 {Some((self.objects,self.differences))} else {None}
    }
    /// Accès contrôlé aux données dans l'ordre de la ROM.
    pub const fn bytes(&self)->&[u8;N] {&self.data}

    /// Secteur de huit angles, sans bouclage implicite.
    #[inline(always)]
    pub const fn object(&self,row:u16,angle:u32)->Option<u8> {
        if row>=self.objects || angle>255 {return None;}
        Some(self.data[row as usize*32+(angle>>3) as usize])
    }

    /// Secteur de seize angles consécutifs ou deux secteurs opposés de huit angles. Seul `Some(EMPTY)` certifie une zone vide.
    #[inline(always)]
    pub const fn difference(&self,row:u16,angle:u32)->Option<u8> {
        if row>=self.differences || angle>255 {return None;}
        let i=if self.version==0x7602 {(angle&127)>>3} else {angle>>4};
        Some(self.data[self.objects as usize*32+row as usize*16+i as usize])
    }
}

/// Sélection de référence. Si l'objet n'est que partiellement couvert,
/// tenter le niveau simplifié lorsque toutes les différences sont masquées.
/// Passer `None` si la paire de niveaux n'est pas certifiée.
#[inline(always)]
pub fn choose<const N:usize>(front:Span,global:Span,table:&Table<N>,row:u16,
                             pair:Option<u16>,angle:u32)->Draw {
    let Some(code)=table.object(row,angle) else {return Draw::High;};
    let Some(zone)=unpack(global,code) else {return Draw::High;};
    if front.covers(zone) {return Draw::Hidden;}
    if let Some(i)=pair {
        if let Some(code)=table.difference(i,angle) {
            if code==EMPTY {return Draw::Equivalent;}
            if let Some(area)=unpack(global,code) {
                if front.covers(area) {return Draw::Equivalent;}
            }
        }
    }
    Draw::High
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn saturate() {
        let span=Span::new(0,320).unwrap();
        for left in 0..320 {
            for right in left+1..=320 {
                let v=Span::new(left,right).unwrap();
                let c=pack(span,v).unwrap();
                assert_ne!(c,EMPTY);
                let out=unpack(span,c).unwrap();
                assert!(out.covers(v) && span.covers(out));
            }
        }
        assert!(pack(Span::new(0,1).unwrap(),span).is_none());
        assert_eq!(unpack(span,EMPTY),None);
    }
    #[test]
    fn ranges() {
        let mut data=[0;96];
        for i in 0..96 {data[i]=i as u8;}
        let table=Table::new(2,2,data);
        assert_eq!(core::mem::size_of_val(&table),104);
        for a in 0..256 {
            assert_eq!(table.object(1,a),Some(32+(a>>3)as u8));
            assert_eq!(table.difference(1,a),Some(80+(a>>4)as u8));
        }
        assert_eq!(table.object(0,256),None);
        assert_eq!(table.difference(0,u32::MAX),None);
        assert_eq!(table.object(2,0),None);
        assert_eq!(table.difference(2,0),None);
    }
    #[test]
    fn fail_closed() {
        let full=Span::new(12,24).unwrap();
        let other=Span::new(0,2).unwrap();
        let mut data=[0;48];
        data[32]=EMPTY;
        data[33]=0xee;
        data[30]=0xce;
        let tab=Table::new(1,1,data);
        assert_eq!(choose(full,full,&tab,0,None,240),Draw::High);
        assert_eq!(choose(other,full,&tab,0,Some(0),16),Draw::High);
        assert_eq!(choose(other,full,&tab,0,Some(0),15),Draw::Equivalent);
        assert_eq!(choose(full,full,&tab,0,Some(0),256),Draw::High);
    }
    #[test]
    #[should_panic]
    fn invalid_length() {Table::new(1,1,[0;32]);}
    #[test]
    #[should_panic]
    fn invalid_empty() {Table::new(1,0,[EMPTY;32]);}
}


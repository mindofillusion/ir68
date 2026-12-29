//! Détection d'une surface opaque finale recouvrant tous les dessins précédents.
//!
//! Cette voie s'applique à la liste **entière** de la vue. La couleur 0
//! représente le fond opaque (entrée 4 de la palette). Aucune transparence,
//! ombre ni opération de mélange ne doit subsister dans les segments.
//! Les 168 derniers segments ont la même couleur, la même abscisse et la
//! même largeur positive, dans l'ordre des lignes 167 à 0.
//!
//! ```
//! use ir68_3d::cover::{Atlas, Segment, recognize};
//! use ir68_3d::stream::Profile;
//! let mut list = vec![Segment::new(1,51,2,91).unwrap()];
//! for y in (0..168).rev() { list.push(Segment::new(2,40,80,y).unwrap()); }
//! let rect = recognize(&list, Profile::new(256,2)).unwrap();
//! assert_eq!(rect.columns(),55);
//! assert_eq!(rect.hidden(),1);
//! assert_eq!(rect.tile(Atlas::at(512),0),Some([606,62465,5120]));
//! list[0] = Segment::new(1,39,2,91).unwrap();
//! assert!(recognize(&list, Profile::new(256,2)).is_none());
//! ```
use crate::stream::Profile;
use crate::detail::{fit_detail,DetailLevel};

/// Déclaration optionnelle à placer dans la section ELF `.ir68.cover`.
/// La banque C1 doit contenir 128 tuiles libres consécutives à cet endroit.
/// Le constructeur les remplit et vérifie leur présence dans la cartouche.
///
/// ```
/// use ir68_3d::cover::Atlas;
/// #[used]
/// #[link_section = ".ir68.cover"]
/// static COVER: Atlas = Atlas::at(512);
/// ```
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Atlas { version:u16, first:u16 }
impl Atlas {
    /// La C1 du kit contient 8 192 tuiles. Préserver la tuile 0.
    pub const fn at(first:u16) -> Self {
        assert!(first>0 && first<=8192-128);
        Self { version:0x6901, first }
    }
    /// Activer la commande 0x7002. L'éditeur de liens valide également
    /// les tuiles ordinaires 1 à 64 et 227 à 290 de C1.
    pub const fn partial(first:u16)->Self {
        assert!(first>=291 && first<=8064);
        Self {version:0x7001,first}
    }
    /// Activer la capture encadrée en mode superviseur. Cette option
    /// réserve USP au producteur. Voir [crate::capture] avant utilisation.
    pub const fn supervisor(first:u16)->Self {
        assert!(first>=291 && first<=8064);
        Self {version:0x7101,first}
    }
    /// Un sprite par bande verticale de 16 pixels, écrit depuis la RAM.
    /// Autorise la commande stricte [crate::stacked::Panel::descriptor].
    pub const fn stacked(first:u16)->Self {
        assert!(first>=291 && first<=8064);
        Self {version:0x7201,first}
    }
    /// Empiler les tuiles après la capture en mode superviseur.
    /// Respecter les contraintes de [crate::capture] sur le registre USP.
    pub const fn stacked_supervisor(first:u16)->Self {
        assert!(first>=291 && first<=8064);
        Self {version:0x7202,first}
    }
    /// Superposer un premier plan capturé à un fond produit en direct.
    /// Capacité de 1 à 76 sprites. Voir [crate::depth].
    pub const fn layered(first:u16)->Self {
        assert!(first>=291 && first<=8064);
        Self {version:0x7301,first}
    }
    pub const fn stacks(self)->bool {self.version==0x7201 || self.version==0x7202 || self.version==0x7301}
    pub const fn uses_usp(self)->bool {self.version==0x7101 || self.version==0x7202 || self.version==0x7301}
    pub const fn allows_partial(self)->bool {self.version==0x7001 || self.uses_usp() || self.stacks()}
    pub const fn first(self)->u16 {self.first}

    /// Régénérer les 16 Kio de l'atlas sur la machine de développement.
    #[cfg(not(target_arch="m68k"))]
    pub fn bytes(self)->std::vec::Vec<u8> {
        let mut data=std::vec::Vec::with_capacity(16384);
        for color in [4,1,2,3] {
            for width in 1..=16 {
                for height in [16,8] {
                    let mut pixels=[0;256];
                    for y in 0..height {pixels[y*16..y*16+width].fill(color);}
                    data.extend(crate::tiles::sprite(&pixels).unwrap());
                }
            }
        }
        data
    }
}

/// Quatre mots dans l'ordre natif MC68000. Largeur double et ordonnée
/// encodée comme une adresse de ligne pour éviter les conversions à la capture.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Segment([u16;4]);

impl Segment {
    /// Une largeur nulle couvre un pixel mais ne peut pas définir le rectangle.
    #[inline(always)]
    pub const fn new(color:u16,x:u16,width:u16,y:u16)->Option<Self> {
        if color>3 || x>=320 || width>320-x || y>=168 { return None; }
        Some(Self([color,x,2*width,0x2000+40*y]))
    }
    pub const fn words(self)->[u16;4] {self.0}

    /// Relire un enregistrement brut. Refuser les demi-largeurs et les
    /// adresses qui ne correspondent pas à un début de ligne.
    pub const fn decode([c,x,d,y]:[u16;4])->Option<Self> {
        if d&1!=0 || y<0x2000 || (y-0x2000)%40!=0 {return None;}
        Self::new(c,x,d/2,(y-0x2000)/40)
    }
}

/// Rectangle unique couvrant la hauteur de la vue. Construit à partir de lignes vérifiées ou d’un panneau explicite.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rectangle {color:u16,x:u16,width:u16,hidden:u16}
impl Rectangle {
    pub(crate) fn panel([color,x,d,_]:[u16;4])->Self {
        Self{color,x,width:d/2,hidden:0}
    }
    /// Nombre de segments antérieurs intégralement cachés.
    pub const fn hidden(self)->u16 {self.hidden}
    /// Nombre de sprites dans la liste. Une colonne horizontale demande
    /// dix tuiles hautes de 16 puis une dernière de 8 pixels opaques.
    pub const fn columns(self)->u16 {((self.width+15)/16)*11}
    /// Pic, ciel de vingt sprites inclus, hors autres couches éventuelles.
    pub const fn peak(self)->u16 {20+(self.width+15)/16}
    /// Triplet SCB1, SCB3, SCB4 d'une entrée dans l'ordre de publication.
    pub fn tile(self, atlas:Atlas, index:u16)->Option<[u16;3]> {
        if index>=self.columns() {return None;}
        let dx=index/11*16;
        let y=index%11*16;
        let w=(self.width-dx).min(16);
        let id=atlas.first()+self.color*32+(w-1)*2+if y==160 {1} else {0};
        Some([id,((488-y)<<7)|1,(self.x+dx)<<7])
    }
}

/// Vérifier la couverture avant d'effacer le moindre segment. La hauteur
/// entière est indispensable. Aucun dessin ultérieur ne doit être ajouté.
pub fn recognize(list:&[Segment], video:Profile)->Option<Rectangle> {
    if list.len()<168 || list.len()>256 {return None;}
    let (front,last)=list.split_at(list.len()-168);
    let [color,x,d,_]=last[167].0;
    if d==0 {return None;}
    let r=Rectangle{color,x,width:d/2,hidden:front.len() as u16};
    if r.columns()>video.capacity() {return None;}
    for (y,s) in last.iter().rev().enumerate() {
        if s.0!=[color,x,d,0x2000+40*y as u16] {return None;}
    }
    for s in front {
        let [_,left,width,_]=s.0;
        if left<x || left+(width/2).max(1)>x+r.width {return None;}
    }
    Some(r)
}

/// Les deux variantes ordinaires restent soumises au contrôle par ligne.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Plan { Covered(Rectangle), Ordinary(DetailLevel), Defer }

/// Réserver la vue à un seul producteur. Donner les bornes du dessin
/// ordinaire aux deux niveaux. Utiliser u32::MAX pour interdire un niveau.
/// La solution exacte passe avant toute réduction de détail.
///
/// ```
/// use ir68_3d::{stream::Profile, cover::{plan,Plan}, detail::DetailLevel};
/// let video=Profile::new(256,2);
/// assert_eq!(plan(video,&[],500,16),Plan::Ordinary(DetailLevel::Reduced));
/// assert_eq!(plan(video,&[],500,u32::MAX),Plan::Defer);
/// ```
pub fn plan(video:Profile, list:&[Segment], high:u32, reduced:u32)->Plan {
    if let Some(rect)=recognize(list,video) {return Plan::Covered(rect);}
    match fit_detail(video,0,high,reduced,false) {
        Some(level)=>Plan::Ordinary(level),
        None=>Plan::Defer,
    }
}

/// Tampon de 256 segments. Chaque entrée occupe huit octets.
pub const BUFFER:usize=0x109800;
/// Adresse de fin exclusive, à écrire avant la demande.
pub const END:usize=0x1097f8;
/// Mot de commande. Zéro choisit la voie ordinaire, 0x6901 la couverture.
/// 0x6902 autorise le tracé ordinaire si la couverture échoue. Le sélecteur consomme la commande.
pub const COMMAND:usize=0x1097fc;

/// Demander le compactage. Si la preuve échoue, dessiner les segments
/// originaux dans le même ordre, avec les limites habituelles du profil.
/// Un dépassement refuse la liste complète. Le tampon courant reste privé.
/// Utiliser cette voie avec les tuiles ordinaires 1 à 64 et 227 à 290.
///
/// # Safety
/// Respecter les mêmes réservations que pour la commande 0x6901.
/// Fournir au plus 256 enregistrements à partir de [BUFFER].
#[cfg(target_arch="m68k")]
#[inline(always)]
pub unsafe fn request_exact(count:u32) {
    use core::ptr::write_volatile;
    if count<=256 {
        write_volatile(END as *mut u32,BUFFER as u32+count*8);
        write_volatile(COMMAND as *mut u16,0x6902);
    } else {write_volatile(COMMAND as *mut u16,0xffff);}
}

/// Publier la demande au retour de `ir68_frame` avec un profil [Atlas].
/// Une taille invalide déclenche un refus avant lecture du tampon.
///
/// # Safety
/// Réserver $1097F8 à $109FFF au producteur. Les entrées doivent être
/// initialisées, alignées et stables jusqu'au retour du sélecteur.
/// Ne pas appeler sur l'hôte.
#[cfg(target_arch="m68k")]
#[inline(always)]
pub unsafe fn request(count:u32) {
    use core::ptr::write_volatile;
    if count>=168 && count<=256 {
        write_volatile(END as *mut u32,BUFFER as u32+count*8);
        write_volatile(COMMAND as *mut u16,0x6901);
    } else {write_volatile(COMMAND as *mut u16,0xffff);}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn encoding() {
        assert_eq!(core::mem::size_of::<Segment>(),8);
        assert_eq!(Atlas::at(8064).bytes().len(),16384);
        for y in 0..168 {
            let item=Segment::new(3,319,1,y).unwrap();
            assert_eq!(Segment::decode(item.words()),Some(item));
            for offset in 1..40 {
                assert!(Segment::decode([3,319,2,0x2000+40*y+offset]).is_none());
            }
        }
        for bad in [[4,0,0,8192],[0,320,0,8192],[0,319,4,8192],[0,0,1,8192],[0,0,2,14912]] {
            assert!(Segment::decode(bad).is_none());
        }
    }
    #[test]
    fn geometry() {
        let video=Profile::new(256,2);
        for width in 1..=320 {
            let mut list=std::vec![Segment::new(0,319,0,100).unwrap();88];
            for y in (0..168).rev() {list.push(Segment::new(2,320-width,width,y).unwrap());}
            let rect=recognize(&list,video).unwrap();
            assert_eq!(rect.hidden(),88);
            assert_eq!(rect.peak(),20+(width+15)/16);
            assert_eq!(rect.tile(Atlas::at(512),rect.columns()),None);
            assert!(recognize(&list,Profile::new(rect.columns()-1,1)).is_none());
            list[88]=list[89];
            assert_eq!(plan(video,&list,257,u32::MAX), Plan::Defer);
        }
    }
}
/// Utiliser directement la liste SCB si sa borne tient à la fois dans le
/// profil et dans les 76 places disponibles sur une seule ligne.
/// Fournir une borne vérifiée pour tous les angles de la séquence visée.
/// Une borne inconnue vaut u32::MAX et force le chemin avec capture.
///
/// ```
/// use ir68_3d::{cover::direct,stream::Profile};
/// const VIEW:Profile=Profile::new(256,2);
/// assert!(direct(VIEW,76));
/// assert!(!direct(VIEW,77));
/// assert!(!direct(VIEW,u32::MAX));
/// ```
#[inline(always)]
pub const fn direct(video:Profile,upper:u32)->bool {
    upper<=76 && upper<=video.capacity() as u32
}

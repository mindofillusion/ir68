//! Réserver des colonnes de sprites avant les écritures SCB.
//!
//! ```
//! use ir68_3d::clipping::{Clip, Object, Role};
//! use ir68_3d::bands::{Band, plan};
//! let o = |role,z| Object::new(role,z,8,true);
//! let scene = [
//!     Band::new(o(Role::Important, 1),0,14,20).unwrap(),
//!     Band::new(o(Role::Scenery, 200),80,1,76).unwrap(),
//!     Band::new(o(Role::Ship, 12000),72,2,3).unwrap(),
//!     Band::new(o(Role::Shot, 13000),80,1,1).unwrap(),
//! ];
//! let mut draw = [false;4];
//! let stats = plan(&Clip::manual(500), &scene, &mut draw).unwrap();
//! assert_eq!(draw,[true,false,true,true]);
//! assert_eq!((stats.columns, stats.peak), (24,24));
//! ```
//!
//! Un groupe est indivisible. Subdiviser un décor en objets indépendants pour
//! pouvoir en retirer une partie. Préparer la liste complète avant la VBlank.
//! Ne publier le masque que si le plan aboutit. Garder l'ordre graphique
//! initial lorsque les réservations sont terminées.
use crate::clipping::{Clip,Object};

/// Fenêtre de 320 × 224 centrée dans la sortie du contrôleur.
pub const HEIGHT: usize = 224;
pub const PER_LINE: u16 = 96;
pub const COLUMNS: u16 = 381;

/// Toutes les colonnes d'un groupe ont la même origine et la même hauteur.
/// Pour plusieurs origines, fournir une enveloppe verticale conservatrice.
#[derive(Clone,Copy)]
pub struct Band {
    object: Object,
    top: u8,
    end: u8,
    width: u16,
}

impl Band {
    /// Y est relatif à la fenêtre de 224 lignes. Hauteur de 1 à 16 tuiles
    /// de 16 lignes. Les lignes transparentes et les colonnes décalées en
    /// X consomment aussi de la capacité. Supprimer en amont les groupes
    /// entièrement hors champ. Les modes répétés et enroulés sont exclus.
    pub fn new(object:Object,y:i16,tiles:u8,width:u16)->Option<Self> {
        if tiles==0 || tiles>16 || width==0 || width>COLUMNS {return None;}
        let end=y as i32+16*tiles as i32;
        if y>=HEIGHT as i16 || end<=0{return None;}
        Some(Self{object,top:y.max(0)as u8,end:end.min(HEIGHT as i32)as u8,width})
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Capacity {
    /// Numéro d'objet dans le tableau et nombre total demandé.
    Columns{index:usize, required:u16},
    /// Première ligne saturée de l'objet, pendant la réservation prioritaire.
    Line{index:usize, y:u8, required:u16},
}

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Usage {
    pub columns: u16,
    pub peak: u16,
    pub clipped: usize,
    pub omitted: usize,
}

/// Garantit que chaque groupe protégé retenu par le test de champ a ses
/// colonnes sur toute sa hauteur. En cas d'échec, la sortie reste intacte.
/// Coût de travail de 224 octets de compteurs et N booléens temporaires,
/// en plus des entrées, de la sortie et des variables de contrôle.
pub fn plan<const N:usize>(clip:&Clip,scene:&[Band;N],draw:&mut [bool;N])->Result<Usage,Capacity>{
    let mut next=[false;N];
    let mut rows=[0u8;HEIGHT];
    let mut usage=Usage{columns:0,peak:0,clipped:0,omitted:0};
    for first in [true,false] {
        'object: for (index,b) in scene.iter().enumerate() {
            if b.object.protected()!=first {continue;}
            if !clip.keep(b.object) {usage.clipped+=1;continue;}
            let required=usage.columns+b.width;
            if required>COLUMNS {
                if first {return Err(Capacity::Columns{index,required});}
                usage.omitted+=1;
                continue;
            }
            let range=b.top as usize..b.end as usize;
            for y in range.clone() {
                let required=rows[y]as u16+b.width;
                if required>PER_LINE {
                    if first {return Err(Capacity::Line{index,y:y as u8,required});}
                    usage.omitted+=1;
                    continue 'object;
                }
            }
            usage.columns=required;
            next[index]=true;
            for y in range {
                rows[y]+=b.width as u8;
                usage.peak=usage.peak.max(rows[y]as u16);
            }
        }
    }
    *draw=next;
    Ok(usage)
}


/// Disposition fixe utilisée par le générateur MC68000. Un enregistrement
/// contient l'indice de l'objet, la première ligne, le nombre de lignes
/// moins un, et la largeur. Les groupes prioritaires forment un préfixe.
/// Recalculer dès qu'une hauteur, position Y, largeur ou priorité change.
pub struct Layout<const N:usize> {
    pub records:[[u16;4];N],
    pub protected:u16,
    pub counters:u16,
}
impl<const N:usize> Layout<N> {
    /// Compacter les intervalles en ne conservant que leurs frontières.
    /// Les objets entre deux frontières consécutives sont toujours les mêmes.
    /// La distance et le champ peuvent changer à chaque appel.
    pub fn build(scene:&[Band;N],compact:bool)->Option<Self>{
        if N==0 || N>COLUMNS as usize {return None;}
        let mut cuts=[!compact;HEIGHT+1];
        cuts[0]=true;
        for b in scene { cuts[b.top as usize]=true;cuts[b.end as usize]=true; }
        let mut offsets=[0u16;HEIGHT+1];
        for y in 1..=HEIGHT {offsets[y]=offsets[y-1]+cuts[y-1]as u16;}
        let mut records=[[0u16;4];N];
        let (mut pos,mut protected)=(0,0);
        for first in [true,false] {
            for (i,b) in scene.iter().enumerate(){
                if first!=b.object.protected(){continue;}
                let start=offsets[b.top as usize];
                let end=offsets[b.end as usize];
                records[pos]=[i as u16,start,end-start-1,b.width];
                pos+=1;
            }
            if first {protected=pos as u16;}
        }
        Some(Self{records,protected,counters:offsets[HEIGHT]})
    }
    /// Masque des volumes encore candidats, dans l'ordre des objets.
    pub fn visible(clip:&Clip,scene:&[Band;N])->[u8;N] {
        core::array::from_fn(|i|clip.keep(scene[i].object) as u8)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipping::Role;
    fn band(role:Role,y:i16,width:u16)->Band {
        Band::new(Object::new(role,300,0,true),y,1,width).unwrap()
    }
    #[test]
    fn compact_rows(){
        let scene=[band(Role::Scenery,16,16),band(Role::Ship,0,96),band(Role::Shot,16,2)];
        let layout=Layout::build(&scene,true).unwrap();
        assert_eq!((layout.counters,layout.protected),(3,2));
        assert_eq!(layout.records,[[1,0,0,96],[2,1,0,2],[0,1,0,16]]);
        assert_eq!(Layout::visible(&Clip::manual(10),&scene),[0,1,1]);
        assert!(Layout::build(&[],true).is_none());
    }
    #[test]
    fn exact_boundaries(){
        let mut d=[false;3];
        let s=[band(Role::Scenery,0,96),band(Role::Shot,16,96),band(Role::Ship,15,1)];
        let r=plan(&Clip::off(),&s,&mut d);
        assert_eq!(r,Err(Capacity::Line{index:2,y:16,required:97}));
        assert_eq!(d,[false;3]);
        let s=[band(Role::Scenery,0,96),band(Role::Shot,16,96),band(Role::Scenery,1,1)];
        let r=plan(&Clip::off(),&s,&mut d).unwrap();
        assert_eq!(d,[true,true,false]);
        assert_eq!((r.columns,r.peak,r.omitted),(192,96,1));
    }
    #[test]
    fn all_or_nothing(){
        let mut d=[true,false,true,false];
        let s=[band(Role::Ship,0,96),band(Role::Ship,16,96),
               band(Role::Shot,32,96),band(Role::Important,48,94)];
        assert_eq!(plan(&Clip::manual(2),&s,&mut d),Err(Capacity::Columns{index:3,required:382}));
        assert_eq!(d,[true,false,true,false]);
        let mut s=s;
        s[3]=band(Role::Important,48,93);
        assert_eq!(plan(&Clip::manual(2),&s,&mut d).unwrap().columns,381);
        assert_eq!(d,[true;4]);
    }
    #[test]
    fn cropped_and_clipped(){
        let o=Object::new(Role::Ship,5,0,true);
        for (y,n,w) in [(-16,1,1),(224,1,1),(0,17,1),(0,0,1),(0,1,0),(0,1,382)]{
            assert!(Band::new(o,y,n,w).is_none());
        }
        let mut d=[false;4];
        let s=[band(Role::Scenery,0,96),band(Role::Ship,-15,96),
            band(Role::Shot,223,96),band(Role::Important,1,1)];
        let r=plan(&Clip::manual(1),&s,&mut d).unwrap();
        assert_eq!((r.columns,r.clipped,r.omitted),(193,1,0));
        assert_eq!(d,[false,true,true,true]);
    }
}

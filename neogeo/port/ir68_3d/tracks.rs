//! Trajectoires indépendantes pour la caméra et les pièces d'un objet.
//! Une clé associe un instant entier à une position en seizièmes d'unité.
//! Donner les positions dans le monde, puis soustraire la caméra une seule
//! fois. Les deux extrémités d'une traînée peuvent suivre des pistes
//! différentes. La bibliothèque n'utilise ni allocation ni état de lecture.
//!
//! ```
//! use ir68_3d::tracks::{Key, sample, relative};
//! let path = [Key::new(0,0,0,1024), Key::new(8,64,0,960)];
//! let eye = [16,0,0];
//! let p = relative(sample(&path,4).unwrap(),eye);
//! assert_eq!(p,[16,0,992]);
//! ```

use crate::city::{Edge,Eye16,Fault,Strip};

/// Composantes X, Y, Z dans l'ordre de la mémoire cible.
pub type Point = [i16;3];

#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Key {
    pub tick:u16,
    pub point:Point,
}

impl Key {
    pub const fn new(tick:u16,x:i16,y:i16,z:i16)->Self {
        Self{tick,point:[x,y,z]}
    }
}

/// Contrat de la spécialisation MULS.W et DIVS.W. La durée et les
/// différences de coordonnées de chaque intervalle tiennent sur 16 bits
/// signés. La première et la dernière position sont prolongées.
pub fn valid(keys:&[Key])->bool {
    !keys.is_empty() && keys.windows(2).all(|p|{
        let dt=p[1].tick as i32-p[0].tick as i32;
        (1..=32767).contains(&dt) &&
            (0..3).all(|i|p[1].point[i].checked_sub(p[0].point[i]).is_some())
    })
}

/// Échantillonnage absolu. La division entière tronque vers zéro après
/// la multiplication. Les clés doivent être strictement croissantes.
pub fn sample(keys:&[Key],t:u16)->Option<Point> {
    if !valid(keys){return None}
    let mut a=keys[0];
    if t<=a.tick{return Some(a.point)}
    for &b in &keys[1..] {
        if t<b.tick {
            let n=(t-a.tick)as i32;
            let d=(b.tick-a.tick)as i32;
            return Some(core::array::from_fn(|i|{
                let x=a.point[i]as i32;
                (x+(b.point[i]as i32-x)*n/d)as i16
            }))
        }
        a=b;
    }
    Some(a.point)
}

/// Position relative conservée sur 32 bits pour contrôler le domaine.
pub fn relative(object:Point,camera:Point)->[i32;3] {
    core::array::from_fn(|i|object[i]as i32-camera[i]as i32)
}

/// Projette les deux arêtes depuis deux origines locales. Le résultat
/// est une bande dans le plan de projection. La dessiner avec une caméra
/// nulle. Écarter ou découper en amont toute arête devant le plan proche.
///
/// ```
/// use ir68_3d::{city::Strip,tracks::project};
/// let jet=Strip::face(-1,1,0,0,0,10);
/// let band=project(jet, [0,0,1024], [64,128,1024]).unwrap();
/// assert_eq!((band.a.lo,band.b.axis,band.b.hi),(-1,8,5));
/// ```
pub fn project(s:Strip,a:[i32;3],b:[i32;3])->Result<Strip,Fault> {
    if s.vertical>1{return Err(Fault::Domain)}
    let v=s.vertical==1;
    let edge=|e:Edge,p:[i32;3]|->Result<Edge,Fault>{
        if p.iter().any(|&i|i< -32768 || i>32767){return Err(Fault::Domain)}
        let eye=Eye16{x:-p[0],y:-p[1],z:-p[2]};
        let [axis,lo,hi]=e.project16(eye,v)?;
        let (x,y)=if v{(40,22)}else{(22,40)};
        Ok(Edge{axis:axis-x,lo:lo-y,hi:hi-y,z:64})
    };
    Ok(Strip{a:edge(s.a,a)?,b:edge(s.b,b)?,..s})
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn endpoints(){
        let a=Key::new(9,8,0,64);
        let b=Key::new(12,-2,7,32);
        let k=[a,b];
        assert_eq!(sample(&k,0),Some(a.point));
        assert_eq!(sample(&k,10),Some([5,2,54]));
        assert_eq!(sample(&k,65535),Some(b.point));
        assert_eq!(sample(&[a],13),Some(a.point));
    }
    #[test] fn domain(){
        let k=Key::new(0,-32768,0,0);
        assert!(!valid(&[]));
        assert!(!valid(&[k,k]));
        assert!(!valid(&[k,Key::new(4,0,0,0)]));
        assert!(!valid(&[k,Key::new(32768,0,0,0)]));
        assert!(project(Strip::face(0,3,0,3,0,1),[0,0,511],[0,0,512]).is_err());
    }
    #[test] fn translate(){
        let s=Strip::face(-3,4,-1,1,0,2);
        let a=relative([200,10,1400],[168,10,376]);
        let b=relative([39,22,1500],[7,22,476]);
        let p=project(s,a,b).unwrap();
        assert_eq!((p.a.lo,p.b.hi),(-1,6));
    }
}

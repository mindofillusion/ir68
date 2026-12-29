//! Sélection du code avec plafonds distincts pour le transfert vidéo et la S-ROM.
//! Le pic est le maximum des sommes par image, même si les pics CPU et vidéo
//! surviennent à des instants différents.
//!
//! ```
//! use ir68_3d::{budget::Budget,video_budget::{Flow,Limits}};
//! let plan=Flow::measure(64,0,32,&[(120,10,1),(40,80,5)]).unwrap();
//! assert_eq!(plan.cpu.peak,130);
//! let mut limits=Limits::new(Budget::new(64,0),32,80,4);
//! assert_eq!(limits.choose(&[plan]),None);
//! limits.words=5;
//! assert_eq!(limits.choose(&[plan]),Some(0));
//! ```
use crate::budget::{Budget,Cost};
#[repr(C)]
#[derive(Clone,Copy,Debug)]
pub struct Flow{
    pub cpu:Cost,
    pub graphics:u32,
    pub video:u32,
    pub words:u32,
}
impl Flow{
    /// Chaque triplet donne les cycles de préparation, de transfert et le
    /// nombre de mots de données vidéo. Les limites s'appliquent par image.
    pub fn measure(rom:u32,ram:u32,graphics:u32,frames:&[(u32,u32,u32)])->Option<Self>{
        if frames.is_empty(){return None;}
        let mut f=Self{cpu:Cost::new(0,rom,ram,0),graphics,video:0,words:0};
        for &(work,io,n) in frames {
            let time=work.checked_add(io)?;
            f.cpu.cycles=f.cpu.cycles.checked_add(time as u64)?;
            f.cpu.peak=f.cpu.peak.max(time);
            f.video=f.video.max(io);
            f.words=f.words.max(n);
        }
        Some(f)
    }
}
pub struct Limits{
    pub cpu:Budget,
    pub graphics:u32,
    pub video:u32,
    pub words:u32,
}
impl Limits {
    pub const fn new(cpu:Budget,graphics:u32,video:u32,words:u32)->Self{
        Self{cpu,graphics,video,words}
    }
    /// Mesurer les mêmes entrées et les mêmes états initiaux pour tous les candidats.
    pub fn choose(&self,candidates:&[Flow])->Option<usize>{
        candidates.iter().enumerate()
            .filter(|(_,f)|self.cpu.accepts(f.cpu) && f.graphics<=self.graphics &&
                f.video<=self.video && f.video<=f.cpu.peak && f.words<=self.words)
            .min_by_key(|(i,f)|(f.cpu.cycles,f.cpu.peak,f.cpu.rom,f.cpu.ram,f.graphics,f.video,f.words,*i))
            .map(|(i,_)|i)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn checked(){
        assert!(Flow::measure(0,0,0,&[(1,u32::MAX,0)]).is_none());
        assert!(Flow::measure(0,0,0,&[]).is_none());
        let x=Flow::measure(1,0,32,&[(10,60,8)]).unwrap();
        let y=Flow::measure(2,0,32,&[(80,5,1)]).unwrap();
        let vals=[x,y];
        let mut cap=Limits::new(Budget::new(2,0),32,60,8);
        assert_eq!(cap.choose(&vals),Some(0));
        cap.video=59;assert_eq!(cap.choose(&vals),Some(1));
        cap.graphics=31;assert_eq!(cap.choose(&vals),None);
    }
}

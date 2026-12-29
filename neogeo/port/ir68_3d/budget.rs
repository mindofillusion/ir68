//! Choix de code sous contraintes de cycles, ROM et RAM supplémentaires.
//! Les candidats doivent avoir été validés sur les mêmes entrées.
//!
//! ```
//! use ir68_3d::budget::{Cost, Budget};
//! let plans = [Cost::new(120, 0, 0, 80), Cost::new(90, 130, 2, 60)];
//! assert_eq!(Budget::new(160,0).choose(&plans),Some(0));
//! assert_eq!(Budget::new(160,2).choose(&plans),Some(1));
//! ```

/// Cycles cumulés et pic observé sur le profil. Les tailles sont en octets.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
#[repr(C)]
pub struct Cost {
    pub cycles:u64,
    pub rom:u32,
    pub ram:u32,
    pub peak:u32,
}
impl Cost {
    pub const fn new(cycles:u64,rom:u32,ram:u32,peak:u32)->Self{
        Self{cycles,rom,ram,peak}
    }
    /// Refuse les profils vides. Les opérations sont vérifiées avant écriture.
    pub fn from_samples(rom:u32,ram:u32,samples:&[u32])->Option<Self>{
        let mut c=Self::new(0,rom,ram,0);
        if samples.is_empty(){return None;}
        for &t in samples{
            c.cycles=c.cycles.checked_add(t as u64)?;
            c.peak=c.peak.max(t);
        }
        Some(c)
    }
    /// Un concurrent doit améliorer au moins un critère et ne dégrader aucun autre.
    pub fn dominates(self,other:Self)->bool{
        self!=other && self.cycles<=other.cycles && self.peak<=other.peak
            && self.rom<=other.rom && self.ram<=other.ram
    }
}
/// Les plafonds mémoire sont stricts au sens où tout dépassement exclut le
/// candidat. Les limites CPU portent seulement sur l'échantillon fourni.
#[derive(Clone,Copy,Debug)]
pub struct Budget {
    pub rom:u32,
    pub ram:u32,
    pub max_cycles:u64,
    pub max_peak:u32,
}
impl Budget {
    pub const fn new(rom:u32,ram:u32)->Self{
        Self{rom,ram,max_cycles:u64::MAX,max_peak:u32::MAX}
    }
    pub const fn accepts(self,c:Cost)->bool{
        c.rom<=self.rom && c.ram<=self.ram && c.cycles<=self.max_cycles
            && c.peak<=self.max_peak && c.peak as u64<=c.cycles
    }
    /// Minimiser la somme, le pic, la ROM, la RAM, puis l'indice.
    /// En l'absence de solution, ne jamais ignorer une limite en silence.
    pub fn choose(self,choices:&[Cost])->Option<usize>{
        choices.iter().enumerate().filter(|(_,c)|self.accepts(**c))
            .min_by_key(|(i,c)|(c.cycles,c.peak,c.rom,c.ram,*i)).map(|(i,_)|i)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn limits(){
        let a=Cost::from_samples(10,2,&[6,8]).unwrap();
        let b=Cost::new(14,12,2,7);
        let mut cap=Budget::new(12,2);
        assert_eq!(cap.choose(&[a,b]),Some(1));
        cap.max_peak=6;
        assert_eq!(cap.choose(&[a,b]),None);
        cap.max_peak=8;cap.max_cycles=13;
        assert_eq!(cap.choose(&[a,b]),None);
        cap.max_cycles=14;cap.rom=10;
        assert_eq!(cap.choose(&[a,b]),Some(0));
        cap.ram=1;
        assert_eq!(cap.choose(&[a,b]),None);
        assert_eq!(cap.choose(&[]),None);
        assert!(Cost::from_samples(0,0,&[]).is_none());
    }
    #[test]fn wide(){
        let a=Cost::from_samples(0,0,&[u32::MAX,u32::MAX]).unwrap();
        assert_eq!(a.cycles,8589934590);
        assert_eq!(Budget::new(0,0).choose(&[a,a]),Some(0));
        assert!(!a.dominates(a));
        assert!(a.dominates(Cost{rom:1,..a}));
        assert!(!Budget::new(1,1).accepts(Cost::new(1,0,0,2)));
    }
}

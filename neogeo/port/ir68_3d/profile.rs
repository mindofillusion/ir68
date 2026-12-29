//! Choix de transfert vidéo sur un profil de trames représentatives.
//! Les variantes doivent écrire la même VRAM. La mesure porte sur des
//! trames appariées, dans la même unité de cycles, initialisation exclue.
//!
//! ```
//! use ir68_3d::profile::Profile;
//! let mut p = Profile::<3>::new();
//! p.observe([100, 54, 72]).unwrap();
//! p.observe([100, 120, 110]).unwrap();
//! assert_eq!(p.choose(None),Some(1));
//! assert_eq!(p.choose(Some(110)),Some(2));
//! ```
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Profile<const N:usize> {
    totals:[u64;N],
    peaks:[u32;N],
    samples:u32,
}
impl<const N:usize> Default for Profile<N> {
    fn default()->Self { Self::new() }
}
impl<const N:usize> Profile<N> {
    pub const fn new()->Self{ Self{totals:[0;N],peaks:[0;N],samples:0} }
    /// Une mesure par variante sur la même entrée. Aucun échantillon partiel.
    /// Retourne None si le compteur de trames est plein.
    pub fn observe(&mut self,cycles:[u32;N])->Option<()>{
        self.samples=self.samples.checked_add(1)?;
        for (i,cost) in cycles.into_iter().enumerate(){
            self.totals[i]+=cost as u64;
            self.peaks[i]=self.peaks[i].max(cost);
        }
        Some(())
    }
    /// Minimiser le cumul puis le pic, puis préférer la première variante.
    /// La limite facultative concerne le maximum observé. Elle ne constitue
    /// pas une borne garantie sur les futures trames.
    pub fn choose(&self,limit:Option<u32>)->Option<usize>{
        if self.samples==0 { return None; }
        (0..N).filter(|&i|limit.map_or(true,|v|self.peaks[i]<=v))
            .min_by_key(|&i|(self.totals[i],self.peaks[i],i))
    }
    pub const fn totals(&self)->&[u64;N]{&self.totals}
    pub const fn peaks(&self)->&[u32;N]{&self.peaks}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn stable(){
        let mut p=Profile::<3>::default();
        assert_eq!(p.choose(None),None);
        p.observe([3,5,3]).unwrap();
        p.observe([3,1,3]).unwrap();
        assert_eq!(p.choose(None),Some(0));
        assert_eq!(p.choose(Some(2)),None);
        assert_eq!(*p.totals(),[6,6,6]);
        assert_eq!(*p.peaks(),[3,5,3]);
    }
    #[test] fn large(){
        let mut p=Profile::<1>::new();
        p.observe([u32::MAX]).unwrap();
        p.observe([u32::MAX]).unwrap();
        assert_eq!(p.totals()[0],2*u32::MAX as u64);
        p.samples=u32::MAX;
        let old=p;
        assert!(p.observe([0]).is_none());
        assert_eq!(p,old);
        assert_eq!(Profile::<0>::new().choose(None),None);
    }
}

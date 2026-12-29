//! Réduire une liste de bandes directes lorsque le budget est dépassé.
//!
//! Chaque paire désigne une bande et une autre dessinée plus tard.
//! Les indices ne sont que des suggestions. La cible relit les trois
//! listes vidéo et vérifie que la seconde bande opaque recouvre la première.
//! Ni transparence, ni zoom, ni effet de palette ne sont admis dans ce mode.
//!
//! ```
//! use ir68_3d::pressure::{Hints,strip};
//! const PROFILE:Hints<1>=Hints::new(4,[0;32],[[0,2]]);
//! let mut list=[strip(0,42,4,50).unwrap(), strip(1,9,2,20).unwrap(),
//!               strip(2,40,9,50).unwrap()];
//! assert_eq!(PROFILE.reduce(&mut list,2,255),Some(2));
//! assert_eq!(list[0],strip(1,9,2,20).unwrap());
//! ```
//!
//! La tranche finale est le préfixe de la longueur renvoyée. En cas de
//! refus, abandonner toute la liste, même si certaines paires ont réussi.
//! Le pilote préserve alors la dernière image affichée.

/// Commande de fin de liste directe avec vérification des recouvrements.
pub const DIRECT:u16=0x7501;
/// Angle de sélection du secteur. Réserver les quatre octets à cette adresse.
pub const ANGLE:usize=0x1097e8;

/// Une bande horizontale du jeu de tuiles ordinaires, coupure à Y=83.
/// Les trois mots correspondent à la tuile, à SCB3 et à SCB4.
#[inline(always)]
pub const fn strip(color:u32,x:u32,width:u32,y:u32)->Option<[u16;3]> {
    if color>3 || x>=320 || width>16 || x+width>320 || y>=168 {return None;}
    // Une seule décision pour la tuile et l'origine verticale.
    let upper=((y as i32-83)>>31) as u32;
    let sy=488+(upper&15)-y;
    let tile=upper&226;
    let size=if width==0 {1} else {width};
    Some([(tile+(((color+3)&3)<<4)+size) as u16,((sy<<7)+1)as u16,(x<<7)as u16])
}

/// L'ordre des deux arguments est celui du dessin. Les couleurs peuvent
/// différer. Tester uniquement des bandes normales issues de [strip].
pub const fn covered(first:[u16;3],later:[u16;3])->bool {
    let [mut a,y,x]=first;
    let [mut b,z,u]=later;
    if y!=z || y&127!=1 || (x|u)&127!=0 || u>x {return false;}
    if y>=53889 {a=a.wrapping_sub(226);b=b.wrapping_sub(226);}
    a=a.wrapping_sub(1);
    b=b.wrapping_sub(1);
    if a>=64 || b>=64 {return false;}
    let end=(u>>7)+(b&15);
    end<320 && (x>>7)+(a&15)<=end
}

/// Indices par groupe de huit angles. La section `.ir68.pressure` doit
/// contenir une seule statique publique `IR68_PAIRS` de ce type.
/// Le pilote [crate::cover::Atlas::layered] doit être lié également.
/// Les limites de travail et de publication peuvent différer.
#[repr(C)]
pub struct Hints<const N:usize> {
    version:u16,work:u16,count:u16,check:u16,
    offsets:[u8;34],pairs:[[u8;2];N],
}
impl<const N:usize> Hints<N> {
    /// Fournir les 32 débuts de secteur en nombre de paires, sans sentinelle.
    /// Les secteurs vides partagent le début du suivant. Dans chaque secteur
    /// les paires doivent être triées, sans doublons, et respecter i < j.
    pub const fn new(work:u16,starts:[u8;32],pairs:[[u8;2];N])->Self {
        assert!(work>=1 && work<=76 && N<=255 && starts[0]==0);
        let mut offsets=[0u8;34];
        let mut i=0;
        while i<32 {offsets[i]=starts[i];i+=1;}
        offsets[32]=N as u8;
        let mut sum=work as u32+N as u32;
        i=0;
        while i<32 {
            let mut j=offsets[i] as usize;
            let end=offsets[i+1] as usize;
            assert!(j<=end && end<=N);
            let mut prev=0;
            while j<end {
                let [a,b]=pairs[j];
                assert!(a<b && (b as u16)<work);
                let key=a as u16*256+b as u16;
                assert!(key>prev);
                prev=key;
                sum+=(35+2*j as u32)*a as u32+(36+2*j as u32)*b as u32;
                j+=1;
            }
            sum+=(i+1)as u32*offsets[i] as u32;
            i+=1;
        }
        sum+=33*N as u32;
        Self{version:DIRECT,work,count:N as u16,check:sum as u16,offsets,pairs}
    }

    /// Nombre de lignes provisoires que le producteur peut écrire.
    pub const fn capacity(&self)->u16 {self.work}

    /// Référence en place. Ne jamais réordonner les bandes survivantes.
    pub fn reduce(&self,list:&mut [[u16;3]],limit:usize,angle:u32)->Option<usize> {
        if angle>255 || limit==0 || limit>self.work as usize || list.len()>self.work as usize {
            return None;
        }
        if list.len()<=limit {return Some(list.len());}
        let sector=(angle>>3)as usize;
        let mut next=0;
        let mut written=0;
        for &[a,b] in &self.pairs[self.offsets[sector]as usize..self.offsets[sector+1]as usize] {
            let (i,j)=(a as usize,b as usize);
            if j>=list.len() || i<next || !covered(list[i],list[j]) {continue;}
            list.copy_within(next..i,written);
            written+=i-next;
            next=i+1;
            if list.len()-(next-written)==limit {
                list.copy_within(next..,written);
                return Some(limit);
            }
        }
        None
    }

    /// Commencer une liste entièrement directe. L'appel doit précéder les
    /// bandes et remplacer toute capture pour cette trame.
    ///
    /// # Safety
    /// Appeler une seule fois dans `ir68_frame` sur la statique liée.
    /// Réserver les emplacements du pilote de capture, [ANGLE] et
    /// [Self::capacity] mots dans chacun des trois tableaux. Ne plus
    /// utiliser `capture::push` ou `depth::keep` pendant cette trame.
    #[cfg(target_arch="m68k")]
    #[inline(always)]
    pub unsafe fn begin(&self,angle:u32)->Direct {
        use core::ptr::write_volatile as put;
        put(ANGLE as *mut u32,angle);
        put(crate::cover::COMMAND as *mut u16,DIRECT);
        Direct{left:self.work as u32}
    }
}

/// Émission bornée dans la banque de travail active.
#[cfg(target_arch="m68k")]
pub struct Direct {left:u32}
#[cfg(target_arch="m68k")]
impl Direct {
    /// Un refus invalide l’image. Au retour de la fonction de trame,
    /// le pilote tente la réduction uniquement en cas de dépassement.
    ///
    /// # Safety
    /// Utiliser après [Hints::begin] dans la même invocation. Respecter
    /// l'exclusivité du producteur et du pointeur de fin.
    #[inline(always)]
    pub unsafe fn push(&mut self,c:u32,x:u32,n:u32,y:u32)->bool {
        use core::ptr::{read_volatile as get,write_volatile as put};
        if let Some([tile,sy,sx])=strip(c,x,n,y) {
            if self.left>0 {
                let p=get(0x100000 as *const u32);
                put((p+2048)as *mut u16,sy);
                put((p+3072)as *mut u16,sx);
                put(p as *mut u16,tile);
                put(0x100000 as *mut u32,p+2);
                self.left-=1;
                return true;
            }
        }
        put(crate::cover::COMMAND as *mut u16,0xffff);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage() {
        for y in [0,82,83,167] {
            for n in 1..=16 {
                for m in 1..=16 {
                    for x in 0..=32 {
                        let a=strip(3,x,n,y).unwrap();
                        let b=strip(1,16,m,y).unwrap();
                        assert_eq!(covered(a,b),x>=16 && x+n<=16+m);
                    }
                }
            }
        }
    }
    #[test]
    fn chain() {
        let p=Hints::new(4,[0;32],[[0,1],[0,2],[1,2]]);
        let mut list=[strip(0,1,1,83).unwrap(),strip(1,0,2,83).unwrap(),
                      strip(2,0,3,83).unwrap(),strip(3,10,1,82).unwrap()];
        let original=list;
        assert_eq!(p.reduce(&mut list,2,254),Some(2));
        assert_eq!(list[..2],original[2..]);
        assert_eq!(p.reduce(&mut list,1,256),None);
        assert_eq!(p.reduce(&mut list[..1],2,0),Some(1));
    }
    #[test]
    fn invalid() {
        for r in [[0,1,0],[1,2,0],[1,1,1],[65,1,0],[290,60033,40832]] {
            assert!(!covered(r,r));
        }
        assert!(strip(1,319,2,0).is_none());
        assert_eq!(strip(0,0,0,82),strip(0,0,1,82));
    }
    #[test]
    #[should_panic]
    fn reverse() {Hints::new(16,[0;32],[[4,2]]);}
    #[test]
    #[should_panic]
    fn order() {Hints::new(16,[0;32],[[4,5],[2,4]]);}
}

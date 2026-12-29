//! Listes de bandes avec un dictionnaire de paires (tuile, Y) et un
//! dictionnaire X. Une commande tient sur deux octets. L'ordre des bandes
//! n'est jamais inversé à l'affichage.
//!
//! ```
//! use ir68_3d::pairs::Atlas;
//! let mut rom=[0u16;386];
//! rom[0]=7; rom[1]=0x320; rom[256]=0x80;
//! rom[384]=1; // une commande, située au mot zéro du flux
//! let table=Atlas::check(&rom,1).unwrap();
//! let mut out=[0u16;1600];
//! assert_eq!(table.append(0,&mut out,0,64),Some(1));
//! assert_eq!([out[0],out[1024],out[1536]],[7,0x320,0x80]);
//! ```
#[derive(Clone,Copy)]
pub struct Atlas<'a> {
    rom:&'a[u16],
    slots:usize,
}
impl<'a> Atlas<'a> {
    /// Les 384 premiers mots contiennent 128 paires (tuile, Y), puis 128
    /// mots X. Chaque déplacement vers une paire est pair. Les liens ne
    /// peuvent viser qu'une commande antérieure, jamais un second lien.
    pub fn check(rom:&'a[u16],slots:usize)->Option<Self> {
        if slots==0 || slots>65536 {return None;}
        let data=rom.get(384+slots..)?;
        if data.len()>4096 {return None;}
        for &desc in &rom[384..384+slots] {
            let n=desc&15;
            let mut end=1+(desc>>4) as usize;
            if n==0 && desc!=0 {return None;}
            for _ in 0..n {
                let mut at=end.checked_sub(1)?;
                let word=*data.get(at)?;
                if word>=0x8000 {
                    let pos=(word&0x7fff) as usize;
                    if pos>=at || data[pos]>=0x8000 {return None;}
                    at=pos;
                }
                if data[at]&1!=0 {return None;}
                end=at;
            }
        }
        Some(Self {rom,slots})
    }
    /// Accès direct après validation lors de la fabrication de la ROM.
    ///
    /// # Safety
    /// Utiliser uniquement la même table immuable et le même nombre de clés
    /// que lors d'une validation réussie par [Self::check].
    #[inline(always)]
    pub const unsafe fn verified(rom:&'a[u16],slots:usize)->Self {Self{rom,slots}}
    /// Ajouter une liste dans les trois plans du tampon inactif.
    /// Un refus n'écrit rien. Le total renvoyé inclut les bandes précédentes.
    #[inline(always)]
    pub fn append(&self,key:usize,out:&mut[u16],used:usize,limit:usize)->Option<usize> {
        if key>=self.slots || limit>64 || used>limit || out.len()<1536+limit {return None;}
        unsafe {
            let base=self.rom.as_ptr();
            let desc=*base.add(384+key);
            let n=(desc&15) as usize;
            let total=used+n;
            if total>limit {return None;}
            if n==0 {return Some(used);}
            let data=base.add(384+self.slots);
            let mut end=1+(desc>>4) as usize;
            let mut dst=out.as_mut_ptr().add(total);
            let mut left=n;
            while left!=0 {
                end-=1;
                let mut v=*data.add(end);
                if v>=0x8000 {
                    end=(v&0x7fff) as usize;
                    v=*data.add(end);
                }
                dst=dst.sub(1);
                let pair=base.add((v as u8) as usize);
                *dst=*pair;
                *dst.add(1024)=*pair.add(1);
                *dst.add(1536)=*base.add(256+(v>>8) as usize);
                left-=1;
            }
            Some(total)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits() {
        let mut rom=[0u16;391];
        rom[0]=1;rom[1]=2;rom[254]=3;rom[255]=4;rom[256]=5;rom[383]=6;
        rom[384..].copy_from_slice(&[0x12,0x32,0,0,0x7ffe,0x8000,2]);
        let a=Atlas::check(&rom,3).unwrap();
        let mut out=[0xaaaa;1600];
        assert_eq!(a.append(0,&mut out,62,64),Some(64));
        assert_eq!([out[62],out[1086],out[1598]],[1,2,5]);
        assert_eq!([out[63],out[1087],out[1599]],[3,4,6]);
        assert_eq!(a.append(1,&mut out,0,64),Some(2));
        assert_eq!([out[0],out[1]],[1,0]);
        let before=out;
        assert_eq!(a.append(2,&mut out,64,64),Some(64));
        assert_eq!(a.append(3,&mut out,0,64),None);
        assert_eq!(a.append(1,&mut out,63,64),None);
        assert_eq!(a.append(0,&mut out,usize::MAX,64),None);
        assert_eq!(a.append(0,&mut out[..1599],0,64),None);
        assert_eq!(before,out);
    }
    #[test]
    fn malformed() {
        let mut rom=[0u16;388];
        assert!(Atlas::check(&rom,usize::MAX).is_none());
        for v in [0x31,0x2,0x24,0x10] {
            rom[384]=v;
            assert!(Atlas::check(&rom,1).is_none());
        }
        rom[384]=0x21;
        for v in [1,255,0x7fff,0x8002,0xffff,0x8003] {
            rom[387]=v;
            assert!(Atlas::check(&rom,1).is_none());
        }
        rom[387]=0x8001;rom[386]=0x8000;
        assert!(Atlas::check(&rom,1).is_none());
    }
}

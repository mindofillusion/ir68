//! Réutiliser des listes de bandes NeoGeo précalculées, sans allocation.
//!
//! Chaque entrée contient trois mots : tuile, commande Y, commande X.
//! Les sorties sont trois plans du tampon de préparation de `stream`.
//! La table est immuable et se valide une fois. Les mots de cartouche sont
//! en grand-boutiste. En machine hôte, décoder avec u16::from_be_bytes.
//!
//! ```
//! use ir68_3d::replay::Lists;
//! // Deux clés pointent sur la même liste de deux bandes.
//! let rom=[2,2, 2, 9,12,16, 11,17,20];
//! let lists=Lists::<false>::check(&rom,2).unwrap();
//! let mut out=[0;1600];
//! let end=lists.append::<2>(1,&mut out,5,64).unwrap();
//! assert_eq!(end,7);
//! assert_eq!([out[5],out[1029],out[1541]],[9,12,16]);
//! assert!(lists.append::<2>(0,&mut out,63,64).is_none());
//! ```
//!
//! La clé est fournie par l'application. Inclure toutes les variables
//! affectant les bandes et choisir la table correspondant à la caméra,
//! au modèle, au niveau, à la palette et aux conventions de projection.
//! Aucune mise à jour de la simulation ne doit dépendre d'un succès ici.
#[derive(Clone,Copy)]
pub struct Lists<'a,const INDEXED:bool> {
    rom:&'a [u16],
    slots:usize,
}
impl<'a,const INDEXED:bool> Lists<'a,INDEXED> {
    /// Le répertoire commence au mot zéro. Chaque clé donne un déplacement
    /// en mots vers un compteur suivi de triplets, ou de références aux
    /// triplets si INDEXED vaut true. Tous les déplacements partent de zéro.
    /// Vérifier les bornes, sans préjuger de la signification graphique.
    pub fn check(rom:&'a [u16],slots:usize)->Option<Self> {
        if slots==0 || slots>rom.len() || rom.len()>65536 {return None;}
        for &off in &rom[..slots] {
            let at=off as usize;
            if at<slots {return None;}
            let n=*rom.get(at)? as usize;
            if n>64 {return None;}
            let length=if INDEXED {n} else {3*n};
            let payload=rom.get(at+1..at+1+length)?;
            if INDEXED && payload.iter().any(|&v|(v as usize)<slots || v as usize+3>rom.len()) {
                return None;
            }
        }
        Some(Self{rom,slots})
    }
    /// Accès direct à une ROM déjà vérifiée par le générateur.
    ///
    /// # Safety
    /// La même tranche, le même nombre de clés et le même format doivent
    /// avoir passé [Self::check] et les mots doivent rester immuables.
    #[inline(always)]
    pub const unsafe fn verified(rom:&'a [u16],slots:usize)->Self {Self{rom,slots}}
    /// Ajouter les bandes après `used` et renvoyer le nouveau total.
    /// Aucun mot modifié en cas d'échec. Fournir une tranche commençant
    /// sur la première bande, pas au début de la banque. Limite de 64.
    /// Le déroulage U se choisit après mesure sur le processeur cible.
    #[inline(always)]
    pub fn append<const U:usize>(&self,key:usize,out:&mut[u16],used:usize,limit:usize)->Option<usize> {
        if !matches!(U,1|2|4|8) || key>=self.slots || limit>64 || used>limit || out.len()<1536+limit {return None;}
        // Les bornes de chaque liste et de ses références sont vérifiées
        // au chargement. La limite précède toute écriture dans les plans.
        unsafe {
            let base=self.rom.as_ptr();
            let start=base.add(*base.add(key) as usize);
            let n=*start as usize;
            let end=used+n;
            if end>limit {return None;}
            let mut src=start.add(1);
            let mut dst=out.as_mut_ptr().add(used);
            let mut left=n;
            macro_rules! one {() => {{
                let triple=if INDEXED {base.add(*src as usize)} else {src};
                *dst=*triple;
                *dst.add(1024)=*triple.add(1);
                *dst.add(1536)=*triple.add(2);
                src=src.add(if INDEXED {1}else{3});
                dst=dst.add(1);
            }}}
            while left>=U {
                one!();
                if U>=2 {one!();}
                if U>=4 {one!();one!();}
                if U>=8 {one!();one!();one!();one!();}
                left-=U;
            }
            while left>0 {one!();left-=1;}
            Some(end)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fail_closed() {
        assert!(Lists::<false>::check(&[],0).is_none());
        for v in [[0,0,0],[3,0,0],[1,65,0],[1,1,0]] {
            assert!(Lists::<false>::check(&v,1).is_none());
            assert!(Lists::<true>::check(&v,1).is_none());
        }
        assert!(Lists::<true>::check(&[1,1,3,7,9],1).is_none());
        let mut b=[123;1600];
        let t=Lists::<false>::check(&[1,1,7,3,8],1).unwrap();
        assert_eq!(t.append::<0>(0,&mut b,0,64),None);
        for (k,u,n) in [(0,64,64),(0,0,65),(0,usize::MAX,64),(1,0,64),(usize::MAX,0,64)] {
            assert_eq!(t.append::<1>(k,&mut b,u,n),None);
        }
        assert_eq!(t.append::<1>(0,&mut b[..1599],0,64),None);
        assert!(b.iter().all(|&x|x==123));
    }
    fn probe<const I:bool,const U:usize>() {
        for n in 0..=64 {
            let mut rom=[0u16;300];
            rom[0]=1;rom[1]=n as u16;
            for k in 0..n {
                let j=if I {rom[2+k]=(66+3*k)as u16;66+3*k} else {2+3*k};
                rom[j..j+3].copy_from_slice(&[k as u16,256+k as u16,512+k as u16]);
            }
            let t=Lists::<I>::check(&rom,1).unwrap();
            let mut dest=[65535;1600];
            assert_eq!(t.append::<U>(0,&mut dest,64-n,64),Some(64));
            for i in 0..1600 {
                let mut expected=65535;
                for (offset,code) in [(0,0),(1024,256),(1536,512)] {
                    if i>=offset+64-n && i<offset+64 {expected=(i+n-offset-64+code)as u16;}
                }
                assert_eq!(dest[i],expected);
            }
        }
    }
    #[test]
    fn lengths() {
        probe::<true,1>();probe::<true,2>();probe::<true,4>();probe::<true,8>();
        probe::<false,1>();probe::<false,2>();probe::<false,4>();probe::<false,8>();
    }
}

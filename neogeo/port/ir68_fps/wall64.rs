//! Colonnes de mur Neo Geo. Importer une fois dans la cartouche, comme strip.rs.
//! Les 64 hauteurs sont publiées par Pages::commit après le dernier transfert.
use ir68_fps::Hit;

#[inline(always)]
unsafe fn write_port(address: usize, value: u16) {
    core::ptr::write_volatile(address as *mut u16, value);
}

/// Atlas de huit thèmes de 32768 tuiles, 32 matériaux de 64 bandes de 16 tuiles.
/// Les palettes des murs éclairés commencent à 16, les palettes sombres à 48.
/// Les deux seuils (proximité, obscurité) sont placés dans les mots haut et bas.
///
/// # Safety
/// Réserver 64 sprites consécutifs de la page invisible, sans franchir la fin de
/// la table. Le pas VRAM doit valoir 1. Le port vidéo doit rester exclusif.
/// Chaque impact provient de la grille, profondeur 0..=4096, u 0..63, et les
/// entrées de hauteur non nulle correspondent à des faces solides.
#[no_mangle]
#[inline(never)]
pub unsafe extern "C" fn ir68_fps_wall64(
    hits: &[Hit;64],
    heights: &mut [u16;64],
    sizes: &[u8;4097],
    page: u32,
    thresholds: u32,
) {
    let first = page as u16;
    let base = ((page >> 16) & 7) << 15;
    for i in 0..64 {
        let h = hits.get_unchecked(i);
        let height = *sizes.get_unchecked(h.depth as usize) as u16;
        let dst = heights.get_unchecked_mut(i);
        if height == 0 {
            *dst = 0;
            continue;
        }
        let slot = first.wrapping_add(i as u16);
        let m = ((h.face & 62) >> 1).wrapping_sub(1);
        let tile = base | ((m as u32) << 10) | ((h.u as u32) << 4);
        let palette = if h.depth >= thresholds as u16 || h.edge & 1 != 0 {48} else {16};
        let flip = (h.depth < (thresholds >> 16) as u16 || h.face & 1 != 0) as u16;
        let attr = ((palette + m) << 8) | (((tile >> 16) as u16) << 4) | flip;
        write_port(0x3c0000, 0x8000 + slot);
        write_port(0x3c0002, 0x400 | (height - 1));
        *dst = ((384 + (height >> 1)) << 7) | 16;
        write_port(0x3c0000, slot << 6);
        macro_rules! row {
            ($n:expr) => {{
                write_port(0x3c0002, tile as u16 + $n);
                write_port(0x3c0002, attr);
            }};
        }
        row!(0); row!(1); row!(2); row!(3); row!(4); row!(5); row!(6); row!(7);
        row!(8); row!(9); row!(10); row!(11); row!(12); row!(13); row!(14); row!(15);
    }
}


/// Paramètres d'une page de murs. Préparer une seule fois les valeurs fixes
/// avec `const`. Les distances utilisent la même échelle que `Hit::depth`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallBand {
    page: u32,
    thresholds: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandError {
    Theme, Slot, Thresholds, Depth(usize), Texture(usize), Material(usize),
}

impl WallBand {
    /// Le sprite zéro est réservé. Le dernier sprite disponible est le 380.
    /// Les seuils 0 et 4097 permettent de ne jamais ou de toujours appliquer
    /// l'effet de proximité sur les profondeurs de la grille.
    pub const fn new(first: u16, theme: u16, near: u16, far: u16) -> Result<Self,BandError> {
        if first==0 || first>317 { return Err(BandError::Slot); }
        if theme>=8 { return Err(BandError::Theme); }
        if near>far || far>4097 { return Err(BandError::Thresholds); }
        Ok(Self {
            page: ((theme as u32)<<16) | first as u32,
            thresholds: ((near as u32)<<16) | far as u32,
        })
    }

    /// Contrôle sur PC ou pour des données externes. Le code de la cartouche
    /// peut éviter cette passe si le producteur garantit déjà le contrat.
    pub fn validate(&self, hits: &[Hit;64], sizes: &[u8;4097]) -> Result<(),BandError> {
        for (i,h) in hits.iter().enumerate() {
            if h.depth>4096 { return Err(BandError::Depth(i)); }
            if sizes[h.depth as usize]==0 { continue; }
            if h.u>=64 { return Err(BandError::Texture(i)); }
            if h.face&62==0 { return Err(BandError::Material(i)); }
        }
        Ok(())
    }

    /// # Safety
    /// Appeler uniquement sur Neo Geo avec les 64 sprites réservés, le pas
    /// vidéo à 1 et l'accès exclusif aux registres vidéo. Tous les impacts
    /// doivent satisfaire `validate` ou provenir du producteur de grille avec
    /// une hauteur nulle pour les rayons manqués.
    #[inline(always)]
    pub unsafe fn draw(self, hits: &[Hit;64], heights: &mut [u16;64], sizes: &[u8;4097]) {
        ir68_fps_wall64(hits,heights,sizes,self.page,self.thresholds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const EMPTY: Hit = Hit { depth:4096, u:0, edge:65535, face:0 };

    #[test]
    fn both_pages_and_limits() {
        for (slot,theme) in [(1,0),(21,7),(128,4),(317,7)] {
            let b=WallBand::new(slot,theme,375,1050).unwrap();
            assert_eq!(b.page as u16,slot);
            assert_eq!(b.page>>16,theme as u32);
            assert_eq!(b.thresholds,0x0177_041a);
        }
        assert!(WallBand::new(1,0,0,0).is_ok());
        assert!(WallBand::new(1,0,4097,4097).is_ok());
    }
    #[test]
    fn bad_layouts() {
        for slot in [0,318,65535] {
            assert_eq!(WallBand::new(slot,0,0,0),Err(BandError::Slot));
        }
        assert_eq!(WallBand::new(1,8,0,0),Err(BandError::Theme));
        assert_eq!(WallBand::new(1,0,30,29),Err(BandError::Thresholds));
        assert_eq!(WallBand::new(1,0,0,4098),Err(BandError::Thresholds));
    }
    #[test]
    fn reject_invalid_hit_before_io() {
        let p=WallBand::new(21,3,200,950).unwrap();
        let mut hits=[EMPTY;64];
        let mut sizes=[255;4097];
        sizes[4096]=0;
        assert_eq!(p.validate(&hits,&sizes),Ok(()));
        hits[63].depth=65535;
        assert_eq!(p.validate(&hits,&sizes),Err(BandError::Depth(63)));
        hits[63].depth=0;
        assert_eq!(p.validate(&hits,&sizes),Err(BandError::Material(63)));
        hits[63].face=63;
        hits[63].u=64;
        assert_eq!(p.validate(&hits,&sizes),Err(BandError::Texture(63)));
        hits[63].u=63;
        assert_eq!(p.validate(&hits,&sizes),Ok(()));
    }
}


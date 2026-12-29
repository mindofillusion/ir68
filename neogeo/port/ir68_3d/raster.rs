//! Deux densités d’échantillonnage, une même projection et une banque FIX commune.
//! Choisir le tampon à chaque nouvelle vue. Aucun changement automatique en cas
//! de saturation. Ne publier la carte et les sprites qu’après succès de `pack`.
//!
//! ~~~
//! use ir68_3d::{raster::Raster, microgrid::Exact, solid::{Solid,Style}};
//! let mut cells = [0;4000];
//! let mut raster = Raster::Coarse(&mut cells);
//! let mut output = Exact::new();
//! let view = Solid::cuboid([-128,-128,1024],[128,128,1280]).unwrap()
//!     .project([0;3],[160,88]).unwrap();
//! raster.clear(1,2).unwrap();
//! raster.draw(&view, Style([4,3,4,3,5,5])).unwrap();
//! raster.pack(&mut output).unwrap();
//! assert_eq!(output.used, 0);
//! ~~~
use crate::solid::{Fault, Style, View};
use crate::microgrid::{Exact, Grid, PackError};

/// Cible empruntée, sans allocation. Les deux modes utilisent `micro.fix`.
/// La table de [Raster::Fine] est générée avec [crate::microgrid::exact_index].
pub enum Raster<'a> {
    /// 80 × 42, pas de 4 pixels. Aucune table ni primitive sprite.
    Coarse(&'a mut [u16;4000]),
    /// 160 × 84, pas de 2 pixels. Jusqu’à 24 tuiles complexes.
    Fine(&'a mut Grid, &'a [u8;32768]),
}

impl Raster<'_> {
    /// Dimensions utiles, hors instruments.
    pub const fn dimensions(&self) -> [usize;2] {
        match self { Self::Coarse(_) => [80,42], Self::Fine(..) => [160,84] }
    }

    /// Horizon à 88 pixels. Les 32 pixels du bas restent transparents en sortie.
    pub fn clear(&mut self, sky:u8, ground:u8) -> Result<(),Fault> {
        match self {
            Self::Coarse(cells) => {
                if [sky,ground].iter().any(|&v| v==0 || v>14) {return Err(Fault::Ink)}
                cells[..1760].fill(sky.into());
                cells[1760..3360].fill(ground.into());
                Ok(())
            }
            Self::Fine(grid,_) => grid.clear(sky,ground),
        }
    }

    /// Les six encres doivent être dans 1..=14 pour les deux grilles.
    pub fn draw(&mut self, view:&View, style:Style) -> Result<u8,Fault> {
        match self {
            Self::Coarse(cells) => {
                if style.0.iter().any(|&v| v==0 || v>14) {return Err(Fault::Ink)}
                view.draw(style,cells)
            }
            Self::Fine(grid,_) => grid.draw(view,style),
        }
    }

    /// Assemble la vue courante. Sur erreur, écarter la sortie partielle.
    /// Lors du retour à la grille large, publier aussi les sprites désactivés.
    pub fn pack(&self, out:&mut Exact) -> Result<(),PackError> {
        match self {
            Self::Fine(grid,lut) => grid.pack_exact(out,lut),
            Self::Coarse(cells) => {
                out.used = 0;
                out.sprites = [[0;96];4];
                for x in 0..40 {
                    for y in 0..21 {
                        let i = y*160 + x*2;
                        let ink = [cells[i],cells[i+1],cells[i+80],cells[i+81]];
                        if ink.iter().any(|&v| v==0 || v>14) {return Err(PackError::Ink)}
                        let [a,b,c,d] = ink;
                        // Motifs à quatre quadrants de la banque commune.
                        out.map[x*25+y] = (a<<12) | (1345 + ((b-1)*14+c-1)*14+d-1);
                    }
                    out.map[x*25+21..x*25+25].fill(0);
                }
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::microgrid::{exact_index,pattern};

    #[test]
    fn switch_clears_sprites_and_hud() {
        let mut out = Exact::new();
        let lut = core::array::from_fn(|i| exact_index(i as u16));
        let mut fine = Grid::new();
        fine.0[1..3].copy_from_slice(&[2,3]);
        let r = Raster::Fine(&mut fine,&lut);
        assert_eq!(r.dimensions(),[160,84]);
        r.pack(&mut out).unwrap();
        assert_eq!(out.used,4);
        let mut cells = [14;4000];
        let mut r = Raster::Coarse(&mut cells);
        assert_eq!(r.dimensions(),[80,42]);
        r.clear(1,2).unwrap();
        r.pack(&mut out).unwrap();
        assert_eq!(out.used,0);
        assert_eq!(out.sprites,[[0;96];4]);
        for col in out.map.chunks_exact(25) {
            assert_eq!(col[10]>>12,1);
            assert_eq!(col[11]>>12,2);
            assert_eq!(col[21..],[0;4]);
        }
    }

    #[test]
    fn quadrants_in_reading_order() {
        let mut cells = [1;4000];
        let mut out = Exact::new();
        for (i,c) in [(0,14),(1,3),(80,9),(81,2)] { cells[i]=c; }
        Raster::Coarse(&mut cells).pack(&mut out).unwrap();
        let word = out.map[0];
        for (i,c) in pattern(word).into_iter().enumerate() {
            let ink = if c==15 {word>>12} else {u16::from(c)};
            assert_eq!(ink,cells[(i/32)*80+(i%8)/4]);
        }
        cells[0] = 0;
        assert_eq!(Raster::Coarse(&mut cells).pack(&mut out),Err(PackError::Ink));
    }
}

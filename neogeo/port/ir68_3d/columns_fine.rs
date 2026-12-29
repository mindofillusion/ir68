//! Sortie alternative pour une grille fine de 114P, sans approximation.
//! Vingt bandes de 16 pixels de large, chacune composée de 11 motifs C.
//! Les huit dernières lignes du dernier motif sont transparentes.
//! La bande des instruments peut donc utiliser une autre palette à Y = 168.
//! Le coût de stockage des motifs distincts doit être contrôlé à la liaison.
//!
//! ~~~
//! use ir68_3d::microgrid::Grid;
//! let mut g = Grid::new();
//! g.clear(1,2).unwrap();
//! let last = g.column_tile(19,10).unwrap();
//! assert_eq!(last[127],2);
//! assert_eq!(last[128],0);
//! ~~~
use crate::microgrid::Grid;
impl Grid {
    /// Motif brut en ordre ligne. X et Y sont des indices de motif 16 × 16.
    /// Renvoie None pour des coordonnées ou des encres hors contrat.
    pub fn column_tile(&self,x:usize,y:usize)->Option<[u8;256]> {
        if x>=20 || y>=11 {return None}
        let mut tile=[0;256];
        for i in 0..(84-y*8).min(8) {
            let at=(y*8+i)*160+x*8;
            for j in 0..8 {
                let v=self.0[at+j];
                if !(1..=14).contains(&v) {return None}
                let p=i*32+j*2;
                tile[p..p+2].fill(v);
                tile[p+16..p+18].fill(v);
            }
        }
        Some(tile)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn roundtrip(){
        let mut g=Grid::new();
        for (i,v) in g.0.iter_mut().enumerate(){*v=(i%14) as u8+1;}
        for y in 0..11 {for x in 0..20 {
            let t=g.column_tile(x,y).unwrap();
            for i in 0..256 {
                let row=y*8+i/32;
                assert_eq!(t[i],if row<84 {g.0[row*160+x*8+(i%16)/2]}else{0});
            }
        }}
        g.0[13439]=0;
        assert!(g.column_tile(19,10).is_none());
        assert!(g.column_tile(20,0).is_none());
        assert!(g.column_tile(0,11).is_none());
    }
}

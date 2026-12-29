//! Préparation de triangles statiques et élimination de surfaces masquées.
//! Le repère des pixels est 320 × 200. Les triangles sont triés par Y croissant.
//!
//! ```
//! use ir68_3d::coverage::{edge_mask, Coverage};
//! let p = [[10, 4], [18, 12], [12, 24]];
//! assert_eq!(edge_mask(p), 7);
//! let mut mask = Coverage::new();
//! assert!(!mask.hidden(p));
//! assert!(mask.cover(p));
//! assert!(mask.hidden(p));
//! ```
pub type Triangle = [[i16; 2]; 3];

/// Les bits 0, 1, 2 correspondent aux arêtes 01, 02 et 12.
/// Une différence hors des bornes de la table Q8 garde la division générale.
pub const fn edge_mask(p: Triangle) -> u8 {
    const fn fits(a: [i16; 2], b: [i16; 2]) -> u8 {
        let x = b[0] as i32 - a[0] as i32;
        let y = b[1] as i32 - a[1] as i32;
        (x >= -32 && x <= 31 && y >= 1 && y <= 32) as u8
    }
    let mut i = 0;
    while i < 3 {
        if p[i][0] < 0 || p[i][0] >= 320 || p[i][1] < 0 || p[i][1] > 200 { return 0; }
        i += 1;
    }
    if p[0][1] >= p[1][1] || p[1][1] >= p[2][1] { return 0; }
    fits(p[0],p[1]) | (fits(p[0],p[2]) << 1) | (fits(p[1],p[2]) << 2)
}

/// Ensemble exact de pixels opaques, 8 000 octets, sans allocation.
/// Traiter les surfaces du premier plan vers le fond, uniquement si leur
/// ordre est établi. Ne jamais ajouter une surface trouée ou translucide.
pub struct Coverage {
    rows: [[u32; 10]; 200],
}
impl Default for Coverage { fn default() -> Self { Self::new() } }
impl Coverage {
    pub const fn new() -> Self { Self { rows: [[0; 10]; 200] } }

    fn visit(p: Triangle, mut f: impl FnMut(usize, usize, u32)) -> bool {
        let mut valid = true;
        let mut any = false;
        let ok = crate::scanline::triangle(p, |y, left, end| {
            if left < 0 || end > 320 || left >= end { valid = false; return; }
            let mut x = left as usize;
            while x < end as usize {
                let col = x / 32;
                let stop = (end as usize).min((col + 1) * 32);
                let bits = (u32::MAX << (x & 31)) & (u32::MAX >> (31 - ((stop - 1) & 31)));
                f(y as usize, col, bits);
                x = stop;
                any = true;
            }
        });
        ok.is_some() && valid && any
    }
    /// Ajouter les pixels réellement remplis. En cas d'échec le masque est intact.
    pub fn cover(&mut self, p: Triangle) -> bool {
        if !Self::visit(p, |_,_,_| {}) { return false; }
        Self::visit(p, |y,i,b| self.rows[y][i] |= b)
    }
    /// Le moindre pixel découvert ou une géométrie non prise en charge conserve la face.
    pub fn hidden(&self, p: Triangle) -> bool {
        let mut all = true;
        Self::visit(p, |y,i,b| all &= self.rows[y][i] & b == b) && all
    }
    /// Produit les décisions pour une liste en ordre de dessin, du fond vers l'avant.
    /// Les objets non opaques sont conservés sans enrichir le masque.
    /// Le masque est remis à zéro avant chaque vue.
    pub fn classify(&mut self, faces: &[Triangle], opaque: &[bool], keep: &mut [bool]) -> bool {
        if faces.len() != opaque.len() || faces.len() != keep.len() { return false; }
        self.rows.fill([0; 10]);
        for i in (0..faces.len()).rev() {
            keep[i] = !opaque[i] || !self.hidden(faces[i]);
            if opaque[i] && keep[i] { self.cover(faces[i]); }
        }
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges() {
        assert_eq!(edge_mask([[32,0],[0,32],[32,33]]),1);
        assert_eq!(edge_mask([[-32768,0],[32767,1],[32767,2]]),0);
        assert_eq!(edge_mask([[0,1],[1,1],[2,2]]),0);
    }
    #[test]
    fn order() {
        let mut c = Coverage::new();
        let p = [[31,0],[78,8],[30,35]];
        let mut k = [false;2];
        assert!(c.classify(&[p,p], &[true,true], &mut k));
        assert_eq!(k,[false,true]);
        assert!(c.classify(&[p,p], &[true,false], &mut k));
        assert_eq!(k,[true,true]);
        assert!(c.hidden([[30,0],[78,8],[30,35]]));
        assert!(!c.hidden([[29,0],[78,8],[30,35]]));
        assert!(!c.cover([[0,0];3]));
        assert!(!c.classify(&[p], &[true,true], &mut k));
        assert!(c.classify(&[p], &[true], &mut k[..1]) && k[0]);
    }
}


/// Prépare un intervalle de translations horizontales masquées pour un groupe.
/// Même Y, même géométrie, même ordre de profondeur et pixels opaques fixes.
/// Un changement de vue invalide la preuve. Les bornes sont inclusives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct HiddenRange {
    first: i16,
    last: i16,
}
impl HiddenRange {
    /// Conserve le plus long intervalle continu. Les trous ne sont jamais fusionnés.
    pub fn prepare(mask: &Coverage, group: &[Triangle], lo: i16, hi: i16) -> Option<Self> {
        if group.is_empty() || lo < -319 || hi > 319 || hi < lo { return None; }
        let mut best = None;
        let mut max = 0;
        let mut count = 0;
        for dx in lo..=hi {
            let hidden = group.iter().all(|face| {
                let mut p = *face;
                for v in &mut p {
                    if let Some(x) = v[0].checked_add(dx) { v[0] = x; } else { return false; }
                }
                mask.hidden(p)
            });
            count = if hidden { count + 1 } else { 0 };
            if count > max {
                max = count;
                best = Some(Self { first: dx - count + 1, last: dx });
            }
        }
        best
    }
    pub const fn bounds(self) -> [i16; 2] { [self.first, self.last] }
    /// Une seule comparaison non signée après soustraction modulo 65 536.
    #[inline(always)]
    pub fn contains(self, dx: i16) -> bool {
        (dx.wrapping_sub(self.first) as u16) <= ((self.last - self.first) as u16)
    }
}
#[cfg(test)]
mod moving {
    use super::*;
    #[test]
    fn holes() {
        let p = [[10, 0], [15, 5], [10, 10]];
        let mut c = Coverage::new();
        assert!(c.cover(p));
        assert!(c.cover([[30, 0], [35, 5], [30, 10]]));
        let h = HiddenRange::prepare(&c, &[p], -5, 25).unwrap();
        assert_eq!(h.bounds(), [0, 0]);
        assert!(!h.contains(10) && !h.contains(i16::MIN) && h.contains(0));
        assert!(HiddenRange::prepare(&c, &[], -1, 1).is_none());
    }
}

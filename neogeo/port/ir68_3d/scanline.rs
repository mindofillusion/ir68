//! Calcul de segments et préparation des transferts pour les coques Neo Geo.
//! Les entrées représentent des coordonnées Q8 signées, les intervalles sont
//! fermés à gauche et ouverts à droite. Chaque tuile dessine de 1 à 16 pixels.
//!
//! ```
//! use ir68_3d::scanline::{Runs, Upload};
//! let mut line = Runs::new(14 << 8, -5 << 8);
//! assert_eq!(line.next(), Some((-5, 16)));
//! assert_eq!(line.next(), Some((11, 3)));
//! assert_eq!(line.next(), None);
//! let update = Upload::plan(Some(8), 3, 0).unwrap();
//! assert_eq!(update.words(), 14);
//! ```

/// Découpage d'un intervalle sur une ligne, sans allocation.
#[derive(Clone, Copy, Debug)]
pub struct Runs {
    x: i16,
    end: i16,
}
impl Runs {
    pub fn new(a: i16, b: i16) -> Self {
        let (a, b) = (a >> 8, b >> 8);
        // Ici a - b tient dans un mot. Éviter les min/max couplés que
        // LLVM 19 m68k traduit par MOVE entre SUB et BGT.
        let mask = core::hint::black_box((a - b) >> 15);
        let swap = (a ^ b) & mask;
        Self { x: b ^ swap, end: a ^ swap }
    }
}
impl Iterator for Runs {
    type Item = (i16, u8);
    fn next(&mut self) -> Option<Self::Item> {
        if self.x >= self.end { return None; }
        let x = self.x;
        self.x = (x + 16).min(self.end);
        Some((x, (self.x - x) as u8))
    }
}

/// Indices de départ dans les trois tableaux de 128 sprites.
/// Les sprites actifs occupent la fin de chaque tableau.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Upload {
    first: u16,
    first_y: u16,
    cold: bool,
}
impl Upload {
    /// Passer None à l'activation ou après perte du contenu de la VRAM.
    /// Sinon previous compte les sprites effectivement présentés à la dernière trame.
    /// La plage Y englobe les anciennes entrées à effacer. Les Y inactifs doivent
    /// être nuls dans la source. Une escorte refusée doit compter pour zéro.
    pub fn plan(previous: Option<u16>, main: u16, escort: u16) -> Option<Self> {
        let total = main.checked_add(escort)?;
        let prior = previous.unwrap_or(128);
        if prior > 128 || total > 128 { return None; }
        Some(Self { first: 128 - total, first_y: 128 - prior.max(total), cold: previous.is_none() })
    }

    /// Retourne les couples (premier indice, nombre de mots) pour tuile, Y, X.
    pub fn ranges(self) -> [(u16, u16); 3] {
        let live = (self.first, 128 - self.first);
        [live, (self.first_y, 128 - self.first_y), live]
    }

    /// Mots de données vers la VRAM, palette initiale incluse.
    pub fn words(self) -> u16 {
        2 * (128 - self.first) + (128 - self.first_y) + if self.cold { 128 } else { 0 }
    }
}

/// Intervalles [gauche, droite[ d'un triangle trié par Y.
/// Q8 pour les pentes, Q16 pour la progression. Renvoie None pour les cas
/// horizontaux ou hors écran, à traiter par une routine de découpage.
/// Aucun accès mémoire vidéo. Chaque appel du visiteur décrit une ligne.
/// Les intervalles nuls couvrent un pixel comme sur le chemin Amiga étudié.
/// Découper les intervalles en sortie avant de les utiliser comme indices.
pub fn triangle(p: [[i16; 2]; 3], mut span: impl FnMut(i16, i16, i16)) -> Option<()> {
    let [[x0, y0], [x1, y1], [x2, y2]] = p;
    if !(0 <= y0 && y0 < y1 && y1 < y2 && y2 <= 200)
        || p.iter().any(|v| !(0..320).contains(&v[0])) { return None; }
    // Une différence verticale validée est toujours positive. L'élargir
    // avant l'appel évite de transmettre à __divsi3 un demi-registre sale.
    #[inline(never)]
    fn slope(dx: i32, dy: i32) -> i32 {
        let q = (dx << 8) / dy;
        let q = if !(-32768..=32767).contains(&q) {
            ((dx << 6) / dy) << 2
        } else { q };
        q << 8
    }
    let height = core::hint::black_box(y1 as i32 - y0 as i32);
    let a = slope(x1 as i32 - x0 as i32, height);
    let b = slope(x2 as i32 - x0 as i32, y2 as i32 - y0 as i32);
    let c = slope(x2 as i32 - x1 as i32, y2 as i32 - y1 as i32);
    // Une demi-face a deux arêtes fixes. Préparer son ordre et ses
    // demi-pixels hors de la boucle, sans indicateur booléen à recharger.
    #[inline(never)]
    fn half(rows: core::ops::Range<i16>, mut left: i32, dl: i32,
            mut right: i32, dr: i32, span: &mut impl FnMut(i16, i16, i16)) {
        for y in rows {
            left += dl;
            right += dr;
            let (x, end) = (left >> 16, right >> 16);
            if end >= x && end - x <= 320 {
                span(y, x as i16, end.max(x + 1) as i16);
            }
        }
    }
    let top = (x0 as i32) << 16;
    let long = top + 32768 - (b >> 1);
    let short = top + 32768 - (a >> 1);
    let middle = long + height * b;
    let turn = if b > a {
        half(y0..y1, short - 32768, a, long + 32768, b, &mut span);
        middle + 32768
    } else {
        half(y0..y1, long - 32768, b, short + 32768, a, &mut span);
        middle - 32768
    };
    let other = ((x1 as i32) << 16) + 32768 - (c >> 1);
    if turn > other {
        half(y1..y2, other - 32768, c, turn, b, &mut span);
    } else {
        half(y1..y2, turn, b, other + 32768, c, &mut span);
    }
    Some(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage() {
        for a in -128..128i16 {
            for b in -128..128i16 {
                let mut x = a.min(b);
                for (start, width) in Runs::new((a << 8) | 255, b << 8) {
                    assert_eq!(x, start);
                    assert!((1..=16).contains(&width));
                    x += width as i16;
                }
                assert_eq!(x, a.max(b));
            }
        }
    }
    #[test]
    fn transition() {
        for old in 0..=128 {
            for n in 0..=128 {
                let p = Upload::plan(Some(old), n / 2, n - n / 2).unwrap();
                assert_eq!(p.words(), n * 2 + n.max(old));
                assert_eq!(p.ranges()[1].0, 128 - n.max(old));
            }
        }
        assert_eq!(Upload::plan(None, 0, 0).unwrap().words(), 256);
        assert!(Upload::plan(Some(129), 0, 0).is_none());
        assert!(Upload::plan(None, 128, 1).is_none());
        assert!(Upload::plan(None, 65535, 1).is_none());
    }
    #[test]
    fn bounds() {
        assert!(triangle([[0, 0]; 3], |_,_,_| panic!()).is_none());
        assert!(triangle([[1, 0], [320, 1], [3, 2]], |_,_,_| panic!()).is_none());
    }
}

/// Table Q8 compacte pour -32 ≤ dx ≤ 31 et 1 ≤ dy ≤ 32.
/// Construction hors ligne, par lignes de 64 mots en ordre signé.
pub const fn short_slopes() -> [i16; 2048] {
    let mut tab = [0; 2048];
    let mut i = 0;
    while i < 2048 {
        tab[i] = ((((i % 64) as i32 - 32) << 8) / (1 + i as i32 / 64)) as i16;
        i += 1;
    }
    tab
}

/// Vérifier les trois côtés lors de la préparation d'un lot statique.
/// Si la projection change au cours de l'animation, refaire le contrôle ou
/// garder le chemin général. Une arête horizontale n'est pas admissible.
pub fn short_triangle(p: [[i16; 2]; 3]) -> bool {
    let edge = |a: usize, b: usize| {
        let dx = p[b][0] as i32 - p[a][0] as i32;
        let dy = p[b][1] as i32 - p[a][1] as i32;
        (-32..32).contains(&dx) && (1..=32).contains(&dy)
    };
    edge(0, 1) && edge(1, 2) && edge(0, 2)
}
#[cfg(test)]
mod limits {
    use super::*;
    #[test]
    fn short() {
        assert!(short_triangle([[32, 0], [1, 1], [0, 32]]));
        assert!(!short_triangle([[0, 0], [1, 1], [32, 32]]));
        assert!(!short_triangle([[0, 0], [1, 1], [1, 33]]));
        assert!(!short_triangle([[i16::MIN, 0], [0, 1], [i16::MAX, 2]]));
        let table = short_slopes();
        for (i, q) in table.into_iter().enumerate() {
            assert_eq!(q as i32, ((i as i32 % 64 - 32) * 256) / (i as i32 / 64 + 1));
        }
    }
}

#[cfg(test)]
mod raster_tests {
    use super::triangle;

    #[test]
    fn both_halves_and_steep_edges() {
        let mut rows = [(0, 0); 200];
        let mut collect = |y: i16, x, end| rows[y as usize] = (x, end);
        triangle([[10, 4], [18, 12], [12, 24]], &mut collect).unwrap();
        assert_eq!(rows[4], (10, 11));
        assert_eq!(rows[11], (10, 18));
        assert_eq!(rows[12], (10, 18));
        assert_eq!(rows[23], (11, 13));
        assert_eq!(rows[24], (0, 0));

        let mut count = 0;
        triangle([[0, 0], [319, 1], [1, 200]], |_, _, _| count += 1).unwrap();
        assert_eq!(count, 200);
    }
}

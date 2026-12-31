#![no_std]
//! Vue à la première personne, sur cellules orientées. Q8, axe Y vers le nord.
//! Les murs de chaque case sont indépendants. Par convention 0,1,2,3 = N,E,S,O.
#[cfg(test)]
mod basis;
#[cfg(test)]
mod nearest;
pub use ir68_3d::placement::{DepthRange, Placement, WorldPoint, WorldView};
pub mod progress;
pub mod resume;
pub mod burst;
pub mod planes;
pub mod world;
#[cfg(not(target_arch="m68k"))]
pub mod quad;
pub mod opening;
pub mod history;
pub mod dial;
pub mod reticle;
pub mod triggers;
pub mod links;
pub mod survey;
pub mod rank;
pub mod lookup;
pub mod combat;
pub mod ballistic;
pub mod dodge;
use ir68_3d::fixed::mul_shift;
pub const CELLS: usize = 4096;
pub type Map = [[u8; 8]; CELLS];
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ray {
    pub dx: i16,
    pub dy: i16,
    pub sx: i16,
    pub sy: i16,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    pub depth: u16,
    pub u: u16,
    pub edge: u16,
    pub face: u16,
}
#[inline(always)]
pub fn index(x: u16, y: u16) -> usize {
    (((y >> 8) << 6) | (x >> 8)) as usize
}
#[inline(always)]
pub fn open(w: u8) -> bool {
    const PASS: [u8; 32] = [
        1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0,
        0, 0,
    ];
    unsafe { core::ptr::read_volatile(PASS.as_ptr().add(((w & 62) >> 1) as usize)) != 0 }
}
#[inline(always)]
pub fn neighbour(i: usize, face: u16) -> Option<usize> {
    match face {
        0 if i < 4032 => Some(i + 64),
        1 if i & 63 < 63 => Some(i + 1),
        2 if i >= 64 => Some(i - 64),
        3 if i & 63 != 0 => Some(i - 1),
        _ => None,
    }
}
/// Les pas sx et sy sont les distances caméra entre deux franchissements consécutifs.
/// En cas d'égalité, traiter X d'abord. Une carte ouverte est bornée à 64 × 64.
#[inline(always)]
pub fn cast(map: &Map, x: u16, y: u16, r: &Ray) -> Hit {
    cast_visit(map, x, y, r, |_, _| {})
}
/// Appelle le visiteur sur les cases traversées, sans franchir la face bloquante.
#[inline(always)]
pub fn cast_visit(
    map: &Map,
    x: u16,
    y: u16,
    r: &Ray,
    mut visit: impl FnMut(usize, &[u8; 8]),
) -> Hit {
    let mut i = index(x, y);
    if x >= 16384 || y >= 16384 {
        return Hit {
            depth: 4096,
            u: 0,
            edge: 65535,
            face: 0,
        };
    }
    let fx = if r.dx < 0 { 3 } else { 1 };
    let fy = if r.dy < 0 { 2 } else { 0 };
    let ix = if r.dx < 0 { usize::MAX } else { 1 };
    let iy = if r.dy < 0 {
        0usize.wrapping_sub(64)
    } else {
        64
    };
    let mut tx = if r.dx < 0 { x & 255 } else { 256 - (x & 255) };
    let mut ty = if r.dy < 0 { y & 255 } else { 256 - (y & 255) };
    tx = if r.dx == 0 {
        32000
    } else {
        mul_shift::<8>(tx as i16, r.sx) as u16
    };
    ty = if r.dy == 0 {
        32000
    } else {
        mul_shift::<8>(ty as i16, r.sy) as u16
    };
    let mut steps = 24u16;
    while steps != 0 && i < 4096 {
        let z;
        let f;
        let inc;
        if tx <= ty {
            z = tx;
            tx = tx.wrapping_add(r.sx as u16);
            f = fx;
            inc = ix;
        } else {
            z = ty;
            ty = ty.wrapping_add(r.sy as u16);
            f = fy;
            inc = iy;
        }
        if z > 4095 {
            break;
        }
        let cell = unsafe { map.get_unchecked(i) };
        visit(i, cell);
        let w = unsafe { *cell.get_unchecked(f as usize) };
        if !open(w) {
            let mut u = if f & 1 != 0 {
                y.wrapping_add(mul_shift::<8>(r.dy, z as i16) as u16)
            } else {
                x.wrapping_add(mul_shift::<8>(r.dx, z as i16) as u16)
            };
            if f == 1 || f == 2 {
                u = !u;
            }
            if w & 1 != 0 {
                u = !u;
            }
            return Hit {
                depth: z,
                u: (u >> 2) & 63,
                edge: (i as u16) * 8 + f,
                face: w as u16,
            };
        }
        let next = i.wrapping_add(inc);
        if f & 1 != 0 && (next ^ i) & 64 != 0 {
            break;
        }
        i = next;
        steps -= 1;
    }
    Hit {
        depth: 4096,
        u: 0,
        edge: 65535,
        face: 0,
    }
}
/// Marge dans la case courante et refus de franchir une arête, même en diagonale.
#[inline(always)]
pub fn slide(map: &Map, x: u16, y: u16, dx: i16, dy: i16, radius: u16) -> (u16, u16) {
    if x >= 16384
        || y >= 16384
        || radius > 127
        || dx.unsigned_abs() > 127
        || dy.unsigned_abs() > 127
    {
        return (x, y);
    }
    let i = index(x, y);
    let mut a = x.wrapping_add(dx as u16);
    let mut b = y.wrapping_add(dy as u16);
    let lx = x & 255;
    let ly = y & 255;
    let w = unsafe { map.get_unchecked(i) };
    if a >= 16384
        || (dx < 0 && lx < radius + (-dx) as u16 && !open(w[3]))
        || (dx > 0 && lx + radius + dx as u16 >= 256 && !open(w[1]))
    {
        a = x;
    }
    let w = unsafe { map.get_unchecked(index(a, y)) };
    if b >= 16384
        || (dy < 0 && ly < radius + (-dy) as u16 && !open(w[2]))
        || (dy > 0 && ly + radius + dy as u16 >= 256 && !open(w[0]))
    {
        b = y;
    }
    (a, b)
}
/// Caméra Q8, cos et sin Q12. Résultat prêt pour projection_batch de IR68 3D.
#[inline(always)]
pub fn camera(dx: i16, dy: i16, c: i16, s: i16) -> [i32; 3] {
    let z = camera_depth(dx, dy, c, s);
    camera_project(dx, dy, c, s, z)
}
/// Permet le rejet par profondeur avant le calcul latéral.
#[inline(always)]
pub fn camera_depth(dx: i16, dy: i16, c: i16, s: i16) -> i16 {
    camera_axis(dx, c) + camera_axis(dy, s)
}
/// Complète un point ayant passé le test de profondeur.
#[inline(always)]
pub fn camera_project(dx: i16, dy: i16, c: i16, s: i16, z: i16) -> [i32; 3] {
    let side = camera_axis(dx, s) - camera_axis(dy, c);
    [(side as i32) * 208, 26624, (z as i32) << 8]
}
#[cfg(not(target_arch = "m68k"))]
extern crate std;
#[cfg(not(target_arch = "m68k"))]
pub mod bake {
    use super::*;
    pub fn ray(angle: u16, col: usize, width: usize, focal: f64) -> Ray {
        let t = (angle as f64) * std::f64::consts::TAU / 256.;
        let k = ((col as f64 + 0.5) - width as f64 / 2.) / focal;
        let dx = ((t.cos() + t.sin() * k) * 256.).round() as i16;
        let dy = ((t.sin() - t.cos() * k) * 256.).round() as i16;
        let step = |v: i16| {
            if v == 0 {
                32000
            } else {
                (65536.0 / (v.abs() as f64)).round().min(32000.) as i16
            }
        };
        Ray {
            dx,
            dy,
            sx: step(dx),
            sy: step(dy),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn border() {
        let m = [[0; 8]; 4096];
        for a in 0..256 {
            assert_eq!(cast(&m, 2, 1, &bake::ray(a, 0, 1, 1.)).face, 0);
        }
    }
    #[test]
    fn four() {
        let mut m = [[0; 8]; 4096];
        m[65] = [2, 4, 6, 8, 0, 0, 0, 0];
        for (a, face) in [(0, 4), (64, 2), (128, 8), (192, 6)] {
            let h = cast(&m, 384, 384, &bake::ray(a, 0, 1, 1.));
            assert_eq!((h.face, h.depth), (face, 128));
        }
    }
    #[test]
    fn door() {
        let mut m = [[0; 8]; 4096];
        m[65][1] = 30;
        m[66][1] = 8;
        let r = bake::ray(0, 0, 1, 1.);
        assert_eq!(cast(&m, 480, 384, &r).face, 30);
        assert_eq!(slide(&m, 480, 384, 64, 0, 44), (480, 384));
        m[65][1] = 32;
        assert_eq!(cast(&m, 480, 384, &r).face, 8);
        assert_eq!(slide(&m, 480, 384, 64, 0, 44), (544, 384));
    }
    #[test]
    fn parallel() {
        let mut m = [[0; 8]; 4096];
        for j in 0..64 {
            m[j * 64 + 12][1] = 2;
        }
        for j in 0..64 {
            let r = bake::ray(0, j, 64, 128. / 3.);
            assert_eq!(cast(&m, 10 * 256 + 128, 28 * 256, &r).depth, 640);
        }
    }
}

#[repr(C)]
pub struct Sight {
    count: u16,
    cells: [u16; 128],
    marks: [u8; 4096],
}
impl Sight {
    pub const fn new() -> Self {
        Self {
            count: 0,
            cells: [0; 128],
            marks: [0; 4096],
        }
    }
    #[inline(always)]
    pub fn clear(&mut self) {
        let mut i = self.count as usize;
        while i != 0 {
            i -= 1;
            unsafe {
                *self
                    .marks
                    .get_unchecked_mut(*self.cells.get_unchecked(i) as usize) = 0;
            }
        }
        self.count = 0;
    }
    #[inline(always)]
    pub fn insert(&mut self, j: usize) {
        if j < 4096 && unsafe { *self.marks.get_unchecked(j) } == 0 && self.count < 128 {
            unsafe {
                *self.marks.get_unchecked_mut(j) = 1;
                *self.cells.get_unchecked_mut(self.count as usize) = j as u16;
            }
            self.count += 1;
        }
    }
    #[inline(always)]
    pub fn iter(&self) -> &[u16] {
        unsafe { self.cells.get_unchecked(..self.count as usize) }
    }
}

/// Cadence moyenne sur écran à 59,185 Hz. La vue coûteuse consomme sa marge sans attente.
#[inline(always)]
pub fn ready(tick: u16, elapsed: u16) -> bool {
    tick & 1 == 0 || elapsed >= 3
}

/// Carré de garde au centre d'une case, en unités Q8, sans produit 32 × 32.
#[inline(always)]
pub fn centered(x: u16, y: u16, half: u16) -> bool {
    half <= 127 && (x & 255).abs_diff(128) <= half && (y & 255).abs_diff(128) <= half
}
/// Poursuite à huit directions. Vitesse par axe en Q8. Le déplacement ne dépasse pas le but.
#[inline(always)]
pub fn chase(from: (u16, u16), to: (u16, u16), speed: i16) -> (i16, i16) {
    let speed = speed.clamp(0, 127);
    let x = (to.0 as i16 - from.0 as i16).clamp(-speed, speed);
    let y = (to.1 as i16 - from.1 as i16).clamp(-speed, speed);
    if x != 0 && y != 0 {
        (x - x / 4, y - y / 4)
    } else {
        (x, y)
    }
}
#[cfg(test)]
mod use_cases {
    use super::*;
    #[test]
    fn no_wrap() {
        let mut m = [[0; 8]; 4096];
        m[64][1] = 14;
        let h = cast(&m, 16380, 128, &bake::ray(0, 0, 1, 1.));
        assert_eq!(h.edge, 65535);
    }
    #[test]
    fn hidden() {
        let mut m = [[0; 8]; 4096];
        m[69][1] = 14;
        let mut s = Sight::new();
        for _ in 0..4 {
            cast_visit(&m, 384, 384, &bake::ray(0, 0, 1, 1.), |i, _| s.insert(i));
        }
        assert_eq!(s.iter(), &[65, 66, 67, 68, 69]);
        s.clear();
        s.insert(69);
        assert_eq!(s.iter(), &[69]);
    }
    #[test]
    fn full() {
        let mut s = Sight::new();
        for i in 0..=4096 {
            s.insert(i);
        }
        assert_eq!(s.iter().len(), 128);
        s.clear();
        assert!(s.iter().is_empty());
    }
    #[test]
    fn steering() {
        assert_eq!(chase((0, 0), (0, 128), 16), (0, 16));
        assert_eq!(chase((44, 44), (0, 128), 16), (-12, 12));
        assert!(centered(256 + 108, 128, 20));
    }
    #[test]
    fn pacing() {
        assert!(ready(0, 2));
        assert!(!ready(1, 2));
        assert!(ready(1, 3));
    }
}

/// Double tampon des listes de sprites. Un index de 0 à 95 par page.
/// Préparer les attributs cachés puis transmettre uniquement les hauteurs au retour vertical.
/// Le premier index de chaque page reste vide.
#[repr(C)]
pub struct Pages {
    pub active: u16,
    pub height: [u16; 96],
}
impl Pages {
    pub const fn new() -> Self {
        Self {
            active: 96,
            height: [0; 96],
        }
    }
    #[inline(always)]
    pub fn back(&self) -> u16 {
        96 - self.active
    }
    #[inline(always)]
    pub fn commit(&mut self, mut address: impl FnMut(u16), mut data: impl FnMut(u16)) {
        address(0x8200 + self.active);
        let mut i = 0;
        while i < 12 {
            data(0);
            data(0);
            data(0);
            data(0);
            data(0);
            data(0);
            data(0);
            data(0);
            i += 1;
        }
        self.active = self.back();
        address(0x8200 + self.active);
        let mut i = 0;
        while i < 96 {
            unsafe {
                data(*self.height.get_unchecked(i));
                data(*self.height.get_unchecked(i + 1));
                data(*self.height.get_unchecked(i + 2));
                data(*self.height.get_unchecked(i + 3));
                data(*self.height.get_unchecked(i + 4));
                data(*self.height.get_unchecked(i + 5));
                data(*self.height.get_unchecked(i + 6));
                data(*self.height.get_unchecked(i + 7));
            }
            i += 8;
        }
    }
}

#[cfg(test)]
mod presentation {
    use super::*;
    #[test]
    fn hidden_page() {
        let mut p = Pages::new();
        for i in 1..96 {
            p.height[i] = i as u16 | 0x180;
        }
        for i in 0..4 {
            let mut a = std::vec::Vec::new();
            let mut d = std::vec::Vec::new();
            let n = p.back();
            p.commit(|x| a.push(x), |y| d.push(y));
            assert_eq!(n, if i % 2 == 0 { 0 } else { 96 });
            assert_eq!(p.active, n);
            assert_eq!(a, [0x8200 + 96 - n, 0x8200 + n]);
            assert_eq!(&d[..96], &[0; 96]);
            assert_eq!(&d[96..], &p.height);
        }
    }
}

/// Distance de contact approchée. Les diagonales pèsent 1,5 par pas.
/// Les deux positions sont bornées à la grille 64 × 64 en Q8.
#[inline(always)]
pub fn distance(a: (u16, u16), b: (u16, u16)) -> u16 {
    let dx = a.0.abs_diff(b.0);
    let dy = a.1.abs_diff(b.1);
    dx.max(dy) + (dx.min(dy) >> 1)
}
#[test]
fn glance() {
    assert_eq!(distance((130, 130), (0, 0)), 195);
    assert_eq!(distance((0, 0), (0, 150)), 150);
}

/// Même produit 16 × 16 que le contrat de visibilité de la bibliothèque 3D.
#[inline(always)]
fn camera_axis(a: i16, b: i16) -> i16 {
    #[cfg(target_arch = "m68k")]
    unsafe {
        extern "C" {
            fn ir68_mul16(x: i32, y: i32) -> i32;
        }
        (ir68_mul16(a as u16 as i32, b as u16 as i32) >> 12) as i16
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        mul_shift::<12>(a, b)
    }
}
pub mod gate;

/// Contact radial sur les coordonnées Q8 déjà bornées à la carte.
/// En cas de chevauchement initial, la séparation doit toujours rester possible.
#[inline(always)]
pub fn approaching(from: (u16,u16), to: (u16,u16), body: (u16,u16), clearance: u16) -> bool {
    let after=distance(body,to);
    after<clearance && after<distance(body,from)
}
#[test]
fn body_is_not_a_tile() {
    assert!(!approaching((241,128),(269,128),(500,128),152));
    assert!(approaching((340,128),(372,128),(500,128),152));
    assert!(!approaching((372,128),(340,128),(500,128),152));
    assert!(!approaching((316,128),(348,128),(500,128),152));
}

#[cfg(not(target_arch="m68k"))]
pub mod navigation;

/// Autorise le dégagement d'une colonne carrée après une téléportation.
/// L'ancienne position doit déjà être dans l'obstacle de la même case.
/// L'axe de plus forte pénétration ne doit pas traverser le centre.
#[inline(always)]
pub fn escaping_column(from:(u16,u16),to:(u16,u16),half:u16)->bool {
    if from.0>=16384 || from.1>=16384 || to.0>=16384 || to.1>=16384 ||
        index(from.0,from.1)!=index(to.0,to.1) || !centered(from.0,from.1,half) {
        return false;
    }
    let dx=(from.0&255) as i16-128;
    let dy=(from.1&255) as i16-128;
    let ex=(to.0&255) as i16-128;
    let ey=(to.1&255) as i16-128;
    let old=dx.abs().max(dy.abs());
    (ex.abs()>old && (dx==0 || (dx^ex)>=0)) ||
    (ey.abs()>old && (dy==0 || (dy^ey)>=0))
}
#[test]
fn exit_after_teleport(){
    assert!(escaping_column((4224,6528),(4192,6528),52));
    assert!(escaping_column((4192,6528),(4160,6528),52));
    assert!(!escaping_column((4160,6528),(4192,6528),52));
    assert!(!escaping_column((4192,6528),(4224,6528),52));
    assert!(!escaping_column((4210,6528),(4250,6528),52));
    assert!(!escaping_column((4224,6528),(4224,6528),52));
    assert!(!escaping_column((4224,6528),(4481,6528),52));
}

pub mod contact;
pub mod areas;
pub mod volley;
pub mod cadence;
pub mod view;
pub mod candidates;
pub mod intersections;
pub mod publication;
pub mod attributes;

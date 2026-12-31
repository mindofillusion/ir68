//! Pose de simulation, caméra optique et découpage horizontal des objets.
use crate::{slide, Map, Placement, WorldPoint, WorldView};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pose {
    pub x: u16,
    pub y: u16,
    pub angle: u8,
}

impl Pose {
    /// Milieu des deux positions déjà résolues par le jeu, en Q8.
    /// Arc court sur 256 caps. En cas de demi-tour exact, sens négatif.
    #[inline(always)]
    pub fn midpoint(self, next: Self) -> Self {
        let half = |a: u16, b: u16| (a & b) + ((a ^ b) >> 1);
        let turn = next.angle.wrapping_sub(self.angle) as i8;
        Self {
            x: half(self.x, next.x),
            y: half(self.y, next.y),
            angle: self.angle.wrapping_add((turn >> 1) as u8),
        }
    }

    /// Recul sur la grille native. Fournir le vecteur Q12 du cap de cette pose.
    #[inline(always)]
    pub fn camera(self, map: &Map, direction: (i16, i16), reach: u8,
                  mul: impl Fn(i32, i32) -> i32) -> Option<Camera> {
        self.camera_with(direction, reach, mul, |dx, dy| {
            let (x, y) = slide(map, self.x, self.y, dx, dy, 1);
            x == self.x.wrapping_add(dx as u16) && y == self.y.wrapping_add(dy as u16)
        })
    }

    /// Essai complet puis dichotomie. Le prédicat porte sur tout le trajet
    /// depuis le joueur et doit rester faux au-delà du premier obstacle.
    #[inline(always)]
    pub fn camera_with(self, (cos, sin): (i16, i16), reach: u8,
                       mul: impl Fn(i32, i32) -> i32,
                       mut clear: impl FnMut(i16, i16) -> bool) -> Option<Camera> {
        if self.x >= 16384 || self.y >= 16384 || reach > 127 ||
           cos.unsigned_abs() > 4096 || sin.unsigned_abs() > 4096 || (cos == 0 && sin == 0) {
            return None;
        }
        let player = WorldPoint { x: self.x, y: self.y };
        let mut eye = player;
        let mut free = 0;
        let mut blocked = reach + 1;
        let mut trial = reach;
        while trial > free {
            let offset = |v: i16| -((mul(v as i32, trial as i32) + 2048) >> 12) as i16;
            let (dx, dy) = (offset(cos), offset(sin));
            let x = self.x.wrapping_add(dx as u16);
            let y = self.y.wrapping_add(dy as u16);
            if x < 16384 && y < 16384 && clear(dx, dy) {
                free = trial;
                eye = WorldPoint { x, y };
            } else {
                blocked = trial;
            }
            trial = (free + blocked) >> 1;
        }
        Some(Camera { view: WorldView { player, eye, cos, sin }, reach: free, angle: self.angle })
    }
}

#[derive(Clone, Copy)]
pub struct Camera {
    pub view: WorldView,
    pub reach: u8,
    angle: u8,
}

impl Camera {
    /// Origine commune des rayons et du cache. Les objets utilisent self.view.
    #[inline(always)]
    pub fn optical(self) -> Pose {
        Pose { x: self.view.eye.x, y: self.view.eye.y, angle: self.angle }
    }
}

/// Colonnes visibles dans [début, fin[. Les deux extensions sont mesurées
/// depuis le pivot projeté. Le centre peut être hors champ ou derrière un pilier.
/// Un mur de même profondeur laisse passer le sprite, comme sur le chemin 68000.
#[inline(always)]
pub fn visible_runs(p: Placement, left: u16, right: u16, width: u16,
                    mut wall_depth: impl FnMut(u16) -> u16,
                    mut emit: impl FnMut(u16, u16)) {
    let edge = |x: i32| x.clamp(0, width as i32) as u16;
    let mut x = edge(p.center.saturating_sub(left as i32));
    let end = edge(p.center.saturating_add(right as i32));
    while x < end {
        if p.depth > wall_depth(x) {
            x += 1;
            continue;
        }
        let first = x;
        x += 1;
        while x < end && p.depth <= wall_depth(x) { x += 1; }
        emit(first, x);
        if x < end { x += 1; }
    }
}

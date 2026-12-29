//! Collision AABB contre une grille. Pas de simulation en pixels Q8.
//! Le corps doit rester sur la même grille après sa création.
use crate::{map::Grid, ONE, TILE};
const CELL: i32 = TILE * ONE;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cell {
    Air,
    Solid,
    OneWay,
    Slope(Slope),
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Contacts {
    pub wall: bool,
    pub ceiling: bool,
    pub ground: bool,
}

/// Surface de sol traversable par le dessous. Les deux valeurs indiquent
/// la distance verticale depuis le haut de la case, aux bords gauche et droit.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Slope {
    left: u8,
    right: u8,
}
impl Slope {
    pub const UP: Self = Self { left: 16, right: 0 };
    pub const DOWN: Self = Self { left: 0, right: 16 };
    pub const fn new(left: u8, right: u8) -> Option<Self> {
        if left > 16 || right > 16 || left == right {
            None
        } else {
            Some(Self { left, right })
        }
    }
    #[inline]
    fn height(self, x: i32) -> i32 {
        let d = self.right as i16 - self.left as i16;
        self.left as i32 * ONE + (crate::fixed::ir68_wide(d, x as i16) >> 4)
    }
}

/// Plateforme à surface supérieure. Une avance par pas, commune à tous les corps.
/// Coordonnées, vitesse et déplacements en pixels Q8, largeur en pixels.
#[derive(Clone, Copy, Debug)]
pub struct Moving {
    previous: [i32; 2],
    current: [i32; 2],
    width: i32,
}
impl Moving {
    pub fn new(origin: [i32; 2], width: u16) -> Option<Self> {
        if width == 0 || !Self::valid(origin) {
            return None;
        }
        Some(Self {
            previous: origin,
            current: origin,
            width: width as i32 * ONE,
        })
    }
    fn valid(p: [i32; 2]) -> bool {
        // LLVM 19 m68k peut combiner deux Scc en 0xff puis comparer
        // le résultat à 1. Isoler chaque axe garde la mise à jour et
        // la valeur de retour de advance en accord.
        #[inline(never)]
        fn within(value: i32) -> bool {
            (-0x1000_0000..=0x1000_0000).contains(&value)
        }
        within(p[0]) && within(p[1])
    }
    pub fn position(&self) -> [i32; 2] {
        self.current
    }
    /// Même phase que le passager, y compris au demi-tour.
    pub fn sample(&self, phase:crate::view::Phase) -> [i32;2] {
        let mut out = [0; 2];
        phase.write_between(&mut out, self.previous, self.current);
        out
    }
    pub fn delta(&self) -> [i32; 2] {
        [
            self.current[0] - self.previous[0],
            self.current[1] - self.previous[1],
        ]
    }
    /// Les deux axes sont acceptés ensemble dans l'intervalle ±2²⁸ en Q8.
    /// En cas de refus, la position reste inchangée et le déplacement devient nul.
    /// Même une plateforme arrêtée doit recevoir `advance([0,0])`.
    pub fn advance(&mut self, delta: [i16; 2]) -> bool {
        self.previous = self.current;
        let next = [
            self.current[0] + delta[0] as i32,
            self.current[1] + delta[1] as i32,
        ];
        if !Self::valid(next) {
            return false;
        }
        self.current = next;
        true
    }
    fn covers(&self, x: i32, w: i32, before: bool) -> bool {
        let left = if before {
            self.previous[0]
        } else {
            self.current[0]
        };
        x < left + self.width && x + w > left
    }
}

/// Mouvement rectiligne aller-retour sur un axe. Les extrémités sont atteintes
/// exactement, même si la vitesse ne divise pas la longueur.
#[derive(Clone)]
pub struct Shuttle {
    platform: Moving,
    axis: usize,
    low: i32,
    high: i32,
    speed: i16,
}
impl Shuttle {
    pub fn new(origin: [i32; 2], width: u16, vertical: bool, end: i32, speed: u16) -> Option<Self> {
        let platform = Moving::new(origin, width)?;
        let axis = vertical as usize;
        let start = origin[axis];
        if start == end || speed == 0 || speed > 32767 || !Moving::valid([end, 0]) {
            return None;
        }
        // Calculer une fois le sens avec des bornes Q8 validées.
        // Le choix couplé de min, max et du signe réutilisait un CCR écrasé.
        let sign = core::hint::black_box((end - start) >> 31);
        let swap = (start ^ end) & sign;
        Some(Self {
            platform,
            axis,
            low: start ^ swap,
            high: end ^ swap,
            speed: ((speed as i32 ^ sign) - sign) as i16,
        })
    }
    pub fn platform(&self) -> Moving {
        self.platform
    }
    pub fn tick(&mut self) -> Moving {
        self.tick_by(self.speed)
    }
    /// Un accumulateur par navette. Partager la position obtenue entre passagers.
    pub fn refresh(&mut self, rate:&mut crate::native::Axis) -> Moving {
        self.tick_by(rate.take(self.speed))
    }
    fn tick_by(&mut self, distance:i16) -> Moving {
        let x = self.platform.current[self.axis];
        let to = (x + distance as i32).clamp(self.low, self.high);
        let mut d = [0; 2];
        d[self.axis] = (to - x) as i16;
        self.platform.advance(d);
        if distance != 0 && (to == self.low || to == self.high) {
            self.speed = -self.speed
        }
        self.platform
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ride {
    pub contacts: Contacts,
    /// Indice dans la liste passée à step_with, valable pour ce pas.
    pub support: Option<usize>,
    /// Une montée forcée a été interrompue par un plafond solide.
    pub crushed: bool,
}

#[derive(Clone)]
pub struct Body<'a> {
    map: Grid<'a, Cell>,
    pos: [i32; 2],
    span: [i32; 2],
    pub velocity: [i16; 2],
}
impl<'a> Body<'a> {
    /// Carré de la vitesse en Q16 pour deux composantes Q8.
    /// Pour un seuil de 3 pixels par pas, comparer à `9u32 << 16`.
    #[inline(always)]
    pub fn speed_squared(&self) -> u32 {
        crate::fixed::squared_len(self.velocity[0], self.velocity[1])
    }

    /// Compare les amplitudes horizontale et verticale, indépendamment du signe.
    /// Zéro indique une diagonale exacte ou l'arrêt. Une valeur positive
    /// indique un déplacement à dominante horizontale.
    #[inline(always)]
    pub fn axis_balance(&self) -> i32 {
        crate::fixed::squared_balance(self.velocity[0], self.velocity[1])
    }

    /// Coin haut gauche en Q8, dimensions entières en pixels. Extérieur solide.
    pub fn spawn(map: Grid<'a, Cell>, pos: [i32; 2], size: [u8; 2]) -> Option<Self> {
        // Conserver deux calculs scalaires. La boucle sur les dimensions et
        // le map de tableau perdaient le second axe avec LLVM 19 m68k.
        let span = [i32::from(size[0]) * ONE, i32::from(size[1]) * ONE];
        let extent = map.pixels();
        #[inline(never)]
        fn fits(start: i32, width: i32, pixels: i32) -> bool {
            width != 0 && start >= 0 && start <= pixels * ONE - width
        }
        if !fits(pos[0], span[0], extent[0]) || !fits(pos[1], span[1], extent[1]) {
            return None;
        }
        let left = pos[0] >> 12;
        let right = ((pos[0] + span[0] - 1) >> 12) + 1;
        let bottom = ((pos[1] + span[1] - 1) >> 12) + 1;
        // Les tests de fin de boucle restent indépendants des tests de
        // collision, même lorsque LLVM 19 affecte les mêmes registres.
        let mut y = pos[1] >> 12;
        while y < bottom {
            let row = map.row(y)?;
            let mut x = left;
            while x < right {
                if matches!(row.get(x as usize)?, Cell::Solid) {
                    return None;
                }
                x = core::hint::black_box(x + 1);
            }
            y = core::hint::black_box(y + 1);
        }
        Some(Self {
            map,
            pos,
            span,
            velocity: [0; 2],
        })
    }
    pub fn position(&self) -> [i32; 2] {
        self.pos
    }
    pub(crate) fn map_size(&self) -> [i32;2] { self.map.pixels() }
    /// Point de suivi sur le sol, au milieu des deux pieds, en Q8.
    pub fn foot_center(&self) -> [i32;2] {
        [self.pos[0] + self.span[0] / 2,self.feet()]
    }
    pub fn pixels(&self) -> [i32; 2] {
        self.pos.map(|v| v >> 8)
    }
    /// Préparer une seule fois après le déplacement, dans le repère du monde.
    #[inline]
    pub fn bounds(&self) -> Bounds {
        Bounds {
            min:self.pos,
            end:[self.pos[0]+self.span[0], self.pos[1]+self.span[1]],
        }
    }

    #[inline]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.bounds().overlaps(&other.bounds())
    }
    /// Chaque frontière traversée est examinée, y compris si le pas dépasse une tuile.
    fn limit(&self, axis: usize, delta: i32, drop: bool) -> Option<i32> {
        if delta == 0 {
            return None;
        }
        let other = 1 - axis;
        let plus = delta > 0;
        let edge = if plus { self.span[axis] - 1 } else { 0 };
        let start = self.pos[axis] + edge;
        let end = (start + delta) >> 12;
        let mut cell = start >> 12;
        while cell != end {
            cell += if plus { 1 } else { -1 };
            let lo = self.pos[other] >> 12;
            let hi = (self.pos[other] + self.span[other] - 1) >> 12;
            for k in lo..(hi + 1) {
                let c = if axis == 0 {
                    self.map.get(cell, k)
                } else {
                    self.map.get(k, cell)
                };
                let blocked = match c {
                    Some(Cell::Air | Cell::Slope(_)) => false,
                    Some(Cell::OneWay) => axis == 1 && plus && !drop,
                    _ => true,
                };
                if blocked {
                    return Some(if plus {
                        cell * CELL - self.span[axis]
                    } else {
                        (cell + 1) * CELL
                    });
                }
            }
        }
        None
    }
    #[inline]
    fn feet(&self) -> i32 {
        self.pos[1] + self.span[1]
    }

    /// Plus haut profil sous la largeur du corps dans l'intervalle fermé.
    /// Les bords de la boîte sont échantillonnés en Q8, sans arrondi au pixel.
    fn ramp(&self, lo: i32, hi: i32) -> Option<i32> {
        self.profile(lo, hi, None)
    }
    fn profile(&self, lo: i32, hi: i32, approach: Option<(i32, i32)>) -> Option<i32> {
        let mut best = None;
        let right = self.pos[0] + self.span[0];
        for row in (lo.saturating_sub(1) >> 12)..((hi >> 12) + 1) {
            for col in (self.pos[0] >> 12)..(((right - 1) >> 12) + 1) {
                if let Some(Cell::Slope(s)) = self.map.get(col, row) {
                    let x = if s.left < s.right { self.pos[0] } else { right };
                    let y = row * CELL + s.height((x - col * CELL).clamp(0, CELL));
                    if let Some((delta, feet)) = approach {
                        // Une surface déjà au-dessus des pieds ne doit pas aspirer
                        // un corps qui traverse la pente par le dessous.
                        let prior = row * CELL + s.height((x - delta - col * CELL).clamp(0, CELL));
                        if prior < feet && y < feet {
                            continue;
                        }
                    }
                    if y >= lo && y <= hi && best.is_none_or(|b| y < b) {
                        best = Some(y)
                    }
                }
            }
        }
        best
    }
    fn support_at_feet(&self, drop: bool) -> bool {
        self.limit(1, 1, drop).is_some() || self.ramp(self.feet(), self.feet()).is_some()
    }
    pub fn grounded(&self) -> bool {
        self.support_at_feet(false)
    }
    pub fn grounded_with(&self, platforms: &[Moving]) -> bool {
        self.grounded()
            || platforms
                .iter()
                .any(|p| p.current[1] == self.feet() && p.covers(self.pos[0], self.span[0], false))
    }

    /// Interroger après le déplacement des plateformes, avant celui du personnage.
    pub fn can_jump(&self, platforms: &[Moving]) -> bool {
        self.grounded() || self.passenger(platforms).is_some()
    }
    fn passenger(&self, platforms: &[Moving]) -> Option<usize> {
        platforms
            .iter()
            .position(|p| p.previous[1] == self.feet() && p.covers(self.pos[0], self.span[0], true))
    }

    /// Avance en s'arrêtant aux frontières de chaque bord. Le rayon de suivi
    /// de pente ne dépasse jamais le déplacement horizontal (45 degrés).
    fn horizontal(&mut self, mut dx: i32, follow: bool, drop: bool) -> bool {
        while dx != 0 {
            let start = self.pos;
            let feet = self.feet();
            let leaving = follow && self.ramp(feet, feet).is_some();
            let tracking = leaving || (follow && self.limit(1, 1, drop).is_some());
            // Les deux bords peuvent avoir des fractions différentes.
            #[inline(never)]
            fn distance(edge: i32, dx: i32) -> i32 {
                if dx > 0 {
                    CELL - (edge & (CELL - 1))
                } else {
                    ((edge - 1) & (CELL - 1)) + 1
                }
            }
            let left = distance(start[0], dx);
            let right = distance(start[0] + self.span[0], dx);
            let stride = dx.abs().min(left).min(right);
            let delta = if dx > 0 { stride } else { -stride };
            if let Some(x) = self.limit(0, delta, drop) {
                self.pos[0] = x;
                return true;
            }

            self.pos[0] += delta;
            if follow {
                let target = self.profile(
                    feet - stride,
                    if tracking { feet + stride } else { feet },
                    Some((delta, feet)),
                );
                if let Some(y) = target {
                    if y < feet {
                        if self.limit(1, y - feet, drop).is_some() {
                            self.pos = start;
                            return true;
                        }
                        self.pos[1] = y - self.span[1];
                    } else {
                        self.pos[1] = self.limit(1, y - feet, drop).unwrap_or(y - self.span[1]);
                    }
                } else if leaving {
                    if let Some(y) = self.limit(1, stride + 1, drop) {
                        self.pos[1] = y;
                    }
                }
            }
            dx -= delta;
        }
        false
    }

    fn vertical(&mut self, dy: i32, drop: bool, hit: &mut Contacts) {
        if dy == 0 {
            return;
        }
        let mut dest = self.limit(1, dy, drop);
        if dy > 0 {
            if let Some(y) = self.ramp(self.feet(), self.feet() + dy) {
                let y = y - self.span[1];
                dest = Some(dest.map_or(y, |old| old.min(y)));
            }
        }
        if let Some(y) = dest {
            self.pos[1] = y;
            if dy > 0 {
                hit.ground = true
            } else {
                hit.ceiling = true
            }
        } else {
            self.pos[1] += dy;
        }
    }

    /// Variante sans plateformes mobiles.
    pub fn step(&mut self, drop: bool) -> Contacts {
        self.resolve(drop, &[], self.velocity[1] < 0).contacts
    }

    /// Ordre du pas : transport éventuel, X du joueur, Y, résolution des surfaces.
    /// Une impulsion vers le haut détache le passager. Les plateformes ne
    /// bloquent ni les côtés ni le dessous. En cas d'écrasement le décor prime.
    pub fn step_with(&mut self, drop: bool, platforms: &[Moving]) -> Ride {
        self.resolve(drop, platforms, self.velocity[1] < 0)
    }

    /// Conserver l'intention de saut si une fraction Q8 devient nulle
    /// au changement de cadence. Le pas PAL conserve son signe initial.
    #[inline(always)]
    pub(crate) fn resolve(&mut self, drop:bool, platforms:&[Moving], jump:bool) -> Ride {
        let mut ride = Ride::default();
        self.write_ride(&mut ride, drop, platforms, jump);
        ride
    }

    // Une sortie explicite évite le dépilage de quatre octets par le
    // retour indirect interne de LLVM 19, y compris depuis Drive::step.
    #[inline(never)]
    fn write_ride(&mut self, ride: &mut Ride, drop: bool, platforms: &[Moving], jump: bool) {
        let initial = self.feet();
        let passenger = if drop || jump {
            None
        } else {
            self.passenger(platforms)
        };
        if let Some(i) = passenger {
            let [dx, dy] = platforms[i].delta();
            ride.contacts.wall = self.horizontal(dx, false, drop);
            if platforms[i].covers(self.pos[0], self.span[0], false) {
                self.vertical(dy, drop, &mut ride.contacts);
                ride.crushed = dy < 0 && ride.contacts.ceiling;
            }
        }
        let blocked = self.horizontal(self.velocity[0] as i32, !jump, drop);
        ride.contacts.wall |= blocked;
        if blocked {
            self.velocity[0] = 0
        }
        let before = self.feet();
        self.vertical(self.velocity[1] as i32, drop, &mut ride.contacts);
        let mut floor = self.feet();
        if !drop && !jump {
            for (i, p) in platforms.iter().enumerate() {
                let old = if Some(i) == passenger {
                    before
                } else {
                    initial
                };
                let start = if Some(i) == passenger {
                    p.current[1]
                } else {
                    p.previous[1]
                };
                if old > start
                    || floor < p.current[1]
                    || !p.covers(self.pos[0], self.span[0], false)
                {
                    continue;
                }
                if ride.support.is_none() || p.current[1] < floor {
                    floor = p.current[1];
                    ride.support = Some(i);
                }
            }
            if ride.support.is_some() {
                self.vertical(floor - self.feet(), drop, &mut ride.contacts);
                if self.feet() != floor {
                    ride.crushed = true;
                    ride.support = None;
                }
            }
        }
        ride.contacts.ground = self.support_at_feet(drop) || ride.support.is_some();
        if (ride.contacts.ground && !jump) || (ride.contacts.ceiling && jump) {
            self.velocity[1] = 0
        }
    }
}
/// Rectangle Q8. Le bord droit et le bord inférieur sont exclus.
/// Un instantané reste valide tant que le corps n'a pas bougé.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Bounds {
    min:[i32;2],
    end:[i32;2],
}

impl Bounds {
    #[inline]
    pub fn overlaps(&self, other:&Self) -> bool {
        self.min[0] < other.end[0] && other.min[0] < self.end[0] &&
        self.min[1] < other.end[1] && other.min[1] < self.end[1]
    }
}

#[derive(Clone,Copy)]
struct Center {
    xy:[i16;2],
    low:[i16;2],
    high:[i16;2],
}

impl Center {
    #[inline]
    fn new(xy:[i16;2], r:i16) -> Self {
        Self {
            xy,
            low:xy.map(|v|v.saturating_sub(r)),
            high:xy.map(|v|v.saturating_add(r)),
        }
    }

    #[inline]
    fn relative(&self, p:[i16;2]) -> [i32;3] {
        [p[0] as i32-self.xy[0] as i32,p[1] as i32-self.xy[1] as i32,0]
    }
}

/// Cible en pixels, partagée par les tirs d'un même pas de simulation.
/// Le rayon inclut celui des tirs. Les limites de sweep restent applicables.
#[derive(Clone,Copy)]
pub struct Disk {
    before:Center,
    after:Center,
    radius:u8,
}

impl Disk {
    pub fn fixed(center:[i16;2], radius:u8) -> Self {
        let c=Center::new(center,radius as i16);
        Self { before:c, after:c, radius }
    }

    pub fn moving(from:[i16;2], to:[i16;2], radius:u8) -> Self {
        Self {
            before:Center::new(from,radius as i16),
            after:Center::new(to,radius as i16),
            radius,
        }
    }

    /// Les deux segments sont linéaires sur le même intervalle de temps.
    /// Les écarts relatifs doivent tenir dans ±1023, leur variation dans ±64.
    #[inline]
    pub fn hits(&self, from:[i16;2], to:[i16;2]) -> bool {
        // Un écart affine strictement hors de la bande du même côté
        // aux deux extrémités ne coupe jamais le disque. Tangence incluse.
        for a in 0..2 {
            if (from[a]<self.before.low[a] && to[a]<self.after.low[a]) ||
               (from[a]>self.before.high[a] && to[a]>self.after.high[a]) {
                return false
            }
        }
        crate::gameplay::sweep(self.before.relative(from),self.after.relative(to),self.radius as i32)
    }
}

/// Balayage dans le repère relatif de la cible. Les bornes de sweep restent applicables.
#[inline]
pub fn hit_disk(a: [i16; 2], b: [i16; 2], radius: u8) -> bool {
    Disk::fixed([0,0],radius).hits(a,b)
}

#[cfg(test)]
mod placement {
    use super::*;

    #[test]
    fn rectangular_body_checks_both_edges() {
        let mut cells = [Cell::Air; 12];
        cells[6] = Cell::Solid;
        let map = Grid::new(4, 3, &cells).unwrap();
        let size = [32, 16];
        let b = Body::spawn(map, [0, 0], size).unwrap();
        assert_eq!(b.bounds().end, [32 * ONE, 16 * ONE]);
        assert!(Body::spawn(map, [1, 1], size).is_none());
        assert!(Body::spawn(map, [32 * ONE, 32 * ONE], size).is_some());
        assert!(Body::spawn(map, [32 * ONE, 32 * ONE + 1], size).is_none());
        assert!(Body::spawn(map, [0, 0], [1, 0]).is_none());
        assert!(Body::spawn(map, [0, 0], [0, 1]).is_none());
    }
}

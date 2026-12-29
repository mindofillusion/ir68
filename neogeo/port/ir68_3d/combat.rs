//! Combat spatial à pas fixe. Axes de translation dans le repère du cockpit.
//! Positions en Q5, vitesses en unités Q5 par mise à jour. Pas d'accès matériel.
use crate::flight::{bound, mul, project_axis, reciprocal, sn};

pub const LIVE: i32 = 0;
pub const WON: i32 = 1;
pub const LOST: i32 = 2;
pub const SHOT: i32 = 1;
pub const HIT: i32 = 2;
pub const LAUNCH: i32 = 4;
pub const STRUCK: i32 = 8;
pub const KILL: i32 = 16;
pub const DODGE: i32 = 32;
pub const WARNING: i32 = 64;
pub const EVADE: i32 = 128;
pub const ROUNDS: i32 = 3;
pub const LOCK: i32 = 32;
pub const COOL: i32 = 9;

/// Amortissement par contre-poussée facultative. Sans assistance, relâcher
/// la commande conserve la vitesse tant que la limite du secteur reste libre.
#[inline(always)]
pub fn thrust(v: i32, axis: i32, limit: i32, acc: i32, assist: i32) -> i32 {
    if axis > 0 {
        return bound(v + acc, -limit, limit);
    }
    if axis < 0 {
        return bound(v - acc, -limit, limit);
    }
    if assist == 0 {
        return v;
    }
    v + bound(-v, -acc, acc)
}
#[inline(always)]
fn direction(k: i32, a: i32, b: i32) -> i32 {
    if k & a != 0 {
        return 1;
    }
    if k & b != 0 {
        return -1;
    }
    0
}
#[inline(always)]
fn approach(speed: i32, error: i32, cap: i32) -> i32 {
    let want = bound(error >> 4, -cap, cap);
    speed + bound(want - speed, -2, 2)
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Duel {
    pub frame: i32,
    pub wave: i32,
    pub result: i32,
    pub events: i32,
    pub x: i32,
    pub y: i32,
    pub depth: i32,
    pub vx: i32,
    pub vy: i32,
    pub vz: i32,
    pub assist: i32,
    pub ex: i32,
    pub ey: i32,
    pub evx: i32,
    pub evy: i32,
    pub range: i32,
    pub dx: i32,
    pub dy: i32,
    pub radius: i32,
    pub shield: i32,
    pub hull: i32,
    pub enemy: i32,
    pub heat: i32,
    pub hot: i32,
    pub cooldown: i32,
    pub beam: i32,
    pub lock: i32,
    pub ammo: i32,
    pub missile: i32,
    pub travel: i32,
    pub timer: i32,
    pub bolt: i32,
    pub aim_x: i32,
    pub aim_y: i32,
    pub flash: i32,
    pub impact: i32,
    pub explosion: i32,
    pub grace: i32,
    pub evasion: i32,
    pub hits: i32,
    pub dodged: i32,
    pub shots: i32,
}
impl Duel {
    pub const fn new() -> Self {
        Self {
            frame: 0,
            wave: 1,
            result: LIVE,
            events: 0,
            x: 0,
            y: 0,
            depth: 260 * 32,
            vx: 0,
            vy: 0,
            vz: 0,
            assist: 1,
            ex: -98 * 32,
            ey: -32 * 32,
            evx: 0,
            evy: 0,
            range: 260,
            dx: -49,
            dy: -16,
            radius: 14,
            shield: 60,
            hull: 100,
            enemy: 100,
            heat: 0,
            hot: 0,
            cooldown: 0,
            beam: 0,
            lock: 0,
            ammo: 3,
            missile: 0,
            travel: 0,
            timer: 112,
            bolt: 0,
            aim_x: 0,
            aim_y: 0,
            flash: 0,
            impact: 0,
            explosion: 0,
            grace: 0,
            evasion: 0,
            hits: 0,
            dodged: 0,
            shots: 0,
        }
    }
    /// Renvoie false pendant une explosion ou une fois la manche terminée.
    #[inline(always)]
    pub fn begin(&mut self) -> bool {
        self.events = 0;
        if self.result != LIVE {
            return false;
        }
        self.frame += 1;
        if self.flash > 0 {
            self.flash -= 1;
        }
        if self.impact > 0 {
            self.impact -= 1;
        }
        if self.beam > 0 {
            self.beam -= 1;
        }
        if self.cooldown > 0 {
            self.cooldown -= 1;
        }
        if self.heat > 0 {
            self.heat -= 1;
        }
        if self.heat <= 28 {
            self.hot = 0;
        }
        if self.grace > 0 {
            self.grace -= 1;
        } else if self.shield < 60 && self.frame & 3 == 0 {
            self.shield += 1;
        }
        if self.explosion != 0 {
            self.explosion -= 1;
            if self.explosion == 0 {
                if self.wave == ROUNDS {
                    self.result = WON;
                    return false;
                }
                self.wave += 1;
                self.enemy = 100;
                self.timer = 96;
                self.ex = if self.wave == 2 { 105 * 32 } else { -108 * 32 };
                self.ey = 32 * 32;
                self.evx = 0;
                self.evy = 0;
                self.evasion = 0;
                self.shield = bound(self.shield + 20, 0, 60);
                self.ammo = bound(self.ammo + 1, 0, 3);
                return true;
            }
            return false;
        }
        true
    }
    #[inline(always)]
    pub fn fly(&mut self, k: i32, edge: i32) {
        if k & 192 == 192 && edge & 192 != 0 {
            self.assist ^= 1;
        }
        let side = direction(k, 8, 4);
        let lift = direction(k, 2, 1);
        let power = if k & 192 == 192 {
            0
        } else {
            direction(k, 128, 64)
        };
        self.vx = thrust(self.vx, side, 96, 7, self.assist);
        self.vy = thrust(self.vy, lift, 80, 6, self.assist);
        self.vz = thrust(self.vz, power, 80, 4, self.assist);
        self.x = bound(self.x + self.vx, -6400, 6400);
        self.y = bound(self.y + self.vy, -3584, 3584);
        self.depth = bound(self.depth + self.vz, 4096, 13568);
        if self.x.abs() == 6400 {
            self.vx = 0;
        }
        if self.y.abs() == 3584 {
            self.vy = 0;
        }
        if self.depth == 4096 || self.depth == 13568 {
            self.vz = 0;
        }
    }
    #[inline(always)]
    pub fn enemy_move(&mut self) {
        let t = self.frame;
        let phase = ((t + self.wave * 64) >> 1) + (t >> 3);
        let mut ax = mul(sn(phase), 13);
        let mut ay = mul(sn((t >> 1) + 97), 6);
        if self.evasion > 0 {
            self.evasion -= 1;
            if self.ex < self.x {
                ax -= 1100
            } else {
                ax += 1100
            }
            if self.ey < self.y {
                ay -= 620
            } else {
                ay += 620
            }
        }
        let max = 24 + (self.wave << 3);
        self.evx = approach(self.evx, ax - self.ex, max);
        self.evy = approach(self.evy, ay - self.ey, max - 9);
        self.ex += self.evx;
        self.ey += self.evy;
        let dist = (self.depth >> 5) + (sn(t >> 1) >> 3);
        self.range = bound(dist, 128, 448);
        let inv = reciprocal(self.range);
        self.dx = project_axis((self.ex - self.x) >> 5, inv);
        self.dy = project_axis((self.ey - self.y) >> 5, inv);
        self.radius = bound((mul(inv, 28) + 256) >> 9, 7, 27);
        let a = self.dx.abs();
        let b = self.dy.abs();
        if a <= self.radius + 14 && b <= self.radius + 9 && self.range < 385 {
            if self.lock < LOCK {
                self.lock += 1;
            }
        } else {
            self.lock = bound(self.lock - 3, 0, LOCK);
        }
    }
    #[inline(always)]
    pub fn damage_enemy(&mut self, damage: i32) {
        self.enemy = bound(self.enemy - damage, 0, 100);
        self.events |= HIT;
        self.flash = 7;
        self.hits += 1;
        if self.enemy == 0 {
            self.events |= KILL;
            self.explosion = 54;
            self.lock = 0;
            self.bolt = 0;
            self.missile = 0;
        } else if self.evasion == 0 {
            self.evasion = 22;
            self.events |= EVADE;
        }
    }
    #[inline(always)]
    pub fn weapons(&mut self, k: i32, edge: i32) {
        if self.missile > 0 {
            self.missile -= 1;
            if self.missile == 0 {
                self.damage_enemy(46);
                if self.enemy == 0 {
                    return;
                }
            }
        }
        if edge & 32 != 0 && self.lock == LOCK && self.ammo > 0 && self.missile == 0 {
            self.travel = 18 + (self.range >> 3);
            self.missile = self.travel;
            self.ammo -= 1;
            self.lock = 0;
            self.events |= LAUNCH;
        }
        if k & 16 != 0 && self.cooldown == 0 && self.hot == 0 {
            self.shots += 1;
            self.cooldown = COOL;
            self.beam = 4;
            self.events |= SHOT;
            self.heat = bound(self.heat + 23, 0, 100);
            if self.heat == 100 {
                self.hot = 1;
            }
            let dx = self.dx.abs();
            let dy = self.dy.abs();
            if dx <= self.radius && dy <= ((self.radius * 3) >> 2) && self.range <= 360 {
                let damage = if self.range <= 204 { 14 } else { 10 };
                self.damage_enemy(damage);
            }
        }
    }
    #[inline(always)]
    pub fn return_fire(&mut self) {
        self.timer -= 1;
        if self.timer == 36 {
            self.events |= WARNING;
        }
        if self.timer == 0 {
            self.timer = 144 - (self.wave << 4);
            self.bolt = 48;
            self.aim_x = self.x + (self.vx << 3);
            self.aim_y = self.y + (self.vy << 3);
        } else if self.bolt > 0 {
            self.bolt -= 1;
            if self.bolt == 0 {
                if (self.aim_x - self.x).abs() > 1000 || (self.aim_y - self.y).abs() > 780 {
                    self.events |= DODGE;
                    self.dodged += 1;
                } else {
                    self.events |= STRUCK;
                    self.impact = 12;
                    self.grace = 166;
                    let damage = 24 + (self.wave << 2);
                    let rest = damage - self.shield;
                    self.shield = bound(self.shield - damage, 0, 60);
                    if rest > 0 {
                        self.hull = bound(self.hull - rest, 0, 100);
                    }
                    if self.hull == 0 {
                        self.result = LOST;
                        self.beam = 0;
                        self.missile = 0;
                    }
                }
            }
        }
    }
    #[inline(always)]
    pub fn tick(&mut self, k: i32, edge: i32) {
        if !self.begin() {
            return;
        }
        self.fly(k, edge);
        self.enemy_move();
        self.weapons(k, edge);
        if self.enemy != 0 {
            self.return_fire();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coast_or_brake() {
        let mut d = Duel::new();
        d.fly(192, 192);
        d.fly(8 | 1 | 64, 8 | 1 | 64);
        let v = (d.vx, d.vy, d.vz);
        assert_eq!(v, (7, -6, -4));
        for _ in 0..15 {
            d.fly(0, 0);
        }
        assert_eq!((d.vx, d.vy, d.vz), v);
        d.fly(192, 192);
        assert_eq!((d.vx, d.vy, d.vz), (0, 0, 0));
    }
    #[test]
    fn boundaries() {
        let mut d = Duel::new();
        for _ in 0..512 {
            d.fly(8 | 2 | 128, 0)
        }
        assert_eq!(
            (d.x, d.y, d.depth, d.vx, d.vy, d.vz),
            (6400, 3584, 13568, 0, 0, 0)
        );
        for _ in 0..512 {
            d.fly(4 | 1 | 64, 0)
        }
        assert_eq!(
            (d.x, d.y, d.depth, d.vx, d.vy, d.vz),
            (-6400, -3584, 4096, 0, 0, 0)
        );
    }
    #[test]
    fn laser() {
        let mut d = Duel::new();
        d.dx = 0;
        d.dy = 0;
        d.range = 361;
        d.weapons(16, 16);
        assert_eq!((d.enemy, d.shots), (100, 1));
        d.range = 202;
        d.weapons(16, 0);
        assert_eq!(d.shots, 1);
        for _ in 0..COOL {
            d.begin();
            d.weapons(16, 0);
        }
        assert_eq!((d.enemy, d.shots), (86, 2));
        d.dx = 50;
        for _ in 0..80 {
            d.begin();
            d.weapons(16, 0);
        }
        assert_eq!(d.hot, 1);
        let shots = d.shots;
        d.begin();
        d.weapons(16, 0);
        assert_eq!(d.shots, shots);
        for _ in 0..100 {
            d.begin();
        }
        assert_eq!((d.heat, d.hot), (0, 0));
    }
    #[test]
    fn missile() {
        let mut d = Duel::new();
        d.weapons(32, 32);
        assert_eq!(d.ammo, 3);
        d.lock = LOCK;
        d.weapons(32, 0);
        assert_eq!(d.missile, 0);
        d.weapons(32, 32);
        assert_eq!(d.ammo, 2);
        for _ in 1..d.travel {
            d.weapons(32, 0);
            assert_eq!(d.enemy, 100);
        }
        d.weapons(0, 0);
        assert_eq!((d.enemy, d.ammo, d.missile), (54, 2, 0));
        d.ammo = 0;
        d.lock = LOCK;
        d.weapons(32, 32);
        assert_eq!(d.missile, 0);
    }
    #[test]
    fn shield_then_hull() {
        let mut d = Duel::new();
        d.shield = 5;
        d.bolt = 1;
        d.return_fire();
        assert_eq!((d.hull, d.shield), (77, 0));
        for _ in 0..166 {
            d.begin();
        }
        assert_eq!(d.shield, 0);
        for _ in 0..4 {
            d.begin();
        }
        assert_eq!(d.shield, 1);
    }
    #[test]
    fn evasive_action() {
        let mut d = Duel::new();
        d.timer = 1;
        d.return_fire();
        for _ in 0..48 {
            d.fly(4, 0);
            d.return_fire();
        }
        assert_eq!((d.shield, d.dodged), (60, 1));
    }
    #[test]
    fn victory_freezes() {
        let mut d = Duel::new();
        for i in 1..=ROUNDS {
            assert_eq!(d.wave, i);
            d.damage_enemy(100);
            assert_eq!(d.events & KILL, KILL);
            for _ in 0..54 {
                d.tick(0, 0)
            }
        }
        assert_eq!(d.result, WON);
        let old = d;
        d.tick(16, 16);
        assert_eq!(old, d);
    }
    #[test]
    fn idle_is_fatal() {
        let mut d = Duel::new();
        for _ in 0..900 {
            d.tick(0, 0);
        }
        assert_eq!((d.result, d.hull, d.frame), (LOST, 0, 800));
    }
}

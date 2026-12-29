//! pad68 — normalisation et affectation des entrées. Aucun accès matériel ici.
#![no_std]
pub mod axis;
pub const PROFILES: u8 = 12;
pub const OFF: u8 = 20;
pub const MAGIC: u8 = 0x35;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Profile {
    pub kind: u8,
    pub flags: u8,
    pub zone: u8,
    pub cx: u8,
    pub cy: u8,
    pub map: [u8; 9],
}
pub const fn limit(k: u8) -> u8 {
    match k {
        1 | 11 => 17,
        4 => 8,
        6..=8 => 12,
        9 => 10,
        _ => 19,
    }
}
#[inline(never)]
fn check<const N: usize>(b: &[u8; N]) -> u16 {
    let mut a = 0u32;
    let mut c = 0u32;
    for &v in &b[..15] {
        a += v as u32;
        c += a;
    }
    ((a << 8) | (c & 255)) as u16
}
impl Profile {
    #[inline(always)]
    pub const fn preset(kind: u8) -> Self {
        let map = match kind {
            2 => [0, 1, 2, 3, 9, 10, 11, 12, 8],
            5 => [0, 1, 2, 3, 15, 16, 17, 18, 8],
            9 => [0, 1, 2, 3, 4, 5, 9, 10, 8],
            _ => [0, 1, 2, 3, 4, 5, 6, 7, 8],
        };
        Self {
            kind,
            flags: 0,
            zone: match kind {
                3 | 4 => 2,
                6..=8 => 16,
                _ => 0,
            },
            cx: 128,
            cy: 128,
            map,
        }
    }
    #[inline(always)]
    pub fn valid(&self) -> bool {
        if self.kind >= PROFILES || self.flags > 7 || self.zone > 63 {
            return false;
        }
        let mut used = 0i32;
        for &m in &self.map {
            if m == OFF {
                continue;
            }
            if m > limit(self.kind) || used & (1 << m) != 0 {
                return false;
            }
            used |= 1 << m;
        }
        true
    }
    #[inline(always)]
    pub fn wire(&self) -> [u8; 17] {
        let mut b = [0; 17];
        b[0] = MAGIC;
        b[1] = self.kind;
        b[2] = self.flags;
        b[3] = self.zone;
        b[4] = self.cx;
        b[5] = self.cy;
        for i in 0..9 {
            b[6 + i] = self.map[i];
        }
        let v = check(&b);
        b[15] = (v >> 8) as u8;
        b[16] = v as u8;
        b
    }
    #[inline(always)]
    pub fn checked(b: &[u8; 17]) -> bool {
        b[0] == MAGIC && check(b) == ((b[15] as u16) << 8 | b[16] as u16)
    }
    #[inline(always)]
    pub fn parse(b: &[u8; 17]) -> Option<Self> {
        let mut p = Self {
            kind: b[1],
            flags: b[2],
            zone: b[3],
            cx: b[4],
            cy: b[5],
            map: [0; 9],
        };
        for i in 0..9 {
            p.map[i] = b[6 + i];
        }
        if b[0] != MAGIC || !p.valid() {
            return None;
        }
        if check(b) != ((b[15] as u16) << 8 | b[16] as u16) {
            return None;
        }
        Some(p)
    }
    #[inline(always)]
    pub fn assign(&mut self, action: usize, source: u8) -> bool {
        if action >= 9 || (source != OFF && source > limit(self.kind)) {
            return false;
        }
        // Une entrée physique ne doit pas déclencher deux commandes simultanées.
        let old = unsafe { *self.map.get_unchecked(action) };
        if source != OFF {
            for item in &mut self.map {
                if *item == source {
                    *item = old;
                }
            }
        }
        unsafe {
            *self.map.get_unchecked_mut(action) = source;
        }
        true
    }
    #[inline(always)]
    pub fn remap(&self, buttons: i32) -> i32 {
        let mut key = 0;
        let mut output = 1;
        for &b in &self.map {
            if b < OFF && buttons & (1i32 << (b & 31)) != 0 {
                key |= output
            }
            output += output;
        }
        if key & 3 == 3 {
            key &= !3
        }
        if key & 12 == 12 {
            key &= !12
        }
        let x = ((key >> 2) | (key >> 3)) & self.flags as i32 & 1;
        let y = (key | (key << 1)) & self.flags as i32 & 2;
        key ^= (x << 2) | (x << 3) | y | (y >> 1);
        if self.flags & 4 != 0 {
            const MASK: [i32; 4] = [-1, -13, -13, -13];
            key &= unsafe { core::ptr::read_volatile(MASK.as_ptr().add((key & 3) as usize)) };
        }
        key
    }
}
/// Boutons actifs à 1 après lecture des registres, valeurs des axes brutes.
#[derive(Clone, Copy, Default)]
pub struct Sample {
    pub p1: i32,
    pub p2: i32,
    pub sys: i32,
    pub x: i32,
    pub y: i32,
    pub gas: i32,
    pub brake: i32,
    pub panel: i32,
}
#[derive(Clone, Copy, Debug)]
pub struct Decoder {
    lastx: i32,
    lasty: i32,
    rx: i32,
    ry: i32,
    ready: i32,
}
impl Decoder {
    pub const fn new() -> Self {
        Self {
            lastx: 0,
            lasty: 0,
            rx: 0,
            ry: 0,
            ready: 0,
        }
    }
    #[inline(always)]
    pub fn decode(&mut self, p: &Profile, s: Sample) -> i32 {
        let start = (s.sys & 1) << 8;
        let second = (s.sys & 4) << 6;
        let extra = ((s.p2 & 255) << 9) | (second << 9) | ((s.sys & 2) << 17) | ((s.sys & 8) << 16);
        let pad = (s.p1 & 255) | start;
        let zon = p.zone as i32;
        let mut mask = match p.kind {
            0 | 2 | 10 => pad | extra,
            1 | 11 => (s.p2 & 255) | second | ((s.p1 & 255) << 9) | (start << 9),
            3 | 4 => {
                let mut bits = if p.kind == 3 {
                    (pad & (!140)) | ((pad & 128) >> 3) | extra
                } else {
                    (s.p2 & 240) | start
                };
                if self.ready != 0 {
                    bits |= pulse(&mut self.rx, wrap(s.x - self.lastx), zon, 4, 8);
                    if p.kind == 4 {
                        bits |= pulse(&mut self.ry, wrap(s.y - self.lasty), zon, 1, 2);
                    }
                }
                bits
            }
            5 => s.panel | start,
            6..=8 => {
                let mut bits = start | (s.p2 & 240) | ((s.p2 & 15) << 9);
                bits |= axis(s.x - p.cx as i32, zon, 4, 8);
                if p.kind == 6 {
                    bits &= !48;
                    if s.gas > zon {
                        bits |= 16
                    }
                    if s.brake > zon {
                        bits |= 32
                    }
                } else {
                    bits |= axis(s.y - p.cy as i32, zon, 1, 2);
                }
                bits
            }
            9 => {
                let mut bits = pad;
                if self.ready != 0 && s.x < 12 && self.lastx < 12 {
                    let d = s.x - self.lastx;
                    if d == 1 || d == -11 {
                        bits |= 1024
                    } else if d == -1 || d == 11 {
                        bits |= 512
                    }
                }
                bits
            }
            _ => 0,
        };
        self.lastx = s.x;
        self.lasty = s.y;
        self.ready = 1;
        if p.kind == 4 {
            mask &= 0x1ff;
        }
        mask
    }
}
#[inline(always)]
fn wrap(d: i32) -> i32 {
    ((d + 128) & 255) - 128
}
#[inline(always)]
fn axis(value: i32, zone: i32, lo: i32, hi: i32) -> i32 {
    (lo & ((value + zone) >> 31)) | (hi & ((zone - value) >> 31))
}
#[inline(always)]
fn pulse(acc: &mut i32, delta: i32, zone: i32, lo: i32, hi: i32) -> i32 {
    if delta == -128 {
        *acc = 0;
        return 0;
    }
    *acc += delta;
    let v = axis(*acc, zone, lo, hi);
    if v != 0 {
        *acc = 0;
    }
    v
}
/// Fronts des touches logiques, à mettre à jour une fois par image.
#[derive(Clone, Copy, Default)]
pub struct Buttons {
    pub held: i32,
    pub pressed: i32,
    pub released: i32,
}
impl Buttons {
    #[inline(always)]
    pub fn update(&mut self, k: i32) {
        self.pressed = k & !self.held;
        self.released = self.held & !k;
        self.held = k;
    }
}
/// Trois positions simultanées en pleine résolution. None si le pont est absent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drive {
    pub steering: u8,
    pub accelerator: u8,
    pub brake: u8,
}
impl Sample {
    #[inline(always)]
    pub fn drive(&self) -> Option<Drive> {
        if self.panel != 0x6835 {
            return None;
        }
        Some(Drive {
            steering: self.x as u8,
            accelerator: self.gas as u8,
            brake: self.brake as u8,
        })
    }
}
/// Conversion optionnelle en pas de vitesse pour une application à commandes discrètes.
#[derive(Default)]
pub struct Throttle(i32);
impl Throttle {
    pub const fn new() -> Self {
        Self(0)
    }
    #[inline(always)]
    pub fn step(&mut self, gas: i32, brake: i32, dead: i32) -> i32 {
        let d = (if gas > dead { gas } else { 0 }) - (if brake > dead { brake } else { 0 });
        self.0 = if d > 0 {
            self.0.max(0) + d
        } else if d < 0 {
            self.0.min(0) + d
        } else {
            0
        };
        if self.0 >= 255 {
            self.0 -= 255;
            1
        } else if self.0 <= -255 {
            self.0 += 255;
            -1
        } else {
            0
        }
    }
}
#[cfg(test)]
mod tests;

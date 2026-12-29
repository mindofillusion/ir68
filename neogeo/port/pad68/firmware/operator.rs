//! Superviseur pad68 pour le firmware IR68, appelé avant INIT_RUST.
use core::ptr::{read_volatile, write_volatile};
use pad68::{Decoder, Profile, OFF, PROFILES};
#[path = "bus.rs"]
mod bus;
static mut POWER: pad68::Throttle = pad68::Throttle::new();
static mut ACTIVE: Profile = Profile::preset(0);
static mut DRAFT: Profile = Profile::preset(0);
static mut FILTER: Decoder = Decoder::new();
static mut CURSOR: i32 = 0;
static mut OLD: i32 = 0;
static mut HOLD: i32 = 0;
static mut ARMED: i32 = 0;
static mut BLOCK: i32 = 0;
static mut CLASSIC: i32 = 1;
static mut CHANGED: i32 = 1;
#[inline(always)]
unsafe fn peek(p: usize) -> i32 {
    read_volatile(p as *const u8) as i32
}
#[inline(always)]
unsafe fn log(i: usize, k: i32) {
    write_volatile((0x100400 as *mut u16).add(i), k as u16);
}
#[inline(always)]
unsafe fn cell(i: usize, k: i32) {
    write_volatile((0x107000 as *mut u16).add(i), k as u16);
}
#[inline(never)]
unsafe fn txt(x: usize, y: usize, color: i32, t: &[u8]) {
    let mut i = (y << 5) + (y << 3) + x;
    for &b in t {
        cell(i, b as i32 + color);
        i += 1;
    }
}
const W: i32 = 0xc000;
const G: i32 = 0x9000;
const C: i32 = 0xa000;
const A: i32 = 0xb000;
#[inline(always)]
fn digit(n: i32) -> i32 {
    let k = n & 15;
    if k > 9 {
        55 + k
    } else {
        48 + k
    }
}
#[inline(never)]
unsafe fn hex(i: usize, v: i32, color: i32) {
    cell(i, color + digit(v >> 4));
    cell(i + 1, color + digit(v));
}
#[inline(never)]
unsafe fn number(x: usize, y: usize, n: i32) {
    let i = (y << 5) + (y << 3) + x;
    let h = ir68_3d::flight::mul(n, 5243) >> 19;
    let r = n - ir68_3d::flight::mul(h, 100);
    let t = ir68_3d::flight::mul(r, 3277) >> 15;
    cell(i, W + 48 + h);
    cell(i + 1, W + 48 + t);
    cell(i + 2, W + 48 + r - ir68_3d::flight::mul(t, 10));
}
#[inline(never)]
unsafe fn flag(y: usize, mask: u8) {
    if DRAFT.flags & mask != 0 {
        txt(23, y, G, b"OUI")
    } else {
        txt(23, y, W, b"NON")
    }
}
#[inline(never)]
fn name(k: u8) -> &'static [u8] {
    match k {
        0 => b"STICK P1",
        1 => b"STICK P2",
        2 => b"DOUBLE STICK",
        3 => b"CADRAN SNK",
        4 => b"TRACKBALL",
        5 => b"MAHJONG",
        6 => b"VOLANT + PED.",
        7 => b"MANCHE XY",
        8 => b"PISTOLET XY",
        9 => b"ROTATIF 12",
        10 => b"MULTI P3",
        _ => b"MULTI P4",
    }
}
#[inline(never)]
fn source(kind: u8, k: u8) -> &'static [u8] {
    if k == OFF {
        return b"AUCUNE";
    }
    if k == 8 {
        return b"START";
    }
    if kind == 5 {
        return match k {
            0 => b"A",
            1 => b"B",
            2 => b"C",
            3 => b"D",
            4 => b"E",
            5 => b"F",
            6 => b"G",
            7 => b"H",
            9 => b"I",
            10 => b"J",
            11 => b"K",
            12 => b"L",
            13 => b"M",
            14 => b"N",
            15 => b"PON",
            16 => b"CHI",
            17 => b"KAN",
            18 => b"RON",
            _ => b"REACH",
        };
    }
    if kind == 6 {
        match k {
            4 => return b"ACCELERATEUR",
            5 => return b"FREIN",
            _ => {}
        }
    }
    if kind == 9 && k == 9 {
        return b"ROT GAUCHE";
    }
    if kind == 9 && k == 10 {
        return b"ROT DROITE";
    }
    if kind >= 6 && kind <= 8 && k >= 9 {
        return match k {
            9 => b"AUX 1",
            10 => b"AUX 2",
            11 => b"AUX 3",
            _ => b"AUX 4",
        };
    }
    match k {
        0 => b"HAUT",
        1 => b"BAS",
        2 => b"GAUCHE",
        3 => b"DROITE",
        4 => b"A",
        5 => b"B",
        6 => b"C",
        7 => b"D",
        9 => b"J2 HAUT",
        10 => b"J2 BAS",
        11 => b"J2 GAUCHE",
        12 => b"J2 DROITE",
        13 => b"J2 A",
        14 => b"J2 B",
        15 => b"J2 C",
        16 => b"J2 D",
        17 => b"J2 START",
        18 => b"SELECT 1",
        _ => b"SELECT 2",
    }
}
#[inline(never)]
unsafe fn redraw(single: i32) {
    let c = CURSOR;
    let r = if c < 6 { c + 4 } else { c + 5 };
    for y in 4..23 {
        let i = y * 40 + 2;
        cell(i, 0);
    }
    cell(r as usize * 40 + 2, A + 88);
    for y in 11..20 {
        for x in 23..36 {
            cell(y * 40 + x, 0);
        }
    }
    txt(2, 26, W, b"                                    ");
    if DRAFT.kind == 6 {
        txt(2, 26, C, b"VOL     GAZ     FREIN");
    }
    txt(23, 4, W, b"              ");
    txt(23, 4, A, name(DRAFT.kind));
    number(23, 5, DRAFT.zone as i32);
    flag(6, 1);
    flag(7, 2);
    flag(8, 4);
    number(23, 9, DRAFT.cx as i32);
    number(28, 9, DRAFT.cy as i32);
    for i in 0..9 {
        let k = DRAFT.map[i];
        txt(
            23,
            11 + i,
            if c == 6 + i as i32 { A } else { W },
            source(DRAFT.kind, k),
        );
    }
    let raw = (*core::ptr::addr_of!(DRAFT)).wire();
    for j in 0..17 {
        hex(25 * 40 + 3 + j * 2, raw[j] as i32, C);
    }
    if single != 0 {
        txt(2, 27, C, b"START BREF / LIGNE   LONG / MODIFIER");
        txt(2, 28, W, b"MAINTENIR SUR APPLIQUER OU ANNULER");
    }
}
static ZONES: [u8; 12] = [0, 0, 0, 2, 2, 0, 16, 16, 16, 0, 0, 0];
#[inline(never)]
unsafe fn change(dir: i32, mode: i32) -> i32 {
    let c = CURSOR;
    let p = &mut *core::ptr::addr_of_mut!(DRAFT);
    if c == 0 {
        let k = p.kind as i32 + dir;
        *p = Profile::preset(if k < 0 {
            PROFILES - 1
        } else if k >= PROFILES as i32 {
            0
        } else {
            k as u8
        });
        p.zone = read_volatile(ZONES.as_ptr().add(p.kind as usize));
    } else if c == 1 {
        p.zone = ((p.zone as i32 + dir) & 63) as u8;
    } else if c == 2 {
        p.flags ^= 1;
    } else if c == 3 {
        p.flags ^= 2;
    } else if c == 4 {
        p.flags ^= 4;
    } else if c == 5 {
        if p.kind >= 6 && p.kind <= 8 {
            let sample = bus::acquire(p, bus::one(), bus::sys());
            p.cx = sample.x as u8;
            if p.kind != 6 {
                p.cy = sample.y as u8;
            }
        }
    } else if c <= 14 {
        let i = (c - 6) as usize;
        let old = *p.map.get_unchecked(i);
        let hi = pad68::limit(p.kind);
        let v = if dir > 0 {
            if old == OFF {
                0
            } else if old >= hi {
                OFF
            } else {
                old + 1
            }
        } else if old == OFF {
            hi
        } else if old == 0 {
            OFF
        } else {
            old - 1
        };
        p.assign(i, v);
    } else if mode != 0 {
        if c == 15 {
            *p = Profile::preset(0);
        } else if c == 16 {
            ACTIVE = *p;
            return 1;
        } else {
            return 2;
        }
    }
    FILTER = Decoder::new();
    CHANGED = 1;
    0
}
#[inline(never)]
unsafe fn control(single: i32) -> i32 {
    let pressed = (bus::sys() & 1) == 0;
    let input = if single != 0 { 0 } else { bus::one() ^ 255 };
    let down = input & !OLD;
    OLD = input;
    if ARMED == 0 {
        if !pressed {
            ARMED = 1;
        }
        return 0;
    }
    let mut next = down & 2;
    let mut select = down & 16;
    if pressed {
        if HOLD < 120 {
            HOLD += 1;
        }
        return 0;
    }
    if HOLD > 0 {
        if HOLD >= 24 {
            select = 16;
        } else {
            next = 2;
        }
        HOLD = 0;
    }
    if down & 32 != 0 {
        return 2;
    }
    if next != 0 {
        CURSOR = if CURSOR >= 17 { 0 } else { CURSOR + 1 };
        CHANGED = 1;
    } else if down & 1 != 0 {
        CURSOR = if CURSOR == 0 { 17 } else { CURSOR - 1 };
        CHANGED = 1;
    } else if select != 0 {
        return change(1, 1);
    } else if down & 4 != 0 {
        return change(-1, 0);
    } else if down & 8 != 0 {
        return change(1, 0);
    }
    0
}
#[inline(never)]
unsafe fn classic() -> bool {
    if ACTIVE.kind != 0 || ACTIVE.flags != 0 {
        return false;
    }
    let m = &(*core::ptr::addr_of!(ACTIVE)).map;
    (m[0]
        | (m[1] ^ 1)
        | (m[2] ^ 2)
        | (m[3] ^ 3)
        | (m[4] ^ 4)
        | (m[5] ^ 5)
        | (m[6] ^ 6)
        | (m[7] ^ 7)
        | (m[8] ^ 8))
        == 0
}
#[inline(never)]
unsafe fn read_config() {
    let b = &*(0xff008 as *const [u8; 17]);
    if Profile::checked(b) {
        core::ptr::copy_nonoverlapping(
            b.as_ptr().add(1),
            core::ptr::addr_of_mut!(ACTIVE).cast::<u8>(),
            14,
        );
        if validate(&*core::ptr::addr_of!(ACTIVE)) {
            return;
        }
    }
    ACTIVE = Profile::preset(0);
}
#[inline(never)]
fn validate(p: &Profile) -> bool {
    p.valid()
}
#[inline(never)]
unsafe fn decode(p: &Profile, s: &pad68::Sample) -> i32 {
    (*core::ptr::addr_of_mut!(FILTER)).decode(p, *s)
}
#[inline(never)]
fn map(p: &Profile, k: i32) -> i32 {
    p.remap(k)
}
#[no_mangle]
pub unsafe extern "C" fn ir68_panel() -> i32 {
    let mode = read_volatile(0x100240 as *const u16) as i32;
    if mode == 0 {
        HORIZONTAL = 256;
        VERTICAL = 256;
        read_config();
        DRAFT = ACTIVE;
        CLASSIC = if classic() { 1 } else { 0 };
        FILTER = Decoder::new();
        BLOCK = 0;
        ARMED = 0;
        CHANGED = 1;
        HOLD = 0;
        OLD = 0;
        CURSOR = 0;
        log(0, 0);
        return 0;
    }
    let exit = control(mode - 1);
    if exit != 0 {
        CLASSIC = if classic() { 1 } else { 0 };
        FILTER = Decoder::new();
        BLOCK = 1;
        log(0, 0);
        log(1, exit);
        return 1;
    }
    let sample = bus::acquire(&*core::ptr::addr_of!(DRAFT), bus::one(), bus::sys());
    let b = decode(&*core::ptr::addr_of!(DRAFT), &sample);
    let k = map(&*core::ptr::addr_of!(DRAFT), b);
    if CHANGED != 0 {
        redraw(mode - 1);
        CHANGED = 0;
    }
    if DRAFT.kind == 6 {
        number(6, 26, sample.x);
        number(14, 26, sample.gas);
        number(24, 26, sample.brake);
        if sample.panel == 0x6835 {
            txt(29, 26, G, b"OK      ")
        } else {
            txt(29, 26, A, b"ABSENT  ")
        }
    }
    let i = 23 * 40;
    hex(i + 5, sample.p1, W);
    hex(i + 11, sample.p2, W);
    hex(i + 16, sample.x, W);
    hex(i + 21, sample.y, W);
    cell(i + 28, G + digit(k >> 8));
    hex(i + 29, k, G);
    log(0, 0x6835);
    log(1, CURSOR);
    log(2, DRAFT.kind as i32);
    log(3, k);
    log(4, read_volatile(0x100240 as *const u16) as i32);
    log(5, DRAFT.zone as i32);
    log(6, DRAFT.flags as i32);
    log(7, DRAFT.cx as i32);
    log(8, DRAFT.cy as i32);
    0
}
// Une commande remappée sur un bouton garde sa pleine amplitude.
// Les signes sont décidés par les directions logiques après inversion.
static mut HORIZONTAL: i32 = 256;
static mut VERTICAL: i32 = 256;
#[inline(always)]
pub unsafe fn horizontal() -> i32 {
    HORIZONTAL
}
#[inline(always)]
pub unsafe fn vertical() -> i32 {
    VERTICAL
}
#[inline(never)]
fn axis(raw: i32, center: i32, dead: i32) -> i32 {
    pad68::axis::magnitude(raw as u8, center as u8, dead as u8)
}
#[inline(never)]
unsafe fn scale(p: &Profile, s: &pad68::Sample) {
    let zone = p.zone as i32;
    if (p.map[2] == 2 && p.map[3] == 3) || (p.map[2] == 3 && p.map[3] == 2) {
        HORIZONTAL = axis(s.x, p.cx as i32, zone);
    }
    if p.kind == 7 && ((p.map[0] == 0 && p.map[1] == 1) || (p.map[1] == 0 && p.map[0] == 1)) {
        VERTICAL = axis(s.y, p.cy as i32, zone);
    }
    log(16, HORIZONTAL);
    log(17, VERTICAL);
}

#[inline(never)]
pub unsafe fn keys() -> i32 {
    let pad = peek(0x100230);
    let sys = peek(0x100231);
    let mut k = if CLASSIC != 0 {
        (255 ^ pad) | (((!sys) & 1) << 8)
    } else {
        let p = &*core::ptr::addr_of!(ACTIVE);
        let sample = bus::acquire(p, pad, sys);
        let bits = decode(p, &sample);
        let mut logical = map(p, bits);
        if p.kind == 6 || p.kind == 7 {
            scale(p, &sample);
        }
        if p.kind == 6 {
            log(12, sample.panel);
            log(13, sample.x);
            log(14, sample.gas);
            log(15, sample.brake);
            if (p.map[4] == 4 && p.map[5] == 5) || (p.map[4] == 5 && p.map[5] == 4) {
                let step =
                    (*core::ptr::addr_of_mut!(POWER)).step(sample.gas, sample.brake, p.zone as i32);
                let v = if p.map[4] == 5 { -step } else { step };
                logical = (logical & !48)
                    | if v > 0 {
                        16
                    } else if v < 0 {
                        32
                    } else {
                        0
                    };
            }
        }
        logical
    };
    if BLOCK != 0 {
        if pad == 255 && sys & 1 != 0 || (k == 0 && sys & 1 != 0) {
            BLOCK = 0;
        }
        k = 0;
    }
    log(10, k);
    log(11, ACTIVE.kind as i32);
    k
}

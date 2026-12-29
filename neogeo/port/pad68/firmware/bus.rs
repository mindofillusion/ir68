//! Adaptateur de bus. Un seul pilote est autorisé à piloter REG_POUTPUT.
//! Le lecteur des boutons système est indépendant du profil actif.
use core::ptr::{read_volatile, write_volatile};
use pad68::{Profile, Sample};
#[inline(always)]
unsafe fn read(addr: usize) -> i32 {
    read_volatile(addr as *const u8) as i32
}
#[inline(always)]
unsafe fn bank(n: u8) {
    write_volatile(0x380001 as *mut u8, n);
    // Lecture de stabilisation, sans acquittement ni action sur le monnayeur.
    let _ = read(0x380000);
}
#[inline(always)]
pub unsafe fn sys() -> i32 {
    read(0x380000)
}
#[inline(never)]
pub unsafe fn one() -> i32 {
    read(0x300000)
}
#[inline(always)]
unsafe fn two() -> i32 {
    read(0x340000)
}
#[inline(never)]
unsafe fn sample(dst: &mut Sample, p: &Profile, r1: i32, status: i32) {
    let mut s = Sample {
        p1: 255 ^ r1,
        p2: 255 ^ two(),
        sys: (!status) & 15,
        x: 0,
        y: 0,
        gas: 0,
        brake: 0,
        panel: 0,
    };
    match p.kind {
        3 => {
            bank(0);
            s.x = one();
            bank(1);
            s.p1 = 255 ^ one();
            s.p2 = 255 ^ two();
            bank(0);
        }
        4 => {
            bank(0);
            s.x = one();
            s.p2 = 255 ^ two();
            bank(1);
            s.y = one();
            bank(0);
        }
        5 => {
            bank(1);
            let a = (!one()) & 127;
            bank(2);
            let b = (!one()) & 127;
            bank(4);
            let c = (!one()) & 31;
            bank(0);
            s.panel = a | ((b & 1) << 7) | ((b & 126) << 8) | (c << 15);
        }
        6 => {
            bank(4);
            let h = one();
            bank(5);
            let l = one();
            if h == 0x68 && l == 0x35 {
                s.panel = 0x6835;
                bank(1);
                s.x = one();
                bank(2);
                s.gas = one();
                bank(3);
                s.brake = one();
            } else {
                s.x = p.cx as i32;
                s.p2 = 0;
            }
            bank(0);
        }
        7..=8 => {
            bank(0);
            s.x = one();
            s.p2 = 255 ^ two();
            bank(1);
            s.y = one();

            bank(0);
        }
        9 => {
            s.x = two();
        }
        10 | 11 => {
            bank(1);
            s.p1 = 255 ^ one();
            s.p2 = 255 ^ two();
            s.sys = (!sys()) & 15;
            bank(0);
        }
        _ => {}
    }
    *dst = s;
}
#[inline(always)]
pub unsafe fn acquire(p: &Profile, r1: i32, status: i32) -> Sample {
    let mut s = Sample::default();
    sample(&mut s, p, r1, status);
    s
}

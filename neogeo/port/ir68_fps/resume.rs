//! Code manuel de départ, 20 symboles en base 32, sans stockage externe.
//! Les deux sommes servent à déceler des erreurs de copie.
use crate::progress::Loadout;
pub const ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";
pub type Code = [u8; 20];

#[inline(always)]
fn sums(code: &Code) -> (u8, u8) {
    let (mut a, mut b) = (0u16, 0u16);
    let mut i = 0;
    while i < 18 {
        a += unsafe { *code.get_unchecked(i) } as u16;
        b += a;
        i += 1;
    }
    ((a & 31) as u8, (b & 31) as u8)
}

/// Numéro de carte de 0 à 31, santé et munitions dans 0..=1023.
/// Le stock zéro et le bit zéro sont réservés aux mains vides.
#[inline(always)]
pub fn write(level: u16, entry: &Loadout<7>, code: &mut Code) -> bool {
    if level > 31
        || entry.health == 0
        || entry.health > 1023
        || entry.selected > 6
        || entry.parts > 7
        || entry.unlocked & !126 != 0
        || entry.stock[0] != 0
        || (entry.selected != 0 && entry.unlocked & (1 << entry.selected) == 0)
    {
        return false;
    }
    code[0] = level as u8;
    code[1] = (entry.health >> 5) as u8;
    code[2] = (entry.health & 31) as u8;
    code[3] = entry.selected as u8 + 8;
    code[4] = entry.parts as u8 + ((entry.unlocked >> 6) as u8) * 8;
    code[5] = ((entry.unlocked >> 1) & 31) as u8;
    let mut i = 1usize;
    while i <= 6 {
        let v = unsafe { *entry.stock.get_unchecked(i) };
        if v > 1023 {
            return false;
        }
        unsafe {
            *code.get_unchecked_mut(4 + i * 2) = (v >> 5) as u8;
            *code.get_unchecked_mut(5 + i * 2) = (v & 31) as u8;
        }
        i += 1;
    }
    (code[18], code[19]) = sums(code);
    true
}

/// Décode dans une variable temporaire. Une erreur laisse la destination intacte.
/// Les limites propres au scénario se vérifient ensuite avant d'accepter l'entrée.
#[inline(always)]
pub fn read(code: &Code, level: &mut u16, entry: &mut Loadout<7>) -> bool {
    let mut i = 0;
    while i < 20 {
        if unsafe { *code.get_unchecked(i) } > 31 {
            return false;
        }
        i += 1;
    }
    if sums(code) != (code[18], code[19]) || code[3] < 8 || code[3] > 14 || code[4] > 15 {
        return false;
    }
    let gun = (code[3] - 8) as u16;
    let flags = (code[5] as u16) * 2 + ((code[4] & 8) as u16) * 8;
    let health = (code[1] as u16) * 32 + code[2] as u16;
    if health == 0 || (gun != 0 && flags & (1 << gun) == 0) {
        return false;
    }
    *level = code[0] as u16;
    entry.health = health;
    entry.selected = gun;
    entry.unlocked = flags;
    entry.parts = (code[4] & 7) as u16;
    // Indices constants pour éviter la perte de l'index de pile sur LLVM m68k.
    macro_rules! pair {
        ($i:literal) => {
            (code[$i] as u16) * 32 + code[$i + 1] as u16
        };
    }
    entry.stock = [
        0,
        pair!(6),
        pair!(8),
        pair!(10),
        pair!(12),
        pair!(14),
        pair!(16),
    ];
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    const BLANK: Loadout<7> = Loadout {
        health: 0,
        selected: 0,
        unlocked: 0,
        parts: 0,
        stock: [0; 7],
    };
    #[test]
    fn loopback() {
        for mask in (0..128).step_by(2) {
            for gun in 0..7 {
                let mut code = [0; 20];
                let actual = Loadout::enter(501, 500, gun, mask, 6, [0, 0, 1, 31, 32, 999, 1023]);
                assert!(write(31, &actual, &mut code));
                let (mut level, mut copy) = (0, BLANK);
                assert!(read(&code, &mut level, &mut copy));
                assert_eq!((level, copy), (31, actual));
            }
        }
    }
    #[test]
    fn typos() {
        let a = Loadout::enter(220, 500, 6, 126, 5, [0, 0, 2, 30, 0, 12, 7]);
        let mut code = [0; 20];
        assert!(write(19, &a, &mut code));
        let (mut n, mut b) = (1, BLANK);
        for i in 0..20 {
            for x in 0..=255 {
                if x == code[i] {
                    continue;
                }
                let mut c = code;
                c[i] = x;
                assert!(!read(&c, &mut n, &mut b));
                assert_eq!((n, b), (1, BLANK));
            }
            if i > 0 && code[i] != code[i - 1] {
                let mut c = code;
                c.swap(i, i - 1);
                assert!(!read(&c, &mut n, &mut b));
            }
        }
    }
    #[test]
    fn limits() {
        let mut out = [0; 20];
        let mut a = BLANK;
        assert!(!write(0, &a, &mut out));
        a.health = 1;
        assert!(!write(32, &a, &mut out));
        a.stock[1] = 1024;
        assert!(!write(0, &a, &mut out));
        a.stock[1] = 999;
        a.selected = 5;
        assert!(!write(0, &a, &mut out));
        a.unlocked = 32;
        assert!(write(0, &a, &mut out));
    }
}

/// Curseur pour un clavier 8 x 4, numéroté ligne par ligne.
/// Le jeu reste maître des boutons de confirmation et d'annulation.
#[repr(C)]
#[derive(Default)]
pub struct Editor {
    pub symbols: Code,
    pub used: u16,
    pub cursor: u16,
}
impl Editor {
    #[inline(always)]
    pub fn move_by(&mut self, dx: i16, dy: i16) {
        let row = (self.cursor as i16).wrapping_add(dy.wrapping_mul(8)) as u16;
        let col = (self.cursor as i16).wrapping_add(dx) as u16;
        self.cursor = (row & 24) | (col & 7);
    }
    #[inline(always)]
    pub fn add(&mut self) {
        if self.used < 20 {
            unsafe {
                *self.symbols.get_unchecked_mut(self.used as usize) = (self.cursor & 31) as u8;
            }
            self.used += 1;
        }
    }
    #[inline(always)]
    pub fn back(&mut self) {
        if self.used != 0 && self.used <= 20 {
            self.used -= 1;
            self.cursor = unsafe { *self.symbols.get_unchecked(self.used as usize) } as u16 & 31;
        }
    }
}

#[test]
fn edit() {
    let mut pad = Editor::default();
    pad.move_by(-1, -1);
    assert_eq!(pad.cursor, 31);
    pad.add();
    pad.move_by(1, 1);
    assert_eq!(pad.cursor, 0);
    pad.back();
    assert_eq!(pad.cursor, 31);
    pad.back();
    for _ in 0..21 {
        pad.add();
    }
    assert_eq!(pad.used, 20);
    assert_eq!(pad.symbols, [31; 20]);
}

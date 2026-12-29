//! Transfert des différences de palette et de VRAM sur MC68000.
//!
//! Chaque liste commence par le nombre de mots de palette et le nombre
//! de mots de VRAM, puis par les paires (adresse en mots, valeur) de
//! chaque zone dans cet ordre. Le compilateur peut regrouper les adresses
//! de VRAM consécutives avant de produire un flux spécialisé.
//!
//! ```
//! use ir68_3d::upload::Profile;
//! let p = Profile::new(0x20000, 2048).unwrap();
//! assert_eq!(p.address(), 0x20000);
//! assert!(Profile::new(0x20001, 2048).is_none());
//! ```
#[repr(C)]
pub struct Profile {
    version: u16,
    capacity: u16,
    address: u32,
}

impl Profile {
    /// Capacité totale en mots, en incluant les deux compteurs.
    /// La liste doit tenir dans la première fenêtre programme de 1 Mio.
    pub const fn new(address: u32, capacity: u16) -> Option<Self> {
        if address < 4096 || address & 1 != 0 || capacity < 2 ||
           address > 0x100000 - capacity as u32 * 2 { return None; }
        Some(Self { version: 1, capacity, address })
    }
    pub const fn address(&self) -> u32 { self.address }

    /// Utiliser la représentation ordinaire du flux.
    ///
    /// # Safety
    /// Les deux compteurs et les paires doivent être valides et accessibles
    /// à l'adresse annoncée. Réserver la banque et la fenêtre de transfert,
    /// vérifier les limites de chaque adresse côté hôte et interdire tout
    /// autre accès aux registres vidéo pendant l'appel.
    #[cfg(target_arch="m68k")]
    #[inline(always)]
    pub unsafe fn apply(&self) {
        use core::ptr::{read_volatile as read, write_volatile as write};
        let mut src = self.address as *const u16;
        let mut p = read(src);
        let mut v = read(src.add(1));
        src = src.add(2);
        while p != 0 {
            let at = read(src) as usize;
            write((0x400000 as *mut u16).add(at),read(src.add(1)));
            src = src.add(2);
            p -= 1;
        }
        write(0x3c0004 as *mut u16,1);
        while v != 0 {
            write(0x3c0000 as *mut u16,read(src));
            write(0x3c0002 as *mut u16,read(src.add(1)));
            src = src.add(2);
            v -= 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges() {
        assert!(Profile::new(0x1000, 1).is_none());
        assert!(Profile::new(0xffffc, 2).is_some());
        assert!(Profile::new(0xffffe, 2).is_none());
        assert!(Profile::new(0xffff_ffff, 65535).is_none());
        assert_eq!(core::mem::size_of::<Profile>(), 8);
    }
}

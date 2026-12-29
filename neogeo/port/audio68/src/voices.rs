//! Une attente par voie pour un pilote à boîte aux lettres unique.
//! Le dernier événement d'une même voie remplace son prédécesseur.
//! Six voies ADPCM-A. Les valeurs 1..=31 sont les numéros locaux du pilote.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Voices {
    pending: [u8; 6],
    pub used: u8,
    next: u8,
    pub submitted: u16,
    pub replaced: u16,
    pub sent: u16,
    pub last: u8,
    pub peak: u8,
}

impl Voices {
    #[inline(always)]
    pub fn schedule(&mut self, voice: u8, cue: u8) -> bool {
        self.schedule_bank::<31>(voice, cue)
    }
    /// Banque étendue avec le même format de file et une limite statique.
    #[inline(always)]
    pub fn schedule_bank<const LAST:u8>(&mut self, voice:u8, cue:u8)->bool {
        if voice >= 6 || cue == 0 || cue > LAST {
            return false;
        }
        let p = unsafe { self.pending.get_unchecked_mut(voice as usize) };
        if *p == 0 {
            self.used += 1;
            self.peak = self.peak.max(self.used);
        } else {
            self.replaced = self.replaced.wrapping_add(1);
        }
        *p = cue;
        self.submitted = self.submitted.wrapping_add(1);
        true
    }
    /// Consommer un événement au plus, en rotation. Retourne zéro au repos.
    #[inline(always)]
    pub fn take(&mut self) -> u8 {
        if self.used == 0 {
            return 0;
        }
        let mut i = self.next;
        for _ in 0..6 {
            let at = i as usize;
            i = if i >= 5 { 0 } else { i + 1 };
            let v = unsafe { self.pending.get_unchecked_mut(at) };
            if *v != 0 {
                let code = *v;
                *v = 0;
                self.next = i;
                self.used -= 1;
                self.sent = self.sent.wrapping_add(1);
                self.last = code;
                return code;
            }
        }
        0
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bank_limits() {
        let mut q = Voices::default();
        assert!(!q.schedule(3, 32));
        assert!(!q.schedule_bank::<86>(3, 87));
        assert!(q.schedule_bank::<86>(3, 86));
        assert_eq!(q.take(), 86);
        assert_eq!(q.take(),0);
    }
    #[test]
    fn fair() {
        let mut q = Voices::default();
        for n in 0..6 {
            assert!(q.schedule(n, n + 1));
        }
        for i in 1..=6 {
            assert_eq!(q.take(), i);
            q.schedule(0, 8);
        }
        assert_eq!(q.take(), 8);
        assert_eq!(q.take(), 0);
        assert_eq!((q.submitted, q.replaced, q.sent, q.peak), (12, 5, 7, 6));
    }
    #[test]
    fn bounds() {
        let mut q = Voices::default();
        for i in 0..=255 {
            for n in 0..=255 {
                assert_eq!(q.schedule(i, n), i < 6 && (1..=31).contains(&n));
            }
        }
        assert_eq!(q.used, 6);
        for _ in 0..6 {
            assert_eq!(q.take(), 31);
        }
        assert_eq!(q.take(), 0);
    }
    #[test]
    fn rollover() {
        let mut q = Voices::default();
        for _ in 0..=65535 {
            q.schedule(5, 1);
            q.schedule(5, 2);
            assert_eq!(q.take(), 2);
        }
        assert_eq!((q.submitted, q.replaced, q.sent), (0, 0, 0));
    }
}

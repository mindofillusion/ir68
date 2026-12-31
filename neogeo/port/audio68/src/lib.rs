//! audio68. File bornée et non bloquante pour le bus 68000 → Z80.
//! Le pilote audio68.asm réserve les identifiants 0 à 15 au système.
#![no_std]
#[cfg(not(target_arch = "m68k"))]
extern crate std;
pub mod interactive;
#[cfg(not(target_arch = "m68k"))]
pub mod score;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Song {
    A,
    B,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Select,
    Accent,
    Burst,
    Noise,
    LoopB,
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Play(Song),
    Page(u8),
    Pause,
    Resume,
    Stop,
    Fx(Effect),
    PitchB(u8),
    Level(u8),
    Speed(u8),
    /// Masque des pistes de musique. Bits 0-3 = mélodie, basse, FM, batterie.
    Tracks(u8),
    SilenceEffects,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Status {
    Added,
    Replaced,
    Full,
    Invalid,
}

impl Command {
    #[inline(always)]
    pub fn encode(self) -> u8 {
        match self {
            Self::Page(n) if n < 32 => 96 + n,
            Self::Play(Song::A) => 16,
            Self::Play(Song::B) => 17,
            Self::Pause => 18,
            Self::Resume => 19,
            Self::Stop => 20,
            Self::SilenceEffects => 21,
            Self::Fx(Effect::Select) => 32,
            Self::Fx(Effect::Accent) => 33,
            Self::Fx(Effect::Burst) => 34,
            Self::Fx(Effect::Noise) => 22,
            Self::Fx(Effect::LoopB) => 35,
            Self::PitchB(n) if n < 12 => 36 + n,
            Self::Level(n) if n < 16 => 48 + n,
            Self::Speed(n) if n >= 2 && n <= 15 => 64 + n,
            Self::Tracks(n) if n < 16 => 80 + n,
            _ => 0,
        }
    }
}
/// Une seule commande en vol. L’identifiant alterne même pour deux effets identiques.
#[repr(C)]
pub struct Player {
    queue: [u8; 8],
    count: u8,
    sent: u8,
    tag: u8,
    age: u8,
    pub timeouts: u16,
    pub dropped: u16,
    pub acknowledged: u16,
    pub peak_frames: u8,
    flight: u8,
}
impl Default for Player {
    #[inline(always)]
    fn default() -> Self {
        Self::new()
    }
}
#[inline(always)]
fn rank(c: u8) -> u8 {
    if c == 20 || c == 21 {
        6
    } else if c == 22 {
        2
    } else if c < 32 || c == 64 || c >= 96 {
        5
    } else if c == 34 || c == 35 {
        4
    } else if c >= 36 {
        3
    } else if c == 33 {
        2
    } else {
        1
    }
}
impl Player {
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            queue: [0; 8],
            count: 0,
            sent: 0,
            tag: 0,
            age: 0,
            timeouts: 0,
            dropped: 0,
            acknowledged: 0,
            peak_frames: 0,
            flight: 0,
        }
    }
    #[inline(always)]
    pub fn pending(&self) -> u8 {
        self.count.wrapping_add(self.flight)
    }
    /// Coalescence des réglages. L'ordre des commandes retenues reste FIFO.
    #[inline(always)]
    pub fn push(&mut self, cmd: Command) -> Status {
        self.push_encoded(cmd.encode())
    }
    #[inline(always)]
    fn push_encoded(&mut self, c: u8) -> Status {
        if c == 0 {
            return Status::Invalid;
        }
        let mut i = 0usize;
        let mut worst = 0usize;
        let mut low = 255;
        // Un changement de contexte ne doit pas migrer avant le départ
        // d'une page. Ne fusionner que deux intentions consécutives.
        if self.count != 0 && interactive::is_cue(c) {
            // Invariant privé de la file, 1 <= count <= 8.
            let tail = unsafe { self.queue.get_unchecked_mut(self.count as usize - 1) };
            if interactive::same_kind(*tail, c) {
                *tail = c;
                return Status::Replaced;
            }
        }
        // Une page réinitialise les intentions dans le pilote. Conserver
        // l'ordre de part et d'autre d'une commande interactive.
        let page_barrier = c >= 96
            && self
                .queue
                .iter()
                .take(self.count as usize)
                .any(|&v| interactive::is_cue(v));
        while i < (self.count as usize) {
            // Invariant privé : count <= 8.
            let slot = unsafe { self.queue.get_unchecked_mut(i) };
            let old = *slot;
            if ((36..=47).contains(&c) && (36..=47).contains(&old))
                || (c >= 48 && !page_barrier && c != 64 && old != 64 && c >> 4 == old >> 4)
                || (c == old && ((32..=35).contains(&c) || c == 22))
            {
                *slot = c;
                return Status::Replaced;
            }
            if rank(old) < low {
                low = rank(old);
                worst = i
            }
            i += 1;
        }
        let mut result = Status::Added;
        if self.count == 8 {
            self.dropped = self.dropped.wrapping_add(1);
            if rank(c) <= low {
                return Status::Full;
            }
            self.remove(worst);
            result = Status::Replaced;
        }
        unsafe {
            *self.queue.get_unchecked_mut(self.count as usize) = c;
        }
        self.count += 1;
        result
    }
    #[inline(always)]
    fn remove(&mut self, mut i: usize) {
        self.count -= 1;
        while i < (self.count as usize) {
            unsafe {
                let p = self.queue.as_mut_ptr();
                *p.add(i) = *p.add(i + 1);
            }
            i += 1;
        }
    }
    /// Une fois par VBlank. Retour 0 si aucun envoi à effectuer.
    /// Pas de répétition automatique d'un effet en cas d'accusé perdu.
    #[inline(always)]
    pub fn poll(&mut self, reply: u8) -> u8 {
        if self.sent != 0 {
            self.age = self.age.wrapping_add(1);
            if reply == self.sent {
                if self.age > self.peak_frames {
                    self.peak_frames = self.age
                }
                self.acknowledged = self.acknowledged.wrapping_add(1);
            } else if self.age < 6 {
                return 0;
            } else {
                self.timeouts = self.timeouts.wrapping_add(1);
            }
            self.sent = 0;
            self.flight = 0;
        }
        if self.count == 0 {
            return 0;
        }
        let c = self.queue[0];
        self.remove(0);
        self.tag ^= 0x80;
        if c | self.tag == reply {
            self.tag ^= 0x80;
        }
        self.sent = c | self.tag;
        self.flight = 1;
        self.age = 0;
        self.sent
    }
    /// # Safety
    /// Réserver le port son du 68000 à ce lecteur. Un seul appel par image.
    #[cfg(target_arch = "m68k")]
    #[inline(always)]
    pub unsafe fn service(&mut self) -> u8 {
        if self.count == 0 && self.sent == 0 {
            return 0;
        }
        let p = 0x320000 as *mut u8;
        let token = self.poll(core::ptr::read_volatile(p));
        if token != 0 {
            core::ptr::write_volatile(p, token);
        }
        token
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use Command::*;
    #[test]
    fn idle() {
        let mut p = Player::new();
        assert_eq!(p.poll(0), 0);
    }
    #[test]
    fn repeat() {
        let mut p = Player::new();
        p.push(Fx(Effect::Select));
        let a = p.poll(0);
        p.push(Fx(Effect::Select));
        let b = p.poll(a);
        assert_eq!(a ^ b, 128);
        assert_eq!(p.poll(a), 0);
        assert_eq!(p.pending(), 1);
        p.poll(b);
        assert_eq!(p.acknowledged, 2);
    }
    #[test]
    fn missing() {
        let mut p = Player::new();
        p.push(Pause);
        p.poll(0);
        for _ in 0..6 {
            assert_eq!(p.poll(0), 0);
        }
        assert_eq!((p.timeouts, p.pending()), (1, 0));
    }
    #[test]
    fn coalesce() {
        let mut p = Player::new();
        p.push(Level(4));
        assert_eq!(p.push(Level(7)), Status::Replaced);
        assert_eq!(p.poll(0) & 127, 55);
    }
    #[test]
    fn limits() {
        let mut p = Player::new();
        for c in [
            PitchB(12),
            Page(32),
            Level(16),
            Speed(1),
            Speed(16),
            Tracks(255),
        ] {
            assert_eq!(p.push(c), Status::Invalid);
        }
    }
    #[test]
    fn priorities() {
        let mut p = Player::new();
        p.push(Fx(Effect::Select));
        for _ in 0..7 {
            p.push(Resume);
        }
        assert_eq!(p.push(Stop), Status::Replaced);
        assert_eq!(p.push(Fx(Effect::Accent)), Status::Full);
        let mut ack = 0;
        for _ in 0..8 {
            ack = p.poll(ack);
            assert_ne!(ack & 127, 32);
        }
        assert_eq!(ack & 127, 20);
    }
    #[test]
    fn stale() {
        let mut p = Player::new();
        p.push(Stop);
        assert_ne!(p.poll(148), 148);
    }
    #[test]
    fn stress() {
        let mut p = Player::new();
        let mut v = 1234567u32;
        let mut token = 0;
        for _ in 0..50000 {
            v = v.wrapping_mul(1664525).wrapping_add(1013904223);
            let c = [
                Play(Song::B),
                Resume,
                Stop,
                Level((v & 15) as u8),
                Fx(Effect::Select),
                Fx(Effect::Burst),
                Pause,
                Speed(7),
            ][(v >> 29) as usize];
            p.push(c);
            let sent = p.poll(if v & 7 == 0 { token } else { 0 });
            if sent != 0 {
                token = sent;
            }
            assert!(p.count <= 8 && p.pending() <= 9);
        }
    }
}

pub mod vibrato;

#[cfg(not(target_arch = "m68k"))]
pub mod samples;

pub mod scene;

pub mod distance;
pub mod voices;

#[cfg(not(target_arch = "m68k"))]
pub mod resample;

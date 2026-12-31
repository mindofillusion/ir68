//! Intention de jeu → décision au prochain repère compatible du pilote à pages.
//! Assembler `driver/interactive.asm`. Le profil scene utilise un autre séquenceur.
//!
//! ```
//! use audio68::{Command, Player, Status, interactive::Cue};
//! let mut bus = Player::new();
//! bus.push(Command::Speed(12));
//! bus.push(Command::Page(0));
//! assert_eq!(bus.cue(Cue::State(2)), Status::Added);
//! assert_eq!(bus.cue(Cue::Trigger(1)), Status::Added);
//! ```
use crate::{Player, Status};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cue {
    /// Contexte persistant, de 0 à 3. Zéro est le contexte initial.
    State(u8),
    /// Événement 1 à 3. Le dernier reçu remplace celui en attente.
    Trigger(u8),
    /// Désarme seulement l'événement en attente.
    Cancel,
}

impl Player {
    /// L'acquittement indique la réception. Le Z80 choisit l'instant musical.
    #[inline(always)]
    pub fn cue(&mut self, cue: Cue) -> Status {
        self.push_encoded(match cue {
            Cue::State(n) if n < 4 => 25 + n,
            Cue::Trigger(n @ 1..=3) => 28 + n,
            Cue::Cancel => 64,
            _ => 0,
        })
    }
}

#[inline(always)]
pub(crate) fn is_cue(c: u8) -> bool {
    (25..=31).contains(&c) || c == 64
}

#[inline(always)]
pub(crate) fn same_kind(old: u8, new: u8) -> bool {
    is_cue(old) && (old < 29) == (new < 29)
}

#[cfg(not(target_arch = "m68k"))]
mod compiler;
#[cfg(not(target_arch = "m68k"))]
pub use compiler::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Command;
    #[test]
    fn page_resets_keep_their_order() {
        let mut bus = Player::new();
        bus.push(Command::Page(1));
        bus.cue(Cue::Trigger(2));
        bus.push(Command::Page(3));
        let mut r = 0;
        for code in [97, 30, 99] {
            r = bus.poll(r);
            assert_eq!(r & 127, code);
        }
    }
    #[test]
    fn intent_order_and_cancel() {
        let mut bus = Player::new();
        assert_eq!(bus.cue(Cue::State(4)), Status::Invalid);
        assert_eq!(bus.cue(Cue::Trigger(0)), Status::Invalid);
        assert_eq!(bus.cue(Cue::Trigger(4)), Status::Invalid);
        bus.cue(Cue::State(0));
        assert_eq!(bus.cue(Cue::State(1)), Status::Replaced);
        bus.push(Command::Page(2));
        bus.cue(Cue::State(3));
        bus.cue(Cue::Trigger(1));
        assert_eq!(bus.cue(Cue::Cancel), Status::Replaced);
        bus.push(Command::Speed(12));
        bus.cue(Cue::Cancel);
        assert_eq!(bus.cue(Cue::Trigger(3)), Status::Replaced);
        let mut reply = 0;
        for code in [26, 98, 28, 64, 76, 31] {
            reply = bus.poll(reply);
            assert_eq!(reply & 127, code);
        }
        assert_eq!(bus.poll(reply), 0);
        assert_eq!(bus.acknowledged, 6);
    }
}

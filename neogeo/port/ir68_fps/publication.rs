//! Publication d'une page terminée. Le moteur sérialise les appels du
//! premier plan et de l'interruption vidéo, ainsi que les accès au port VRAM.
use crate::Pages;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome { Idle, Waiting, Published, Expired, Changed }

#[derive(Clone, Copy)]
enum State {
    Idle,
    Drawing,
    Ready { start: u16, delay: u16, axes: Option<u16> },
}

pub struct Publication {
    pages: Pages,
    state: State,
}

impl Publication {
    pub const fn new() -> Self {
        Self { pages: Pages::new(), state: State::Idle }
    }

    pub fn active(&self) -> u16 { self.pages.active }

    /// Réserve la page cachée. Une page déjà armée reste intouchable.
    pub fn begin(&mut self) -> Option<u16> {
        if !matches!(self.state, State::Idle) { return None; }
        self.state = State::Drawing;
        Some(self.pages.back())
    }

    /// À appeler une fois les autres SCB écrits. Le tableau est copié pour
    /// laisser le moteur préparer la vue suivante pendant l'attente.
    pub fn arm(&mut self, heights: &[u16; 96], start: u16, delay: u16, axes: Option<u16>) -> bool {
        if !matches!(self.state, State::Drawing) || delay == 0 || heights[0] != 0 {
            return false;
        }
        self.pages.height = *heights;
        self.state = State::Ready { start, delay, axes };
        true
    }

    pub fn cancel(&mut self) { self.state = State::Idle; }

    /// Un appel par VBlank. Passer les axes du même échantillon que la simulation.
    /// Le compteur peut reboucler entre le début et l'échéance.
    pub fn vblank(&mut self, now: u16, sample: u16, address: impl FnMut(u16),
                  data: impl FnMut(u16)) -> Outcome {
        let State::Ready { start, delay, axes } = self.state else { return Outcome::Idle };
        let elapsed = now.wrapping_sub(start);
        if elapsed < delay { return Outcome::Waiting; }
        self.state = State::Idle;
        if elapsed > delay { return Outcome::Expired; }
        if let Some(expected) = axes {
            if expected != sample { return Outcome::Changed; }
        }
        self.pages.commit(address, data);
        Outcome::Published
    }
}

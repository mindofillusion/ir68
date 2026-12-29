//! Simulation PAL et vagues de jeu. Aucun calcul de cadence flottant.
use crate::{input::Buttons, timeline::Pal};

/// Lire la manette à chaque rafraîchissement, y compris si la simulation attend.
/// Deux fronts opposés entre deux pas sont tous les deux signalés.
pub struct PalInput {
    time: Pal,
    pending: Buttons,
    first: bool,
}
impl Default for PalInput {
    fn default() -> Self {
        Self { time: Pal::new(), pending: Buttons::default(), first: true }
    }
}
impl PalInput {
    pub fn clock(&self) -> &Pal { &self.time }

    /// Commande du prochain pas si les boutons restent dans leur état courant.
    /// Les fronts déjà consommés sont à zéro. Cette lecture ne les acquitte pas.
    pub fn pending(&self) -> Buttons { self.pending }

    pub fn refresh(&mut self, held: i32) -> Option<Buttons> {
        let pressed = self.pending.pressed;
        let released = self.pending.released;
        self.pending.update(held);
        self.pending.pressed |= pressed;
        self.pending.released |= released;
        if !self.first && !self.time.advance() { return None }
        self.first = false;
        let keys = self.pending;
        self.pending.pressed = 0;
        self.pending.released = 0;
        Some(keys)
    }
}

/// Date absolue dans le niveau, en pas de simulation ou en pixels parcourus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Event<T> {
    pub at: u32,
    pub value: T,
}

/// Lecture des événements en ROM sans recopie ni allocation.
/// Les événements de même date gardent l'ordre du scénario.
pub struct Wave<'a,T> {
    events: &'a [Event<T>],
    next: usize,
}
impl<'a,T> Wave<'a,T> {
    pub fn new(events: &'a [Event<T>]) -> Option<Self> {
        if events.windows(2).any(|p| p[0].at > p[1].at) { return None }
        Some(Self { events, next: 0 })
    }
    pub fn finished(&self) -> bool { self.next == self.events.len() }
    pub fn restart(&mut self) { self.next = 0 }

    /// Une réserve pleine peut refuser l'apparition. L'événement sera reproposé.
    pub fn dispatch(&mut self, now: u32, limit: u16,
                    mut accept: impl FnMut(&'a T) -> bool) -> u16 {
        let mut n = 0;
        while n < limit {
            let Some(event) = self.events.get(self.next) else { break };
            if event.at > now || !accept(&event.value) { break }
            self.next += 1;
            n += 1;
        }
        n
    }
}

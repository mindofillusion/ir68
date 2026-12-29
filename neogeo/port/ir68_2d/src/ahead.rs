//! Interpolation du présent vers le prochain pas de mouvement PAL.
//! Deux états privés. Les événements ne sortent qu'au pas confirmé.
use crate::{timeline::Pal, view::Phase};

/// Ne copier que la partie cinématique. Aucune écriture externe dans advance.
/// Les facteurs variables qui influencent le pas doivent tous figurer dans Key
/// ou dans la copie privée. Ne pas partager d'état mutable entre les deux copies.
pub trait Motion: Clone {
    type Key: Copy + Eq;
    type Event;
    fn advance(&mut self, command: Self::Key) -> Self::Event;
    /// Masquer une prévision discontinue (changement de carte, mort, etc.).
    fn continuous(&self, _now: &Self, _event: &Self::Event) -> bool { true }
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Budget {
    /// Au plus un calcul de mouvement par interruption.
    One,
    /// Autoriser aussi un nouveau calcul après une erreur de prévision.
    Rebuild,
}

/// Seul event est destiné au jeu. visual sert exclusivement à la présentation.
pub struct Output<'a,S:Motion> {
    pub event: Option<S::Event>,
    pub visual: &'a S,
    pub phase: Phase,
    pub reused: bool,
    pub advances: u8,
}

pub struct Ahead<S:Motion> {
    states: [S;2],
    front: usize,
    pending: Option<(S::Key,S::Event)>,
}

impl<S:Motion> Ahead<S> {
    pub fn new(now:S) -> Self {
        Self { states:[now.clone(),now],front:0,pending:None }
    }

    pub fn current(&self) -> &S { &self.states[self.front] }

    /// Une modification extérieure invalide le prochain pas mémorisé.
    pub fn edit(&mut self) -> &mut S {
        self.pending = None;
        &mut self.states[self.front]
    }

    /// Appeler une fois après PalInput::refresh. due est la commande confirmée,
    /// next celle attendue si les entrées ne changent plus. None interdit
    /// l'anticipation, par exemple si une collision dépend du reste du monde.
    pub fn refresh(&mut self, clock:&Pal, due:Option<S::Key>, next:Option<S::Key>,
                   budget:Budget) -> Output<'_,S> {
        let mut advances = 0;
        let mut reused = false;
        let event = due.map(|actual| {
            if let Some((key,event)) = self.pending.take() {
                if key == actual {
                    self.front ^= 1;
                    reused = true;
                    return event
                }
            }
            advances = 1;
            self.states[self.front].advance(actual)
        });

        let back = self.front ^ 1;
        let mut phase = Phase::LIVE;
        let mut display = self.front;
        if let Some(key) = next {
            if self.pending.as_ref().is_some_and(|(k,_)| *k != key) {
                self.pending = None;
            }
            if clock.late_cycles() != 0 && (advances == 0 || budget == Budget::Rebuild) {
                if self.pending.is_none() {
                    self.states[back] = self.states[self.front].clone();
                    let future = self.states[back].advance(key);
                    advances += 1;
                    self.pending = Some((key,future));
                }
                if let Some((_,ref result)) = self.pending {
                    if self.states[back].continuous(self.current(),result) {
                        phase = Phase::from_pal(clock);
                        display = back;
                    }
                }
            }
        } else {
            self.pending = None;
        }
        Output { event, visual:&self.states[display], phase, reused, advances }
    }
}

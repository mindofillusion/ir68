//! Animation par pas de simulation. Une pose peut contenir un identifiant,
//! un rectangle d'atlas ou une référence de sprite.
use core::num::NonZeroU16;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Once,
    Loop,
    PingPong,
}
pub struct Frame<T> {
    pub value: T,
    pub ticks: NonZeroU16,
}
pub struct Player<'a, T> {
    frames: &'a [Frame<T>],
    mode: Mode,
    at: usize,
    left: u16,
    reverse: bool,
}
impl<'a, T> Player<'a, T> {
    pub fn new(frames: &'a [Frame<T>], mode: Mode) -> Option<Self> {
        Some(Self {
            frames,
            mode,
            at: 0,
            left: frames.first()?.ticks.get(),
            reverse: false,
        })
    }
    pub fn current(&self) -> &'a T {
        &self.frames[self.at].value
    }
    pub fn index(&self) -> usize {
        self.at
    }
    pub fn finished(&self) -> bool {
        self.left == 0
    }
    pub fn restart(&mut self) {
        self.at = 0;
        self.left = self.frames[0].ticks.get();
        self.reverse = false;
    }
    /// Retourne vrai si l'indice de pose change. Une lecture simple garde sa dernière pose.
    pub fn tick(&mut self) -> bool {
        if self.finished() {
            return false;
        }
        self.left -= 1;
        if self.left != 0 {
            return false;
        }
        let old = self.at;
        let last = self.frames.len() - 1;
        if self.reverse {
            self.at -= 1;
            if self.at == 0 {
                self.reverse = false;
            }
        } else if self.at < last {
            self.at += 1;
        } else {
            match self.mode {
                Mode::Once => return false,
                Mode::PingPong if last > 0 => {
                    self.at -= 1;
                    self.reverse = self.at != 0;
                }
                _ => self.at = 0,
            }
        }
        self.left = self.frames[self.at].ticks.get();
        self.at != old
    }
}

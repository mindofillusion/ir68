//! Mesures hôte sur une suite d'observations par retour vertical.
//! Chaque segment commence par une image de référence (aucune durée).
//! Les contrôles de seuils utilisent la fréquence rationnelle de la console.
use std::collections::VecDeque;

#[derive(Clone, Copy)]
pub struct Clock {
    pub numerator: u32,
    pub denominator: u32,
}

impl Clock {
    pub const NEO_GEO: Self = Self { numerator: 15625, denominator: 264 };

    pub fn rate(self, events: u64, span: u64) -> f64 {
        assert!(span > 0 && self.denominator > 0 && self.numerator > 0);
        events as f64 * self.numerator as f64 / (span as f64 * self.denominator as f64)
    }

    pub fn below(self, events: u64, span: u64, target: u32) -> bool {
        assert!(span > 0 && self.denominator > 0 && self.numerator > 0);
        (events as u128 * self.numerator as u128)
            < span as u128 * self.denominator as u128 * target as u128
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Events {
    pub ticks: u64,
    pub motion: u64,
    pub changes: u64,
}

impl Events {
    pub fn add(&mut self, other: Self) {
        self.ticks += other.ticks;
        self.motion += other.motion;
        self.changes += other.changes;
    }
}

pub struct Window {
    size: usize,
    buffer: VecDeque<Events>,
    sum: Events,
}

impl Window {
    pub fn new(size: usize) -> Self {
        assert!(size > 0);
        Self { size, buffer: VecDeque::new(), sum: Events::default() }
    }

    /// Une observation par intervalle, y compris si aucun événement ne survient.
    /// Créer une nouvelle fenêtre lors de chaque interruption du flux.
    pub fn push(&mut self, tick: bool, motion: bool, changed: bool) -> Option<Events> {
        if self.buffer.len() == self.size {
            let old = self.buffer.pop_front().unwrap();
            self.sum.ticks -= old.ticks;
            self.sum.motion -= old.motion;
            self.sum.changes -= old.changes;
        }
        let e = Events { ticks: tick as u64, motion: motion as u64, changes: changed as u64 };
        self.buffer.push_back(e);
        self.sum.add(e);
        (self.buffer.len() == self.size).then_some(self.sum)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_target() {
        let c = Clock::NEO_GEO;
        assert!(c.below(20, 60, 20));
        assert!(!c.below(21, 60, 20));
        assert!(!c.below(20 * 264, 15625, 20));
        assert_eq!(c.rate(20 * 264, 15625), 20.);
    }
    #[test]
    fn first_and_expired() {
        let mut w = Window::new(2);
        assert!(w.push(true, false, false).is_none());
        assert_eq!(w.push(false, true, true).unwrap(), Events { ticks:1, motion:1, changes:1 });
        assert_eq!(w.push(false, false, true).unwrap(), Events { ticks:0, motion:1, changes:2 });
    }
    #[test]
    fn one_refresh() {
        let mut w = Window::new(1);
        assert_eq!(w.push(true, true, false).unwrap().changes, 0);
        assert_eq!(w.push(false, false, false), Some(Events::default()));
    }
    #[test]
    fn full_scan() {
        for size in [1, 2, 17, 60, 180] {
            let mut w = Window::new(size);
            let mut rows = vec![];
            for i in 0..800 {
                let b = [i%3==0, i%7<2, i%5==1];
                rows.push(b);
                let actual = w.push(b[0], b[1], b[2]);
                if rows.len() < size { assert_eq!(actual, None); continue; }
                let n = |k:usize| rows.iter().rev().take(size).filter(|r| r[k]).count() as u64;
                assert_eq!(actual, Some(Events { ticks:n(0), motion:n(1), changes:n(2) }));
            }
        }
    }
    #[test]
    #[should_panic]
    fn zero_rejected() { Window::new(0); }
}

/// Intervalles observés entre deux présentations dans un même segment.
/// Le préfixe et le suffixe incomplets ne comptent jamais comme des images.
/// Appeler interrupt() sur une pause, une coupure de capture ou un chargement.
#[derive(Default, Debug)]
pub struct Intervals {
    pending: Option<u64>,
    pub samples: u64,
    pub max_gap: u64,
    pub over_two: u64,
    pub over_three: u64,
}

impl Intervals {
    pub fn interrupt(&mut self) { self.pending = None; }
    pub fn observe(&mut self, changed: bool) -> Option<u64> {
        let span = self.pending.map(|n| n + 1);
        if !changed {
            self.pending = span;
            return None;
        }
        self.pending = Some(0);
        let n = span?;
        self.samples += 1;
        self.max_gap = self.max_gap.max(n);
        self.over_two += u64::from(n > 2);
        self.over_three += u64::from(n > 3);
        Some(n)
    }
}

#[cfg(test)]
mod interval_tests {
    use super::*;
    #[test]
    fn ignore_incomplete_segments() {
        let mut gaps = Intervals::default();
        for _ in 0..15 { assert_eq!(gaps.observe(false),None); }
        assert_eq!(gaps.observe(true),None);
        gaps.observe(false);
        gaps.interrupt();
        assert_eq!(gaps.observe(true),None);
        assert_eq!(gaps.samples,0);
    }
    #[test]
    fn complete_intervals() {
        let mut gaps=Intervals::default();
        gaps.observe(true);
        for n in 1..=4 {
            for _ in 1..n { gaps.observe(false); }
            assert_eq!(gaps.observe(true),Some(n));
        }
        assert_eq!((gaps.samples,gaps.max_gap,gaps.over_two,gaps.over_three),(4,4,2,1));
    }
    #[test]
    fn two_refreshes_are_below_thirty() {
        let clock=Clock::NEO_GEO;
        assert!(clock.below(1,2,30));
        assert!(!clock.below(30,59,30));
    }
}

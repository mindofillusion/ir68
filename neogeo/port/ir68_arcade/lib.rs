#![no_std]
#![forbid(unsafe_code)]
//! Compteurs de borne. Horloge en balayages, modulo 65536.
//! Les compteurs et les tailles de table utilisent des valeurs 16 bits positives.

#[inline(always)]
pub fn elapsed(now: i32, start: i32) -> i32 { now.wrapping_sub(start) & 65535 }

#[inline(always)]
pub fn credit(lives: i32, pack: i32, limit: i32) -> i32 { (lives + pack).min(limit) }

#[inline(always)]
pub fn rotate(index: i32, count: i32) -> i32 {
    if index + 1 >= count { 0 } else { index + 1 }
}

/// Priorité au dernier emplacement en cas d'égalité, modulo 16 bits.
#[inline(always)]
pub fn newer(sequence: i32, reference: i32) -> bool { elapsed(sequence, reference) < 32768 }

#[inline(always)]
pub fn initial(current: i32, up: bool) -> i32 {
    let n = current + if up { 1 } else { 25 };
    if n >= 26 { n - 26 } else { n }
}

/// Rang stable en ordre décroissant. `count` indique un score hors tableau.
/// La lecture par index autorise un tableau de mots en RAM de sauvegarde.
#[inline(always)]
pub fn rank(count: i32, score: i32, read: impl Fn(i32) -> i32) -> i32 {
    let mut i = 0;
    while i < count && read(i) >= score { i += 1 }
    i
}

/// Cycle d'attractivité. L'appelant pilote les entrées, la scène et la musique.
#[derive(Clone, Copy)]
pub struct Attract {
    pub title: i32,
    pub demo: i32,
    pub scores: i32,
}
impl Attract {
    #[inline(always)]
    pub fn demo_done(self, now: i32, start: i32, finished: bool) -> bool {
        elapsed(now, start) >= self.demo || finished
    }
    #[inline(always)]
    pub fn title_done(self, ticks: i32) -> bool { ticks >= self.title }
    #[inline(always)]
    pub fn scores_done(self, ticks: i32) -> bool { ticks >= self.scores }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn score_order() {
        let v = [800, 700, 700, 500];
        for (x, expected) in [(0,4),(500,4),(501,3),(700,3),(701,1),(801,0)] {
            assert_eq!(rank(4, x, |i| v[i as usize]), expected);
        }
        assert_eq!(rank(0, 3, |_| panic!()), 0);
    }
    #[test]
    fn credit_and_initials() {
        assert_eq!(credit(98,3,99),99);
        for n in 0..26 { assert_eq!(initial(initial(n,true),false), n); }
        assert_eq!(rotate(2,3),0);
    }
    #[test]
    fn rollover() {
        let a = Attract {title:3548, demo:1776, scores:592};
        for start in [0, 65000, 65535] {
            for dt in [0,591,592,1775,1776,3547,3548] {
                let t = (start + dt) & 65535;
                assert_eq!(a.title_done(elapsed(t,start)),dt >= 3548);
                assert_eq!(a.demo_done(t,start,false),dt >= 1776);
                assert!(a.demo_done(t,start,true));
                assert_eq!(a.scores_done(elapsed(t,start)),dt >= 592);
            }
        }
        assert!(newer(0,65535));
        assert!(!newer(65535,0));
    }
}

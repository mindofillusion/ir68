//! Combat déterministe sans allocation. L'appelant gère la ligne de vue, les
//! unités de distance, le calendrier des décisions et la résolution du tir.
#[derive(Clone, Copy)]
pub struct FirePolicy {
    pub bias: u16,
    pub aggression: u16,
    pub far_threshold: u16,
}

impl FirePolicy {
    /// Le tirage est réduit à 13 bits. Les distances et les deux premiers
    /// paramètres ont la même unité. Un diviseur nul inhibe la salve.
    #[inline(always)]
    pub fn decide(self, distance: u16, roll: u16) -> bool {
        let mut r = roll & 8191;
        if r <= distance.saturating_add(self.bias) {
            return r >= self.far_threshold;
        }
        let period = distance.saturating_add(self.aggression);
        if period == 0 {
            return false;
        }
        // Au plus 13 soustractions même avec une période de 1.
        let mut step = period;
        while step <= r >> 1 {
            step <<= 1;
        }
        while step >= period {
            if r >= step {
                r -= step;
            }
            step >>= 1;
        }
        r > distance
    }
}

/// Tirage reproductible pour la simulation. Une graine nulle est remplacée.
#[inline(always)]
pub fn roll(seed: &mut u16) -> u16 {
    let mut x = if *seed == 0 { 1 } else { *seed };
    x ^= x << 7;
    x ^= x >> 9;
    x ^= x << 8;
    *seed = x;
    x
}

/// Seuil par essai sur 256. Second essai facultatif, seulement si le premier passe.
#[inline(always)]
pub fn loot(seed: &mut u16, threshold: u8, second: bool) -> bool {
    (roll(seed) as u8) < threshold && (!second || (roll(seed) as u8) < threshold)
}

/// Force totale des impacts confirmés d'une même classe. Un masque nul
/// désactive cette classe. Ne résout pas la dispersion des projectiles.
#[inline(always)]
pub fn damage(mask: u8, class: u8, power: u16) -> u16 {
    if mask & class == 0 {
        0
    } else {
        power
    }
}

/// Réserve signée du jeu représentée sans signe. À zéro l'acteur survit.
/// Une soustraction négative signifie la mort et renvoie `None`.
#[inline(always)]
pub fn remaining(hp: u16, hit: u16) -> Option<u16> {
    hp.checked_sub(hit)
}

/// Avance d'une pose si le contact est resté continu. Après une occultation,
/// reprendre au repos. `poses` doit être inférieur à 255.
#[inline(always)]
pub fn advance(pose: u8, poses: u8, previous: u16, now: u16) -> u8 {
    if pose == 0 || pose >= poses || now.wrapping_sub(previous) != 1 {
        0
    } else {
        pose + 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_decisions() {
        for (bias, aggression) in [(0, 0), (0, 1), (256, 400), (1024, 1500), (0, 65535)] {
            let policy = FirePolicy {
                bias,
                aggression,
                far_threshold: 5000,
            };
            for d in [0u16, 1, 63, 512, 999, 3200, 4279, 4999, 7950, 65535] {
                for r in 0u16..8192 {
                    let p = d.saturating_add(aggression);
                    let expect = if r <= d.saturating_add(bias) {
                        r >= 5000
                    } else {
                        p != 0 && r % p > d
                    };
                    assert_eq!(policy.decide(d, r), expect);
                }
            }
        }
    }
    #[test]
    fn immunity_and_exact_zero() {
        assert_eq!(damage(13, 2, 25), 0);
        assert_eq!(damage(11, 4, 20), 0);
        assert_eq!(damage(11, 8, 40), 40);
        assert_eq!(remaining(5, 5), Some(0));
        assert_eq!(remaining(0, 0), Some(0));
        assert_eq!(remaining(0, 1), None);
    }
    #[test]
    fn contact_break_and_wrap() {
        assert_eq!(advance(1, 3, 65535, 0), 2);
        assert_eq!(advance(2, 3, 0, 1), 3);
        assert_eq!(advance(3, 3, 1, 2), 0);
        assert_eq!(advance(1, 3, 1, 3), 0);
        assert_eq!(advance(0, 3, 1, 2), 0);
    }
    #[test]
    fn deterministic_drop() {
        let mut x = 1;
        let mut y = x;
        for _ in 0..65535 {
            let r = roll(&mut x);
            assert_ne!(r, 0);
            assert_eq!(loot(&mut y, 20, false), (r as u8) < 20);
        }
        assert_eq!(x, 1);
        assert_eq!(y, x);
        assert_ne!(roll(&mut 0), 0);
    }
}

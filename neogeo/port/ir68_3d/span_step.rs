//! Interpolation exacte des arêtes et des profondeurs des solides.
//! Les coordonnées sont déjà bornées par la projection. Le dénominateur
//! est positif. Le résultat est le plancher, y compris à gauche du cadre.

pub(crate) struct Line {
    q: i32,
    delta: i32,
    rem: i32,
    carry: i32,
    d: i32,
}

impl Line {
    #[inline]
    pub(crate) fn new(n: i32, step: i32, d: i32) -> Self {
        let q = n.div_euclid(d);
        let delta = step.div_euclid(d);
        Self { q, delta, rem: n - q*d, carry: step - delta*d, d }
    }

    #[inline(always)]
    pub(crate) fn take(&mut self) -> i32 {
        let current = self.q;
        self.q += self.delta;
        self.rem += self.carry;
        if self.rem >= self.d {
            self.rem -= self.d;
            self.q += 1;
        }
        current
    }
}

#[inline]
pub(crate) fn walk(mut n: i32, step: i32, d: i32, count: usize, mut emit: impl FnMut(usize, i32)) {
    if step == 0 {
        let q = n.div_euclid(d);
        for i in 0..count {
            emit(i, q);
        }
    } else if count < 5 {
        for i in 0..count {
            emit(i, n.div_euclid(d));
            n += step;
        }
    } else {
        // Deux divisions par plage. Le reste est dans [0,d[ après chaque pas.
        let mut line = Line::new(n, step, d);
        for i in 0..count {
            emit(i, line.take());
        }
    }
}

/// Deux produits signés suffisent pour l'aire orientée d'un quadrilatère.
/// Les coordonnées projetées sont comprises entre -4096 et 4095.
#[inline]
pub(crate) fn area([[x0,y0],[x1,y1],[x2,y2],[x3,y3]]: [[i32; 2]; 4]) -> i32 {
    (x0-x2)*(y1-y3) - (y0-y2)*(x1-x3)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_signed() {
        for d in [1, 2, 7, 16, 2047, 2048, 4095, 8191, 131056] {
            for step in [-131056, -49, -1, 0, 1, 16, 131056] {
                for n in [-80001, -1, 0, 1, 80001] {
                    for count in [0, 1, 4, 5, 84] {
                        let mut seen = 0;
                        walk(n, step, d, count, |i, x| {
                            assert_eq!(i, seen);
                            assert_eq!(x, (n + i as i32 * step).div_euclid(d));
                            seen += 1;
                        });
                        assert_eq!(seen, count);
                    }
                }
            }
        }
    }
}

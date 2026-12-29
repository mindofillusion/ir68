#![no_std]
//! Balises d'une course monotone. Le curseur appartient au pilote, pas à la piste.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C)]
pub struct Gate {
    pub metres: u16,
    pub warning_m: u16,
    pub seconds: u16,
    pub points: u16,
    pub repair: u16,
    pub charges: u16,
    pub hold_ticks: u16,
    pub flash_ticks: u16,
    pub voice: u16,
}
impl Gate {
    #[inline(always)]
    pub const fn line(&self) -> u32 {
        (self.metres as u32) << 6
    }
    #[inline(always)]
    pub fn warned(&self, distance: u32) -> bool {
        distance < self.line() && self.line() - distance <= (self.warning_m as u32) << 6
    }
    /// Règles d'attribution plafonnées. Le solde est modifié une seule fois par appel.
    #[inline(always)]
    pub fn credit(
        &self,
        t: &mut u16,
        score: &mut u16,
        hp: &mut u16,
        charges: &mut u16,
        max_hp: u16,
    ) {
        *t = t.saturating_add(self.seconds);
        *score = score.saturating_add(self.points);
        *hp = hp.saturating_add(self.repair).min(max_hp);
        *charges = charges.saturating_add(self.charges);
    }
}
/// Contrôle hôte. Retourne le premier indice refusé, y compris si la balise mord sur la précédente.
pub fn validate(course: &[Gate], finish_m: u16) -> Result<(), usize> {
    let mut previous = 0;
    for (i, g) in course.iter().enumerate() {
        if g.metres <= previous
            || g.metres >= finish_m
            || g.warning_m > g.metres - previous
            || i >= 65535
        {
            return Err(i);
        }
        previous = g.metres;
    }
    Ok(())
}
#[derive(Default, Debug)]
#[repr(transparent)]
pub struct Cursor(pub u16);
impl Cursor {
    /// Nouvelle partie ou départ avancé. Les lignes déjà dépassées ne donnent rien.
    #[inline(always)]
    pub fn reset(&mut self, gates: &[Gate], start: u32) {
        self.0 = 0;
        while let Some(g) = gates.get(self.0 as usize) {
            if g.line() > start {
                break;
            }
            self.0 += 1;
        }
    }
    /// Consommer les balises atteintes en boucle, même si plusieurs tombent sur un tick.
    #[inline(always)]
    pub fn take<'a>(&mut self, gates: &'a [Gate], distance: u32) -> Option<&'a Gate> {
        let gate = gates.get(self.0 as usize)?;
        if distance < gate.line() {
            return None;
        }
        self.0 += 1;
        Some(gate)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const A: Gate = Gate {
        metres: 170,
        warning_m: 70,
        seconds: 11,
        points: 75,
        repair: 2,
        charges: 1,
        hold_ticks: 125,
        flash_ticks: 80,
        voice: 1,
    };
    const B: Gate = Gate {
        metres: 190,
        warning_m: 20,
        seconds: 3,
        ..A
    };
    #[test]
    fn warnings() {
        assert!(!A.warned(6399));
        assert!(A.warned(6400));
        assert!(A.warned(A.line() - 1));
        assert!(!A.warned(A.line()));
    }
    #[test]
    fn ordered() {
        assert_eq!(validate(&[A, B], 220), Ok(()));
        assert_eq!(validate(&[B, A], 220), Err(1));
        assert_eq!(validate(&[A, A], 220), Err(1));
        assert_eq!(validate(&[A], 170), Err(0));
        assert_eq!(validate(&[A, Gate { warning_m: 21, ..B }], 220), Err(1));
    }
    #[test]
    fn exact() {
        let mut c = Cursor::default();
        let p = [A, B];
        assert_eq!(c.take(&p, A.line() - 1), None);
        assert_eq!(c.take(&p, A.line()), Some(&A));
        assert_eq!(c.take(&p, A.line()), None);
        assert_eq!(c.take(&p, 0), None);
    }
    #[test]
    fn fast() {
        let mut c = Cursor::default();
        let p = [A, B];
        let mut sum = 0;
        while let Some(g) = c.take(&p, 250 * 64) {
            sum += g.seconds;
        }
        assert_eq!(sum, 14);
        assert_eq!(c.0, 2);
    }
    #[test]
    fn skip() {
        let mut c = Cursor::default();
        let p = [A, B];
        c.reset(&p, A.line());
        assert_eq!(c.take(&p, B.line()), Some(&B));
        c.reset(&p, 0);
        assert_eq!(c.0, 0);
    }
    #[test]
    fn last_tick() {
        let (mut t, mut p, mut h, mut n) = (0, 65500, 5, 0);
        A.credit(&mut t, &mut p, &mut h, &mut n, 6);
        assert_eq!((t, p, h, n), (11, 65535, 6, 1));
    }
}

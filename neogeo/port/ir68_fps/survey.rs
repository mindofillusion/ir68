//! Curseur de plan indépendant de la pose de jeu, axe Y positif vers le nord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Cursor {
    pub x: u16,
    pub y: u16,
    since: u16,
    period: u16,
}
impl Cursor {
    #[inline(always)]
    pub fn center(x: u16, y: u16) -> Self {
        Self {
            x,
            y,
            since: 0,
            period: 0,
        }
    }
    /// Un front déplace immédiatement. Après un délai, le maintien répète
    /// au plus un pas par appel. La date est un compteur 16 bits cyclique.
    #[inline(always)]
    pub fn move_by(
        &mut self,
        dx: i16,
        dy: i16,
        pressed: bool,
        tick: u16,
        limit: [u16; 2],
        delay: [u16; 2],
    ) -> bool {
        if dx == 0 && dy == 0 {
            self.period = 0;
            return false;
        }
        if !pressed && (self.period == 0 || tick.wrapping_sub(self.since) < self.period) {
            return false;
        }
        self.since = tick;
        self.period = if pressed { delay[0] } else { delay[1] };
        let x = self.x.saturating_add_signed(dx).min(limit[0]);
        let y = self.y.saturating_add_signed(dy).min(limit[1]);
        let changed = x != self.x || y != self.y;
        self.x = x;
        self.y = y;
        changed
    }
}
/// Huit caps anti-horaires, zéro à l'est, tour de 256 unités.
#[inline(always)]
pub const fn octant(angle: u16) -> u16 {
    (angle.wrapping_add(16) >> 5) & 7
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_drift() {
        let mut c = Cursor::center(20, 21);
        assert!(!c.move_by(1, 0, false, 70, [63; 2], [16, 5]));
        assert!(c.move_by(1, -1, true, 65530, [63; 2], [16, 5]));
        assert!(!c.move_by(1, -1, false, 9, [63; 2], [16, 5]));
        assert!(c.move_by(1, -1, false, 10, [63; 2], [16, 5]));
        assert!(c.move_by(1, -1, false, 15, [63; 2], [16, 5]));
        assert!(!c.move_by(0, 0, false, 16, [63; 2], [16, 5]));
        assert!(!c.move_by(1, 0, false, 48, [63; 2], [16, 5]));
        assert_eq!((c.x, c.y), (23, 18));
    }
    #[test]
    fn edge() {
        let mut c = Cursor::center(0, 63);
        assert!(!c.move_by(-1, 1, true, 1, [63; 2], [16, 5]));
        assert!(c.move_by(-1, -1, true, 2, [63; 2], [16, 5]));
        assert_eq!((c.x, c.y), (0, 62));
    }
    #[test]
    fn directions() {
        for a in 0..256 {
            assert_eq!(octant(a), ((a + 16) / 32) % 8);
        }
    }
}

/// Origine d'une fenêtre de `span` cases dans un monde de `size` cases.
/// Garder la fenêtre stable en son intérieur. Recentrer au franchissement.
#[inline(always)]
pub fn window(pos: u16, previous: u16, span: u16, size: u16) -> u16 {
    let max = size.saturating_sub(span);
    if previous <= max && pos >= previous && pos - previous < span {
        return previous;
    }
    pos.saturating_sub(span >> 1).min(max)
}
#[cfg(test)]
#[test]
fn sweep_window() {
    for size in [1, 64, 127, 65535] {
        for span in [1, 21, 35, 64] {
            let mut start = u16::MAX;
            for x in (0..size).chain((0..size).rev()) {
                start = window(x, start, span, size);
                assert!(x >= start && x - start < span && start <= size.saturating_sub(span));
            }
        }
    }
}

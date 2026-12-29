//! Échantillonnage du fond d'une ouverture, en colonnes du premier plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(C)]
pub struct Window {
    pub start: u16,
    pub end: u16,
    pub limit: u16,
}
impl Window {
    #[inline(always)]
    pub fn clipped(lo: u16, hi: u16, limit: u16) -> Self {
        if hi <= lo || hi > 64 || limit == 0 {
            return Self {
                start: 0,
                end: 0,
                limit: 0,
            };
        }
        let trim = (hi - lo).saturating_sub(limit.saturating_mul(3)) / 2;
        Self {
            start: lo + trim,
            end: hi,
            limit,
        }
    }
    #[inline(always)]
    pub fn sample(self, j: u16) -> Option<(u16, u16)> {
        if j >= self.limit || j >= 22 {
            return None;
        }
        let left = self.start + 3 * j;
        if left >= self.end {
            return None;
        }
        Some((left, (left + 1).min(self.end - 1) & !1))
    }
}
#[cfg(test)]
#[test]
fn same_rays() {
    for cap in [7, 11] {
        for lo in 0..64 {
            for hi in lo + 1..=64 {
                let w = Window::clipped(lo, hi, cap);
                let mut x = lo;
                if hi - lo > 3 * cap {
                    x += (hi - lo - 3 * cap) >> 1
                }
                let mut j = 0;
                while j < cap && x < hi {
                    assert_eq!(w.sample(j), Some((x, ((x + 1).min(hi - 1) >> 1) * 2)));
                    j += 1;
                    x += 3;
                }
                assert_eq!(w.sample(j), None);
            }
        }
    }
}

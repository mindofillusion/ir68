//! Modulation de période du lecteur Amiga. Le premier tick démarre la note.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[repr(C)]
pub struct Vibrato {
    pub hold: u16,
    pub reload: u16,
    pub up: u16,
    pub down: u16,
    pub delay: u16,
    pub step: u16,
}
impl Vibrato {
    #[inline(always)]
    pub fn next_period(&mut self, period: u16) -> u16 {
        if self.step == 0 {
            return period;
        }
        if self.delay != 0 {
            self.delay -= 1;
            return period;
        }
        if self.hold != 0 {
            self.hold -= 1;
            return period;
        }
        self.hold = self.reload;
        let p = if self.step < 3 {
            period.wrapping_sub(self.down)
        } else {
            period.wrapping_add(self.up)
        };
        self.step = if self.step == 4 { 1 } else { self.step + 1 };
        p
    }
}
/// # Safety
/// Le pointeur de table doit adresser au moins tick+1 périodes alignées.
#[inline(always)]
pub unsafe fn period_at(table: *const u16, tick: usize) -> u16 {
    core::ptr::read_volatile(table.add(tick))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn delayed() {
        let mut v = Vibrato {
            hold: 1,
            reload: 1,
            up: 4,
            down: 4,
            delay: 6,
            step: 1,
        };
        let mut p = 381;
        for i in 0..15 {
            p = v.next_period(p);
            assert_eq!(
                p,
                [381, 381, 381, 381, 381, 381, 381, 377, 377, 373, 373, 377, 377, 381, 381][i]
            );
        }
    }
    #[test]
    fn off() {
        assert_eq!(Vibrato::default().next_period(300), 300)
    }
    #[test]
    fn table() {
        assert_eq!(unsafe { period_at([123, 127].as_ptr(), 1) }, 127);
    }
}

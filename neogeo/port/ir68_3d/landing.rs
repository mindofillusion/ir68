//! Horloge d'approche en quarts d'image. Une pause fige la position.
//! L'atterrissage n'est validé qu'avec le train verrouillé à altitude nulle.
#[derive(Clone, Copy)]
pub struct Approach {
    pub phase: i32,
    pub paused: bool,
}
impl Approach {
    pub const fn new() -> Self {
        Self {
            phase: 0,
            paused: false,
        }
    }
    #[inline(always)]
    pub fn frame(self) -> i32 {
        self.phase >> 2
    }
    #[inline(always)]
    pub fn tick(&mut self, fast: bool, hold: bool) {
        if hold {
            self.paused = !self.paused;
        }
        if !self.paused {
            self.phase += if fast { 2 } else { 1 };
            if self.phase > 2047 {
                self.phase = 2047;
            }
        }
    }
    #[inline(always)]
    pub fn contact(alt: i32, gear: i32) -> bool {
        (alt | (gear ^ 100)) == 0
    }
}
#[test]
fn timing() {
    let mut a = Approach::new();
    for i in 0..2048 {
        assert_eq!(a.frame(), i / 4);
        a.tick(false, false);
    }
    a.tick(true, false);
    assert_eq!(a.frame(), 511);
    let mut a = Approach::new();
    a.tick(false, true);
    a.tick(true, false);
    assert_eq!(a.phase, 0);
    a.tick(true, true);
    assert_eq!(a.phase, 2);
    assert!(!Approach::contact(0, 99) && !Approach::contact(1, 100) && Approach::contact(0, 100));
}

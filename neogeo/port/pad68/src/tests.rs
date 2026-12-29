use super::*;
#[test]
fn codec() {
    for k in 0..PROFILES {
        let p = Profile::preset(k);
        assert!(p.valid());
        let b = p.wire();
        assert_eq!(Profile::parse(&b), Some(p));
        for i in 0..17 {
            for j in 0..8 {
                let mut c = b;
                c[i] ^= 1 << j;
                assert_eq!(Profile::parse(&c), None);
            }
        }
    }
}
#[test]
fn maps() {
    let mut p = Profile::preset(0);
    assert!(!p.assign(9, 0));
    assert!(p.assign(4, 5));
    assert_eq!(p.remap(32), 16);
    assert!(p.assign(1, OFF));
    assert!(p.assign(2, OFF));
    assert!(p.valid());
    p.map[1] = 0;
    assert!(!p.valid());
    let mut q = Profile::preset(4);
    assert!(!q.assign(8, 9));
    assert!(!Profile::preset(12).valid());
}
#[test]
fn directions() {
    let mut p = Profile::preset(0);
    assert_eq!(p.remap(15), 0);
    p.flags = 3;
    assert_eq!(p.remap(9), 6);
    p.flags = 7;
    assert_eq!(p.remap(9), 2);
}
fn keys(k: u8, s: Sample) -> i32 {
    let p = Profile::preset(k);
    p.remap(Decoder::new().decode(&p, s))
}
#[test]
fn ports() {
    let s = Sample {
        p1: 128,
        p2: 1,
        sys: 4,
        ..Default::default()
    };
    assert_eq!(keys(0, s), 128);
    assert_eq!(keys(2, s), 16);
    assert_eq!(keys(11, s), 257);
    assert_eq!(keys(10, s), 128);
    assert_eq!(keys(1, s), 257);
}
#[test]
fn tile_buttons() {
    assert_eq!(
        keys(
            5,
            Sample {
                panel: 1 << 18,
                ..Default::default()
            }
        ),
        128
    );
}
#[test]
fn coordinates() {
    let s = Sample {
        x: 112,
        y: 145,
        ..Default::default()
    };
    assert_eq!(keys(7, s), 2);
    assert_eq!(keys(8, s), 2);
}
#[test]
fn counters() {
    let p = Profile::preset(4);
    let mut d = Decoder::new();
    for (x, y, k) in [
        (254, 1, 0),
        (255, 0, 0),
        (1, 254, 9),
        (129, 126, 0),
        (125, 130, 6),
    ] {
        assert_eq!(
            d.decode(
                &p,
                Sample {
                    x,
                    y,
                    ..Default::default()
                }
            ),
            k
        );
    }
}
#[test]
fn rotary() {
    let mut d = Decoder::new();
    let p = Profile::preset(9);
    for (x, k) in [(0, 0), (11, 64), (0, 128), (254, 0), (1, 0), (4, 0)] {
        assert_eq!(
            p.remap(d.decode(
                &p,
                Sample {
                    x,
                    ..Default::default()
                }
            )),
            k
        );
    }
}
#[test]
fn levels() {
    assert_eq!(Sample::default().drive(), None);
    for gas in 0..=255 {
        for brake in 0..=255 {
            let s = Sample {
                x: 128,
                gas,
                brake,
                panel: 0x6835,
                ..Default::default()
            };
            let a = s.drive().unwrap();
            assert_eq!(
                (a.steering, a.accelerator, a.brake),
                (128, gas as u8, brake as u8)
            );
            assert_eq!(
                keys(6, s),
                (if gas > 16 { 16 } else { 0 }) | (if brake > 16 { 32 } else { 0 })
            );
        }
    }
}
#[test]
fn proportional() {
    for i in 0..=255 {
        let mut t = Throttle::new();
        assert_eq!((0..255).map(|_| t.step(i, 0, 0)).sum::<i32>(), i);
        assert_eq!((0..255).map(|_| t.step(0, i, 0)).sum::<i32>(), -i);
    }
}
#[test]
fn edges() {
    let mut b = Buttons::default();
    b.update(19);
    b.update(17);
    assert_eq!((b.held, b.pressed, b.released), (17, 0, 2));
}

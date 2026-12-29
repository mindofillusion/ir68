use ir68_2d::{platform::Moving, view::Phase};

#[test]
fn toutes_les_phases_et_les_deux_signes() {
    assert_eq!(Phase::from_q15(32768), Some(Phase::LIVE));
    assert_eq!(Phase::from_q15(32769), None);
    assert_eq!(Phase::from_q15(u16::MAX), None);
    let mut moving = Moving::new([40000, -70000], 32).unwrap();
    assert!(moving.advance([i16::MIN, i16::MAX]));
    let old = [40000, -70000];
    let now = moving.position();
    for q in 0..=32768 {
        let phase = Phase::from_q15(q).unwrap();
        let mut dst = [0; 2];
        phase.write_between(&mut dst, old, now);
        let reference = |x: i32, d: i64| x + ((d * i64::from(q) + 16384) >> 15) as i32;
        let expected = [reference(old[0], -32768), reference(old[1], 32767)];
        assert_eq!(phase.between(old, now), expected);
        assert_eq!(dst, expected);
        assert_eq!(moving.sample(phase), expected);
    }
}

#[test]
fn saut_et_arrondi() {
    let half = Phase::from_q15(16384).unwrap();
    assert_eq!(half.between([10, 10], [9, 11]), [10, 11]);
    assert_eq!(half.between([0, 3], [32768, 4]), [32768, 4]);
    assert_eq!(half.between([0, 3], [-32769, 4]), [-32769, 4]);
    assert_eq!(half.between([i32::MIN, 3], [i32::MAX, 7]), [i32::MAX, 7]);
    assert_eq!(half.between([0, i32::MAX], [2, i32::MIN]), [2, i32::MIN]);
}

#[test]
fn refus_sans_deplacement_residuel() {
    let edge = 1 << 28;
    assert!(Moving::new([0, -edge - 1], 1).is_none());
    assert!(Moving::new([edge + 1, 0], 1).is_none());
    let mut moving = Moving::new([edge - 1, -edge + 1], u16::MAX).unwrap();
    assert!(moving.advance([1, -1]));
    assert!(!moving.advance([1, 10]));
    assert_eq!(moving.delta(), [0, 0]);
    assert_eq!(moving.sample(Phase::from_q15(0).unwrap()), [edge, -edge]);
}

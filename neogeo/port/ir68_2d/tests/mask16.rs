use ir68_2d::mask16::{added, leading, take_first};

#[test]
fn newly_occupied_slots() {
    let mut pending = added(0x0006, 0x8005);
    assert_eq!(leading(pending), 0);
    assert_eq!(take_first(&mut pending), Some(0));
    assert_eq!(take_first(&mut pending), Some(15));
    assert_eq!(take_first(&mut pending), None);
    assert_eq!(leading(pending), 16);
}

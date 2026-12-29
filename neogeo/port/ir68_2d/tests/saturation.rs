use ir68_2d::fixed::saturation::{add_i32, pixel_q8, sub_i32};

#[test]
fn camera_crossing_world_limits() {
    let displacement = sub_i32(i32::MAX, i32::MIN);
    assert_eq!(pixel_q8(add_i32(256, displacement)), i16::MAX);
    assert_eq!(pixel_q8(sub_i32(-256, displacement)), i16::MIN);
}

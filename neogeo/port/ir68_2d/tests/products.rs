use ir68_2d::{map::Grid, platform::{Body, Cell}, ONE};

#[test]
fn signed_velocity_and_diagonals() {
    let grid = Grid::new(4, 4, &[Cell::Air; 16]).unwrap();
    let mut body = Body::spawn(grid, [ONE, ONE], [8, 8]).unwrap();
    for (velocity, speed, balance) in [
        ([0, 0], 0, 0),
        ([-768, 1024], 25 << 16, -(7 << 16)),
        ([1024, -768], 25 << 16, 7 << 16),
        ([i16::MIN, i16::MIN], 1u32 << 31, 0),
        ([-1, 1], 2, 0),
    ] {
        body.velocity = velocity;
        assert_eq!(body.speed_squared(), speed);
        assert_eq!(body.axis_balance(), balance);
    }
}

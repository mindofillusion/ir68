//! Contrats à exécuter uniquement sur le banc autorisé.
use ir68_2d::{
    map::{Grid, Layer, Traffic},
    platform::{Body, Cell, Moving, Shuttle, Slope},
    sprite::Tile,
    ONE as Q,
};

#[test]
fn vertical_budget_and_wrap() {
    let data: Vec<_> = (0..48 * 64)
        .map(|id| Tile::new(id, (id % 255) as u8, false, true).unwrap())
        .collect();
    let blank = Tile::new(0, 0, false, false).unwrap();
    let mut layer = Layer::new(Grid::new(48, 64, &data).unwrap(), blank, 2).unwrap();
    let mut ram = vec![0u16; 0x8800];
    let mut visit = |x: i32, y: i32| {
        let t = layer.draw_strided([x, y], |at, step, words| {
            for (k, v) in words.iter().enumerate() {
                ram[at as usize + k * step as usize] = *v;
            }
        });
        for slot in 2..23 {
            let px = (ram[0x8400 + slot] >> 7) as i32;
            let col = (x + if px > 320 { px - 512 } else { px }) >> 4;
            let scb = ram[0x8200 + slot];
            assert_eq!(scb & 63, 32);
            let start = 496 - (scb >> 7) as i32;
            for line in 0..224 {
                let physical = ((line - start) & 511) >> 4;
                let row = (y + line) >> 4;
                let expected = if (0..48).contains(&col) && (0..64).contains(&row) {
                    data[(row * 48 + col) as usize]
                } else {
                    blank
                };
                let index = slot * 64 + 2 * physical as usize;
                assert_eq!(&ram[index..index + 2], &expected.words());
            }
        }
        t
    };
    assert_eq!(visit(0, 0).words, 693);
    assert_eq!(visit(0, 0), Traffic::default());
    assert_eq!(visit(0, 15).words, 21);
    assert_eq!(
        visit(0, 16),
        Traffic {
            columns: 21,
            words: 63,
            runs: 3
        }
    );
    assert_eq!(visit(16, 32).words, 112);
    for y in 33..=550 {
        visit(16, y);
    }
    for y in (-40..550).rev() {
        visit(16, y);
    }
    for (x, y) in [(0, 490), (97, 512), (-15, 495), (640, 1024), (64, -1)] {
        visit(x, y);
    }
}

#[test]
fn ramp_both_directions_and_fall() {
    let mut map = [Cell::Air; 64];
    map[4 * 8 + 1] = Cell::Solid;
    map[3 * 8 + 2] = Cell::Slope(Slope::UP);
    map[3 * 8 + 3] = Cell::Solid;
    map[3 * 8 + 4] = Cell::Slope(Slope::DOWN);
    map[4 * 8 + 5] = Cell::Solid;
    let grid = Grid::new(8, 8, &map).unwrap();
    let mut b = Body::spawn(grid, [24 * Q, 56 * Q], [8, 8]).unwrap();
    for dir in [1, -1] {
        for _ in 0..56 {
            b.velocity = [dir * 256, 64];
            assert!(b.step(false).ground);
            let [x, y] = b.pixels();
            assert_eq!(
                y,
                if x < 40 {
                    80 - x
                } else if x <= 64 {
                    40
                } else {
                    x - 24
                }
            );
        }
    }
    let mut falling = Body::spawn(grid, [32 * Q, 0], [8, 8]).unwrap();
    falling.velocity = [0, 100 * 256];
    assert!(falling.step(false).ground);
    assert_eq!(falling.pixels()[1], 48);
    falling.velocity = [0, -256];
    assert!(!falling.step(false).ground);
}
#[test]
fn half_ramp_and_subpixels() {
    assert!(Slope::new(3, 17).is_none());
    let mut m = [Cell::Air; 16];
    m[9] = Cell::Slope(Slope::new(16, 8).unwrap());
    let mut b = Body::spawn(Grid::new(4, 4, &m).unwrap(), [16 * Q, 0], [4, 4]).unwrap();
    b.velocity = [0, 60 * 256];
    assert!(b.step(false).ground);
    assert_eq!(b.position()[1], 42 * Q);
    b.velocity = [128, 0];
    assert!(b.step(false).ground);
    assert_eq!(b.position()[1], 42 * Q - 64);
}
#[test]
fn ride_jump_and_drop() {
    let map = Grid::new(8, 8, &[Cell::Air; 64]).unwrap();
    let mut p = Moving::new([8 * Q, 64 * Q], 48).unwrap();
    let mut b = Body::spawn(map, [16 * Q, 48 * Q], [8, 16]).unwrap();
    assert!(p.advance([512, -256]));
    let r = b.step_with(false, &[p]);
    assert_eq!(r.support, Some(0));
    assert_eq!(b.pixels(), [18, 47]);
    p.advance([256, 512]);
    assert_eq!(b.step_with(false, &[p]).support, Some(0));
    assert_eq!(b.pixels(), [19, 49]);
    p.advance([0, 0]);
    b.velocity = [0, -512];
    assert_eq!(b.step_with(false, &[p]).support, None);
    b.velocity = [0, 1024];
    assert_eq!(b.step_with(false, &[p]).support, Some(0));
    b.velocity = [0, 256];
    assert!(!b.step_with(true, &[p]).contacts.ground);
}
#[test]
fn lift_ceiling_and_stationary_passenger() {
    let mut cells = [Cell::Air; 64];
    cells[9] = Cell::Solid;
    let mut b = Body::spawn(Grid::new(8, 8, &cells).unwrap(), [16 * Q, 40 * Q], [8, 8]).unwrap();
    let mut lift = Moving::new([16 * Q, 64 * Q], 16).unwrap();
    lift.advance([0, -20 * 256]);
    assert_eq!(b.step_with(false, &[lift]).support, Some(0));
    lift.advance([0, -10 * 256]);
    let r = b.step_with(false, &[lift]);
    assert!(r.crushed && r.contacts.ceiling);
    assert_eq!(b.pixels()[1], 32);
}
#[test]
fn shuttle_turns_without_drift() {
    let mut p = Shuttle::new([0, 40 * Q], 32, true, 35 * Q, 2 * 256).unwrap();
    for y in [38, 36, 35, 37, 39, 40, 38] {
        assert_eq!(p.tick().position(), [0, y * Q]);
    }
}

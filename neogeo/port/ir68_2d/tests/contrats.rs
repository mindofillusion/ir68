use ir68_2d::{
    animation::{Frame, Mode, Player},
    map::{Camera, Grid, Layer},
    platform::{hit_disk, Body, Cell},
    pool::Pool,
    sprite::{Column, Slots, Tile},
    video::{bands, clipping::Clip},
    ONE,
};

fn tile(n: u32) -> Tile {
    Tile::new(n, 1, false, false).unwrap()
}
#[test]
fn ring_scroll_and_reload() {
    let data: Vec<_> = (0..64 * 32).map(tile).collect();
    let mut plane = Layer::new(Grid::new(64, 32, &data).unwrap(), tile(4000), 1).unwrap();
    let mut vram = [0u16; 0x8800];
    for (pos, expected) in [
        ([0, 0], 21),
        ([1, 0], 0),
        ([16, 0], 1),
        ([48, 0], 2),
        ([32, 0], 1),
        ([-1, 1], 3),
        ([0, 16], 21),
        ([640, 16], 21),
        ([640, 16], 0),
    ] {
        let n = plane
            .draw(pos, |at, words| {
                let i = at as usize;
                vram[i..i + words.len()].copy_from_slice(words)
            })
            .unwrap();
        assert_eq!(n, expected);
        for slot in 1..=21 {
            let px = (vram[0x8400 + slot] >> 7) as i32;
            let x = (if px > 320 { px - 512 } else { px }) + pos[0];
            for j in 0..15 {
                let t = x / 16;
                let r = (pos[1] >> 4) + j;
                let id = if (0..64).contains(&t) {
                    64 * r + t
                } else {
                    4000
                };
                assert_eq!(vram[slot * 64 + (r as usize & 31) * 2], id as u16);
            }
        }
    }
    plane.invalidate();
    assert_eq!(plane.draw([640, 16], |_, _| {}), Ok(21));
}
#[test]
fn scb_bounds_and_diff() {
    assert!(Tile::new(524288, 0, false, false).is_none());
    assert_eq!(
        Tile::new(524287, 255, true, true).unwrap().words(),
        [65535, 0xff73]
    );
    assert!(Slots::new(380, 2).is_none());
    let a = Column::new(3, |_| tile(0)).unwrap();
    let b = Column::new(3, |i| tile((i == 1) as u32)).unwrap();
    let mut runs = Vec::new();
    b.changes(2, Some(&a), 0, |addr, data| {
        runs.push((addr, data.to_vec()))
    })
    .unwrap();
    assert_eq!(runs, vec![(130, vec![1])]);
}
#[test]
fn parallax_and_budget() {
    let data = vec![tile(1); 64 * 32];
    let map = Grid::new(64, 32, &data).unwrap();
    let mut cam = Camera::default();
    cam.focus(&map, [320 * ONE, 224 * ONE]);
    assert_eq!(cam.layer([128, -128]), [80, -56]);
    let b = Layer::new(map, tile(0), 1).unwrap().band();
    assert_eq!(
        bands::plan(&Clip::off(), &[b; 4], &mut [false; 4])
            .unwrap()
            .peak,
        84
    );
    let mut draw = [false; 5];
    assert!(bands::plan(&Clip::off(), &[b; 5], &mut draw).is_err());
    assert_eq!(draw, [false; 5]);
}
#[test]
fn platformer() {
    let mut cells = [Cell::Air; 36];
    cells[3 * 6 + 1] = Cell::OneWay;
    cells[2 * 6 + 3] = Cell::Solid;
    let map = Grid::new(6, 6, &cells).unwrap();
    let mut b = Body::spawn(map, [16 * ONE, 0], [16, 16]).unwrap();
    b.velocity = [0, 80 * 256];
    assert!(b.step(false).ground);
    assert_eq!(b.pixels(), [16, 32]);
    b.velocity = [0, 256];
    assert!(!b.step(true).ground);
    b.velocity = [0, -256];
    b.step(false);
    b.velocity = [80 * 256, 0];
    assert!(b.step(false).wall);
    assert_eq!(b.pixels(), [32, 32]);
    assert!(hit_disk([-16, 3], [16, 3], 3));
}
#[test]
fn animation_and_pool() {
    let frames = [1, 2, 3].map(|value| Frame {
        value,
        ticks: 1.try_into().unwrap(),
    });
    let mut p = Player::new(&frames, Mode::PingPong).unwrap();
    for x in [1, 2, 3, 2, 1, 2] {
        assert_eq!(*p.current(), x);
        p.tick();
    }
    let mut q = Pool::<u8, 2>::new();
    q.spawn(1).unwrap();
    q.spawn(2).unwrap();
    assert_eq!(q.spawn(3), Err(3));
    q.update(|v| *v != 1);
    q.spawn(3).unwrap();
    assert_eq!(q.iter().copied().collect::<Vec<_>>(), [3, 2]);
}

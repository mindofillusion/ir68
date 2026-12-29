use ir68_2d::{map::{Camera, Grid}, ONE};

#[test]
fn ancre_et_centrage() {
    let grid = Grid::new(32, 29, &[0u8; 32 * 29]).unwrap();
    let mut camera = Camera::default();
    let target = [225 * ONE + 1, 200 * ONE + 255];
    camera.focus(&grid, target);
    let centre = camera;
    assert_eq!(camera.pixels(), [65, 88]);
    camera.focus_at(&grid, target, [160, 112]);
    assert_eq!(camera, centre);
    camera.focus_at(&grid, target, [120, 144]);
    assert_eq!(camera.pixels(), [105, 56]);
    assert_eq!(camera.layer([-256, 512]), [-106, 113]);
}

#[test]
fn grille_etroite_et_extremes() {
    let grid = Grid::new(1, 30, &[0u8; 30]).unwrap();
    let mut camera = Camera::default();
    camera.focus_at(&grid, [i32::MAX; 2], [u16::MAX; 2]);
    assert_eq!(camera.pixels(), [0, 256]);
    camera.focus_at(&grid, [i32::MIN; 2], [u16::MAX; 2]);
    assert_eq!(camera, Camera::default());
}

#[test]
fn parallaxe_signee() {
    let grid = Grid::new(128, 128, &[0u8; 128 * 128]).unwrap();
    let mut camera = Camera::default();
    for q in [1, 255, 256, 32767, 32768, 65535, 65536, 65537, 300001] {
        camera.focus_at(&grid, [q; 2], [0, 0]);
        for r in i16::MIN..=i16::MAX {
            let expected = ((i64::from(q) * i64::from(r)) >> 16) as i32;
            assert_eq!(camera.layer([r; 2]), [expected; 2]);
        }
    }
}

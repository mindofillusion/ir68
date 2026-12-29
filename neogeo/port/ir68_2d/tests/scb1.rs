use ir68_2d::sprite::{Column, Tile};

#[test]
fn palette_updates_only_the_attribute_word() {
    let source: ir68_3d::scb1::Tile = Tile::new(0x7_ffff, 9, true, true).unwrap();
    let before = Column::new(3, |_| source).unwrap();
    let after = Column::new(3, |i| if i == 1 { source.with_palette(10) } else { source }).unwrap();
    let mut sends = 0;
    after.changes(2, Some(&before), 0, |address, words| {
        assert_eq!(address, 2 * 64 + 3);
        assert_eq!(words, &[0x0a73]);
        sends += 1;
    }).unwrap();
    assert_eq!(sends, 1);
}

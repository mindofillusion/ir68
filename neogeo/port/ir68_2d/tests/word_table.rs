use ir68_2d::word_table::{expand, offset, sum};

#[test]
fn tile_row_with_repeated_indices() {
    let mut tiles = [0; 256];
    tiles[128] = 0x100;
    tiles[255] = 0x1ff;
    let mut row = [0xffff; 5];
    expand(&[128, 0, 255, 128, 0], &tiles, &mut row);
    offset(&mut row, 0x20);
    assert_eq!(row, [0x120, 0x20, 0x21f, 0x120, 0x20]);
    assert_eq!(sum(&row), 0x49f);
}

use ir68_2d::rom24::{Address, Table};

#[test]
fn animation_offsets_are_shared_with_3d() {
    let offsets: ir68_3d::rom24::Table<2> = Table::from_words([-2, 0x1234]);
    let base = Address::new(0x21000).unwrap();
    assert_eq!(offsets.get(base, 0).unwrap().raw(), 0x20ffe);
    assert_eq!(offsets.get(base, 1).unwrap().raw(), 0x22234);
    assert_eq!(offsets.words()[0].to_be_bytes(), [0xff, 0xfe]);
}

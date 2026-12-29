use ir68_2d::assets::SpriteBank;
#[test]
fn bank_bounds() {
    assert!(SpriteBank::new(524288).is_none());
    let mut b=SpriteBank::new(65535).unwrap();
    let data=[0;256];
    assert_eq!(b.push(&data,0,[0,0],&[3,4]),None);
    assert_eq!(b.push(&data,2,[0,0],&[3]),None);
    assert_eq!(b.push(&data,1,[i16::MIN,0],&[3,4]),None);
    assert_eq!(b.bytes(),b"IRSP\0\x01\0\0\xff\xff");
    assert_eq!(b.push(&data,2,[8,31],&[5,7]),Some(0));
    assert_eq!(b.push(&data,1,[16,8],&[8,9]),Some(1));
    assert_eq!(b.count(),2);
    assert_eq!(&b.bytes()[10..20], &[0,1,0,2,0,8,0,31,5,7]);
}

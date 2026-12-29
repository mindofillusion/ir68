//! Exécution réservée au banc SER5.
use ir68_2d::{sprite::{Actor, Sprite, Slots, Tile},video::transfer::Error};

#[test]
fn actor_pages_and_deltas() {
    let a = Tile::new(1,1,false,false).unwrap();
    let b = Tile::new(2,1,false,false).unwrap();
    let tiles = [a;8];
    let mut second = tiles;
    second[3] = b;
    let slots = Slots::new(20,4).unwrap();
    let pose = Sprite::new(slots,2,&tiles).unwrap();
    let alt = Sprite::new(slots,2,&second).unwrap();
    let mut page = Actor::new(slots);
    let mut runs = vec![];
    page.show(pose,0,10,|at,v|runs.push((at,v.len()))).unwrap();
    assert_eq!(runs.len(),7);
    page.show(pose,0,10,|_,_|panic!()).unwrap();
    runs.clear();
    page.show(pose,1,10,|at,v|runs.push((at,v.len()))).unwrap();
    assert_eq!(runs,vec![(0x8414,4)]);
    runs.clear();
    page.show(alt,1,10,|at,v|runs.push((at,v.len()))).unwrap();
    assert_eq!(runs,vec![(21*64+2,1)]);
    page.hide(|at,v|assert_eq!((at,v),(0x8214,&[0;4][..])));
    page.hide(|_,_|panic!());
    page.show(pose,-64,10,|_,_|panic!()).unwrap();
    let other = Slots::new(120,4).unwrap();
    let other_pose = Sprite::new(other,2,&tiles).unwrap();
    assert_eq!(page.show(other_pose,0,0,|_,_|panic!()),Err(Error::Address));
    let mut back = Actor::new(other);
    let mut count=0;
    back.show(other_pose,0,0,|_,_|count+=1).unwrap();
    assert_eq!(count,7);
    page.invalidate();
    page.show(alt,1,10,|_,_|count+=1).unwrap();
    assert_eq!(count,14);
}

#[test]
fn actor_clip_and_wrap() {
    let tiles = [Tile::new(7,3,false,false).unwrap();32];
    let slots = Slots::new(3,32).unwrap();
    let pose = Sprite::new(slots,1,&tiles).unwrap();
    let mut page = Actor::new(slots);
    let mut ram = vec![65535u16;0x8800];
    for x in [i16::MIN,-512,-511,-336,-17,-16,-15,-1,0,1,15,16,319,320,i16::MAX,0] {
        for y in [0,-15,-16,223,224,1] {
            page.show(pose,x,y,|a,v|ram[a as usize..a as usize+v.len()].copy_from_slice(v)).unwrap();
            for i in 0..32 {
                let left=x as i32+16*i as i32;
                let visible=(-15..320).contains(&left) && (-15..224).contains(&y);
                let slot=3+i;
                let scb=ram[0x8200+slot];
                assert_eq!(scb!=0,visible);
                if visible {
                    assert_eq!(ram[0x8000+slot],0x0fff);
                    assert_eq!(ram[0x8400+slot],(left as u16)<<7);
                    assert_eq!(scb,(((496-y) as u16)<<7)|1);
                }
            }
        }
    }
}

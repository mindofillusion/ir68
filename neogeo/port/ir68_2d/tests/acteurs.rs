//! Exécution réservée au banc SER5.
use ir68_2d::{
    frame::{BoundError,Error,Frame,History,Timing},
    sprite::{Actor,Slots,Sprite,Tile},
    video::transfer::{self,Run},
};

fn tile(id:u32) -> Tile { Tile::new(id,2,false,false).unwrap() }

#[test]
fn first_copy_and_bad_lengths() {
    let mut list=Vec::new();
    transfer::changes(None,&[],0,|_|panic!()).unwrap();
    transfer::changes(None,&[1;32],0,|r|list.push(r)).unwrap();
    assert_eq!(list,[Run{start:0,len:32}]);
    assert_eq!(transfer::changes(Some(&[3]),&[4;2],0,|_|panic!()),Err(transfer::Error::Length));
    assert_eq!(transfer::changes_by(65536,0,|_|panic!(),|_|panic!()),Err(transfer::Error::Length));
}

#[test]
fn read_once_and_split_above_threshold() {
    let mut index=0;
    let mut list=Vec::new();
    transfer::changes_by(12,2,|i| {
        assert_eq!(index,i);
        index+=1;
        matches!(i,1|4|8|9)
    },|r|list.push(r)).unwrap();
    assert_eq!(index,12);
    assert_eq!(list,[Run{start:1,len:4},Run{start:8,len:2}]);
    transfer::changes_by(65535,u16::MAX,|i|i==0 || i==65534,
        |r|list.push(r)).unwrap();
    assert_eq!(list[2],Run{start:0,len:65535});
}

#[test]
fn threshold_and_word_cost() {
    const T:Timing=Timing{fixed:0,run:400,word:24,switch:0};
    assert_eq!(T.gap(),16);
    assert_eq!(transfer::gap(0,0),u16::MAX);
    assert_eq!(transfer::gap(1,u32::MAX),u16::MAX);
    let s=Slots::new(1,1).unwrap();
    let a=[tile(1);16];
    let b=[tile(2);16];
    let mut p=Actor::new(s);
    p.show(Sprite::new(s,16,&a).unwrap(),0,0,|_,_|{}).unwrap();
    let pose=Sprite::new(s,16,&b).unwrap();
    let mut f=Frame::<32,16>::new();
    for (gap,words,runs,cycles) in [(0,16,16,6784),(1,31,1,1144),(T.gap(),31,1,1144)] {
        let pending=f.prepare(&mut p,|a,c|c.actor_gap(a,Some((pose,[0,0])),gap)).unwrap();
        let u=pending.usage();
        assert_eq!((u.words,u.runs,u.cycles(T)),(words,runs,Some(cycles)));
        drop(pending);
    }
}

#[test]
fn skip_middle_column_and_preserve_stride() {
    let s=Slots::new(2,3).unwrap();
    let old=[tile(1);9];
    let mut new=old;
    for i in [0,2,6,8] { new[i]=tile(3); }
    let mut page=Actor::new(s);
    page.show(Sprite::new(s,3,&old).unwrap(),0,0,|_,_|{}).unwrap();
    let pose=Sprite::new(s,3,&new).unwrap();
    let mut writes=Vec::new();
    page.show_gap(pose,0,0,u16::MAX,|a,w|writes.push((a,w.to_vec()))).unwrap();
    let expected=vec![3,512,1,512,3];
    assert_eq!(writes,[(128,expected.clone()),(256,expected)]);
    page.show_gap(pose,0,0,1,|_,_|panic!()).unwrap();
}

#[test]
fn short_buffer_retry_uses_published_pose() {
    let s=Slots::new(1,1).unwrap();
    let old=[tile(1);16];
    let new=[tile(2);16];
    let mut page=Actor::new(s);
    page.show(Sprite::new(s,16,&old).unwrap(),0,0,|_,_|{}).unwrap();
    let pose=Some((Sprite::new(s,16,&new).unwrap(),[0,0]));
    let mut history=History::new(page);
    let mut f=Frame::<16,16>::new();
    let error=f.prepare_bounded_into(&mut history,|a,c|c.actor_gap(a,pose,1)).err();
    assert_eq!(error,Some(BoundError::Frame(Error::Words)));
    let ready=f.prepare_into(&mut history,|a,c|c.actor(a,pose)).unwrap();
    let u=ready.publish(|_,step,w|assert_eq!((step,w),(1,&[2][..])));
    assert_eq!((u.words,u.runs),(16,16));
    f.prepare_into(&mut history,|a,c|c.actor_gap(a,pose,1)).unwrap().publish(|_,_,_|panic!());
}

#[test]
fn invalidation_and_replacement_height() {
    let s=Slots::new(5,1).unwrap();
    let data=[tile(4);4];
    let short=Sprite::new(s,2,&data[..2]).unwrap();
    let tall=Sprite::new(s,4,&data).unwrap();
    let mut page=Actor::new(s);
    page.show(short,0,0,|_,_|{}).unwrap();
    for reset in [false,true] {
        if reset { page.invalidate() }
        let mut scb=Vec::new();
        page.show_gap(tall,0,0,16,|a,w|if a<0x8000 {scb.push((a,w.len()))}).unwrap();
        assert_eq!(scb,[(320,8)]);
    }
}


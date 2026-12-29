//! Exécution réservée au banc SER5. Tuiles synthétiques.
use ir68_2d::{
    frame::{BoundError,Error,Frame},
    pool::Pool,
    sprite::{Actor,Slots,Tile},
    volley::{Quad,Quads},
};

fn pose(base:u32) -> [Tile;4] {
    core::array::from_fn(|i|Tile::new(base+i as u32,2+i as u8,i&1!=0,i>1).unwrap())
}

#[test]
fn full_group_and_static_repeat() {
    let a = pose(1);
    let b = pose(0x70000);
    let mut group = Quads::<2>::new(3).unwrap();
    let mut pool = Pool::new();
    pool.spawn(Quad { xy:[10,20],tiles:&a }).unwrap();
    pool.spawn(Quad { xy:[42,24],tiles:&b }).unwrap();
    let mut commands = Vec::new();
    assert_eq!(group.draw(&pool,|at,step,w|commands.push((at,step,w.to_vec()))),2);
    assert_eq!(commands.len(),7);
    for i in 0..4 {
        let row = i/2;
        let part = i&1;
        let words = vec![a[row].words()[part],a[row+2].words()[part],
                         b[row].words()[part],b[row+2].words()[part]];
        assert_eq!(commands[i],(3*64+i as u16,64,words));
    }
    assert_eq!(commands[4],(0x8003,1,vec![0xfff;4]));
    assert_eq!(commands[5],(0x8403,1,vec![10<<7,26<<7,42<<7,58<<7]));
    assert_eq!(commands[6].0,0x8203);
    assert_eq!(group.draw(&pool,|_,_,_|panic!()),2);
    group.invalidate();
    let mut words = 0;
    group.draw(&pool,|_,_,w|words+=w.len());
    assert_eq!(words,28);
}

#[test]
fn single_tile_update_uses_physical_stride() {
    let a = pose(1);
    let mut b = a;
    b[3] = Tile::new(89,5,true,true).unwrap();
    let mut group = Quads::<2>::new(6).unwrap();
    let mut pool = Pool::new();
    for x in [0,32] { pool.spawn(Quad { xy:[x,0],tiles:&a }).unwrap() }
    group.draw(&pool,|_,_,_|{});
    pool.update(|q|{ if q.xy[0]==32 { q.tiles=&b } true });
    let mut changes = Vec::new();
    group.draw(&pool,|at,step,w|changes.push((at,step,w.to_vec())));
    assert_eq!(changes,vec![(9*64+2,64,vec![89])]);
}

#[test]
fn clipping_and_compaction_preserve_tile_order() {
    let a = pose(42);
    let b = pose(50);
    let mut page = Quads::<4>::new(1).unwrap();
    let mut pool = Pool::new();
    for (xy,tiles) in [([-32,0],&a),([-16,-31],&a),([304,223],&b),([320,0],&a)] {
        pool.spawn(Quad {xy,tiles}).unwrap();
    }
    let mut cmds = Vec::new();
    assert_eq!(page.draw(&pool,|at,_,w|cmds.push((at,w.to_vec()))),2);
    assert_eq!(cmds[0],(64,vec![44,50]));
    assert_eq!(cmds[5],(0x8401,vec![0,304<<7]));
    assert_eq!(&cmds[6].1[2..],&[0;6]);
    pool.update(|q|q.xy[0]>=0);
    cmds.clear();
    assert_eq!(page.draw(&pool,|at,_,w|cmds.push((at,w.to_vec()))),1);
    assert_eq!(cmds[0],(64,vec![50]));
    assert_eq!(cmds.last().unwrap().1[1],0);
    pool.update(|_|false);
    cmds.clear();
    assert_eq!(page.draw(&pool,|at,_,w|cmds.push((at,w.to_vec()))),0);
    assert_eq!(cmds,vec![(0x8201,vec![0])]);
}

#[test]
fn rejected_or_discarded_page_can_be_replayed() {
    let a = pose(1);
    let mut pool = Pool::new();
    pool.spawn(Quad {xy:[20,20],tiles:&a}).unwrap();
    let mut page = Quads::<1>::new(379).unwrap();
    let mut small = Frame::<13,7>::new();
    let mut frame = Frame::<14,7>::new();
    assert_eq!(small.prepare_bounded(&mut page,|p,out|out.quads(p,&pool)).err(),
               Some(BoundError::Frame(Error::Words)));
    let ready = frame.prepare_bounded(&mut page,|p,out|out.quads(p,&pool)).unwrap();
    let u = ready.usage();
    assert_eq!((u.words(),u.runs(),u.switches(),u.reserved()),(14,7,2,2));
    drop(ready);
    let exact = frame.prepare(&mut page,|p,out|out.quads(p,&pool)).unwrap();
    assert_eq!((exact.usage().peak,exact.usage().words),(2,14));
    exact.publish(|_,_,_|{});
    let steady = frame.prepare_bounded(&mut page,|p,out|out.quads(p,&pool)).unwrap();
    assert_eq!(steady.usage().words(),0);
}

#[test]
fn preheated_page_and_worst_case_12() {
    let a = pose(1);
    let mut page = Quads::<12>::new(56).unwrap();
    let mut pool = Pool::new();
    let mut frame = Frame::<144,6>::new();
    let empty = frame.prepare_bounded(&mut page,|p,out|out.quads(p,&pool)).unwrap();
    assert_eq!((empty.usage().runs(),empty.usage().words()),(2,48));
    empty.publish(|_,_,_|{});
    for x in 0..12 { pool.spawn(Quad {xy:[x*24,140],tiles:&a}).unwrap() }
    let ready = frame.prepare_bounded(&mut page,|p,out|out.quads(p,&pool)).unwrap();
    let u = ready.publish(|_,_,_|{});
    assert_eq!((u.words(),u.runs(),u.switches(),u.reserved()),(144,6,2,24));
    pool.update(|q|{ q.xy[0]+=1; true });
    let moving = frame.prepare(&mut page,|p,out|out.quads(p,&pool)).unwrap();
    assert_eq!((moving.usage().words,moving.usage().runs,moving.usage().peak),(24,1,24));
}

#[test]
fn slot_limits_and_overlap_when_hidden() {
    assert!(Quads::<0>::new(1).is_none());
    assert!(Quads::<49>::new(1).is_none());
    assert!(Quads::<48>::new(285).is_some());
    assert!(Quads::<1>::new(380).is_none());
    let mut frame = Frame::<96,8>::new();
    let mut state = (Quads::<12>::new(32).unwrap(),Actor::new(Slots::new(55,2).unwrap()));
    let pool = Pool::new();
    let err = frame.prepare_bounded(&mut state,|p,out|{
        out.quads(&mut p.0,&pool);
        out.actor(&mut p.1,None);
    }).err();
    assert_eq!(err,Some(BoundError::Frame(Error::Overlap(55))));
}

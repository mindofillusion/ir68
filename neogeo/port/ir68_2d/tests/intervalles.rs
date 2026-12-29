//! Réservé au banc SER5. Jeux d'essai synthétiques.
use ir68_2d::{
    frame::{BoundError,Error,Frame,History,Timing},
    fx::Variant,
    pool::Pool,
    sprite::Tile,
    volley::{Quad,Quads,Volley},
};

const T:Timing=Timing{fixed:70,word:24,run:400,switch:32};
fn tile(id:u32,p:u8)->Tile { Tile::new(id,p,false,false).unwrap() }

#[test]
fn gap_thresholds() {
    assert_eq!(T.gap(),16);
    assert_eq!(Timing{word:0,..T}.gap(),u16::MAX);
    assert_eq!(Timing{word:1,run:u32::MAX,..T}.gap(),u16::MAX);
    assert_eq!(Timing{run:0,..T}.gap(),0);
    assert_eq!(Timing{run:48,..T}.gap(),2);
}

fn shots(changed:&[usize])->Pool<[i16;2],32> {
    let mut q=Pool::new();
    for i in 0..32 {
        q.spawn([20+if changed.contains(&i) {1} else {0},60]).unwrap();
    }
    q
}

#[test]
fn largest_gap_and_stable_first_tie() {
    let mut v=Volley::<32>::new(1).unwrap();
    let t=tile(3,2);
    v.draw(&shots(&[]),t,|x|*x,|_,_,_|{});
    for (positions,keep,want) in [
        (vec![0,31],16,vec![(0x8401,1),(0x8420,1)]),
        (vec![0,17],16,vec![(0x8401,18)]),
        (vec![0,18],16,vec![(0x8401,1),(0x8413,1)]),
        (vec![0,3,6],0,vec![(0x8401,1),(0x8404,4)]),
        (vec![0,3,8],0,vec![(0x8401,4),(0x8409,1)]),
        (vec![0,1,2],0,vec![(0x8401,3)]),
        (vec![0,31],u16::MAX,vec![(0x8401,32)]),
    ] {
        let mut page=v.clone();
        let mut got=Vec::new();
        page.draw_split(&shots(&positions),t,|x|*x,keep,|a,s,d|{
            assert_eq!(s,1);
            got.push((a,d.len()));
        });
        assert_eq!(got,want);
    }
}

#[test]
fn capacity_failure_and_retry() {
    let mut v=Volley::<32>::new(1).unwrap();
    let t=tile(3,2);
    v.draw(&shots(&[]),t,|x|*x,|_,_,_|{});
    let mut h=History::new(v);
    let mut small=Frame::<32,1>::new();
    let q=shots(&[0,31]);
    let e=small.prepare_bounded_into(&mut h,|s,c|c.volley_split(s,&q,t,|x|*x,T.gap())).err();
    assert_eq!(e,Some(BoundError::Frame(Error::Runs)));
    let ready=small.prepare_into(&mut h,|s,c|c.volley(s,&q,t,|x|*x)).unwrap();
    assert_eq!(ready.usage().words,32);
    drop(ready);
    let mut frame=Frame::<2,2>::coalesced(96);
    let p=frame.prepare_into(&mut h,|s,c|c.volley_split(s,&q,t,|x|*x,T.gap())).unwrap();
    assert_eq!((p.usage().words,p.usage().runs,p.usage().peak),(2,2,32));
    p.publish(|_,_,_|{});
    let unchanged=frame.prepare_into(&mut h,|s,c|c.volley(s,&q,t,|x|*x)).unwrap();
    assert_eq!(unchanged.usage().words,0);
}

fn effects<'a>(a:&'a [Tile;4],b:&'a [Tile;4],change:bool)->Pool<Quad<'a>,12> {
    let mut items=Pool::new();
    for i in 0..12 {
        let edited=change && (i==0 || i==11);
        let d=if edited {1} else {0};
        items.spawn(Quad{xy:[20+i*18+d,24+d],tiles:if edited {b} else {a}}).unwrap();
    }
    items
}

#[test]
fn six_registers_and_budget() {
    let a=[tile(1,2);4];
    let b=[tile(2,3);4];
    let mut q=Quads::<12>::new(4).unwrap();
    let mut f=Frame::<200,12>::new();
    let full=f.prepare(&mut q,|p,c|c.quads_split(p,&effects(&a,&b,false),T.gap())).unwrap();
    assert_eq!((full.usage().words,full.usage().runs),(168,7));
    full.publish(|_,_,_|{});
    let items=effects(&a,&b,true);
    let old=f.prepare(&mut q,|p,c|c.quads(p,&items)).unwrap();
    let base=old.usage();
    drop(old);
    let new=f.prepare(&mut q,|p,c|c.quads_split(p,&items,T.gap())).unwrap();
    let u=new.usage();
    assert_eq!((base.words,base.runs),(144,6));
    assert_eq!((u.words,u.runs,u.switches,u.reserved,u.peak),(24,12,2,24,24));
    assert_eq!(base.cycles(T).unwrap()-u.cycles(T).unwrap(),480);
    let profile=Variant::quads_split(true,10,20,30,40);
    assert_eq!((profile.shared.runs,profile.each.words),(12,14));
    let mut ports=Vec::new();
    new.publish(|at,step,words|ports.push((at,step,words.len())));
    assert_eq!(ports[0],(4*64,64,2));
    assert_eq!(ports[1],(26*64,64,2));
    assert_eq!(ports[9],(0x8400+26,1,2));
}

fn write(vram:&mut [u16],at:u16,step:u16,d:&[u16]) {
    for (i,&word) in d.iter().enumerate() { vram[at as usize+i*step as usize]=word }
}

#[test]
fn same_vram_after_clipping_hiding_and_reload() {
    let a=[tile(3,1);4];
    let b=[tile(0x60004,5);4];
    let mut p=Quads::<12>::new(5).unwrap();
    let mut q=p.clone();
    let mut direct=vec![0xa55a;0x8800];
    let mut split=direct.clone();
    for i in 0..8 {
        let mut pool=effects(&a,&b,i%2==1);
        if i==2 { pool.update(|e|{e.xy[0]-=50;true}); }
        if i==3 { pool.update(|e|{e.xy[0]+=200;true}); }
        if i==4 { pool.clear(); }
        if i==6 { p.invalidate();q.invalidate(); }
        let count=p.draw(&pool,|at,s,d|write(&mut direct,at,s,d));
        assert_eq!(q.draw_split(&pool,0,|at,s,d|write(&mut split,at,s,d)),count);
        assert_eq!(direct,split);
    }
}

#[test]
fn unchanged_hidden_prefix_and_reentry() {
    let mut v=Volley::<32>::new(4).unwrap();
    let empty=Pool::<[i16;2],32>::new();
    let t=tile(9,1);
    let mut commands=0;
    v.draw_split(&empty,t,|x|*x,0,|_,_,_|commands+=1);
    assert_eq!(commands,4);
    v.draw_split(&empty,t,|x|*x,0,|_,_,_|panic!());
    let mut lengths=Vec::new();
    v.draw_split(&shots(&[1,30]),t,|x|*x,0,|_,_,d|lengths.push(d.len()));
    assert_eq!(lengths,[32,32]);
}


use ir68_2d::{anim5::Anim5,scanlines::{State,Bands,Error}};
fn chunk(k:&[u8;4],d:&[u8])->Vec<u8>{
    let mut v=k.to_vec(); v.extend((d.len() as u32).to_be_bytes());v.extend(d);
    if d.len()&1==1{v.push(0)}v
}
fn anim(second:&[u8])->Vec<u8>{
    let mut h=[0;20];h[1]=16;h[3]=2;h[8]=1;h[10]=1;
    let mut start=b"ILBM".to_vec();
    start.extend(chunk(b"BMHD",&h));start.extend(chunk(b"CMAP",&[0,0,0,255,255,255]));
    start.extend(chunk(b"BODY",&[255,0,255,0]));
    let mut a=b"ANIM".to_vec();a.extend(chunk(b"FORM",&start));
    for d in [&[0,0,0,4,1,0,2,128,0][..],second]{
        let mut frame=b"ILBM".to_vec();let mut head=[0;40];head[0]=5;head[17]=4;
        frame.extend(chunk(b"ANHD",&head));frame.extend(chunk(b"DLTA",d));
        a.extend(chunk(b"FORM",&frame));
    }
    chunk(b"FORM",&a)
}
#[test]
fn two_buffers(){
    let v=anim(&[0,0,0,4,0,1,129,255]);
    let mut a=Anim5::open(&v).unwrap();
    assert!(a.advance().unwrap());assert_eq!(a.bitmap().index(0,1),Some(1));
    assert_eq!(a.relative_time(),4);assert!(a.advance().unwrap());
    assert_eq!(a.bitmap().index(0,1),Some(0));assert_eq!(a.bitmap().index(8,0),Some(1));
    assert!(!a.advance().unwrap());
}
#[test]
fn bad_delta(){
    for d in [&[0,0,0,4,1,0,3,200,0][..],&[0,0,0,4,1,130],&[0,0,0,2],&[0,0,0,4,1,3]]{
        let b=anim(d);let mut a=Anim5::open(&b).unwrap();a.advance().unwrap();
        assert!(a.advance().is_err());assert!(a.advance().is_err());
        assert_eq!(a.bitmap().index(0,0),Some(1));
    }
}
#[test]
fn short_form(){
    let b=anim(&[]);for i in 0..b.len(){assert!(Anim5::open(&b[..i]).is_err())}
}
#[test]
fn split_tile(){
    let s=State::default();let t=State{x:[-1,3],palette:1};
    let mut b=Bands::<2>::new(32,s).unwrap();b.change(3,s).unwrap();
    assert_eq!(b.change(2,t),Err(Error::Order));b.change(8,t).unwrap();
    assert_eq!(b.change(9,s),Err(Error::Capacity));
    let mut tile=[0;256];b.tile(0,0,0,|x,_,p|(x+100*p as i32) as u16,&mut tile).unwrap();
    assert_eq!((tile[112],tile[128]),(0,99));
    assert_eq!(b.at(32),None);
    assert_eq!(b.tile(1,0,17,|_,_,_|0,&mut tile),Err(Error::Height));
}
#[test]
fn adjacent_changes(){
    let s=State::default();let t=State{x:[0,1],palette:0};
    let mut a=Bands::<4>::new(224,s).unwrap();
    let mut b=Bands::<3>::new(224,s).unwrap();
    a.change(16,t).unwrap();a.change(64,s).unwrap();a.change(160,t).unwrap();
    b.change(64,t).unwrap();b.change(128,s).unwrap();
    let mut spans=Vec::new();a.changes(&b,|x,y|spans.push((x,y))).unwrap();
    assert_eq!(spans,[(16,128),(160,224)]);
}

//! Exécution différée sur SER5.
use ir68_2d::{
    frame::{History,Frame,Error,BoundError},
    map::{Grid,Layer,COLS},
    sprite::Tile,volley::Volley,pool::Pool,
};

fn tile() -> Tile { Tile::new(1,2,false,false).unwrap() }
fn layer(first:u16) -> Layer<'static> {
    static DATA:[Tile;1]=[match Tile::new(1,2,false,false) { Some(t)=>t,None=>panic!() }];
    Layer::new(Grid::new(1,1,&DATA).unwrap(),tile(),first).unwrap()
}

#[test]
fn empty_publication_and_drop() {
    let mut h=History::from_pair([1,100]);
    let mut f=Frame::<0,0>::new();
    for x in 1..5 {
        let p=f.prepare_into(&mut h,|s,_|{assert_eq!(*s,x);*s=99;}).unwrap();
        drop(p);
        assert_eq!(*h.current(),x);
        let p=f.prepare_into(&mut h,|s,_|*s+=1).unwrap();
        assert_eq!(p.publish(|_,_,_|panic!()).words,0);
        assert_eq!(*h.current(),x+1);
    }
}

#[test]
fn refused_preload_is_retried() {
    let mut h=History::new(layer(1).preload([0,511]));
    let mut small=Frame::<1,1>::new();
    let err=small.prepare_into(&mut h,|p,out|out.preload(p,3)).err();
    assert_eq!(err,Some(Error::Words));
    assert_eq!(h.current().remaining(),COLS);
    let mut f=Frame::<256,16>::new();
    let ready=f.prepare_bounded_into(&mut h,|p,out|out.preload(p,3)).unwrap();
    assert_eq!(ready.usage().words(),21+3*32);
    ready.publish(|_,_,_|{});
    assert_eq!(h.current().remaining(),COLS-3);
}

#[test]
fn exact_stream_matches_the_single_history() {
    let mut page=layer(1);
    let mut h=History::new(page.clone());
    let mut f=Frame::<1024,96>::new();
    for pos in [Some([0,0]),Some([16,16]),Some([16,16]),None,Some([-1,511])] {
        let mut a=Vec::new();
        let mut b=Vec::new();
        let u=f.prepare(&mut page,|s,out|out.layer(s,pos)).unwrap()
            .publish(|x,y,w|a.push((x,y,w.to_vec())));
        let v=f.prepare_into(&mut h,|s,out|out.layer(s,pos)).unwrap()
            .publish(|x,y,w|b.push((x,y,w.to_vec())));
        assert_eq!((u,a),(v,b));
    }
}

#[test]
fn rejected_97_then_exact() {
    let mut h=History::new((layer(1),Volley::<76>::new(22).unwrap(),0));
    let mut f=Frame::<1200,96>::new();
    let shots=Pool::<[i16;2],76>::new();
    let err=f.prepare_bounded_into(&mut h,|s,out|{
        s.2=9;
        out.layer(&mut s.0,Some([0,0]));
        out.volley(&mut s.1,&shots,tile(),|xy|*xy);
    }).err();
    assert_eq!(err,Some(BoundError::Reservations{required:97}));
    let p=f.prepare_into(&mut h,|s,out|{
        assert_eq!(s.2,0);
        out.layer(&mut s.0,Some([0,0]));
        out.volley(&mut s.1,&shots,tile(),|xy|*xy);
    }).unwrap();
    assert_eq!(p.usage().peak,21);
    p.publish(|_,_,_|{});
}

#[test]
fn external_invalidation_reaches_the_next_draft() {
    let mut h=History::new(layer(1));
    let mut f=Frame::<1024,96>::new();
    for expected in [693,0,693] {
        let p=f.prepare_bounded_into(&mut h,|s,out|out.layer(s,Some([0,0]))).unwrap();
        assert_eq!(p.publish(|_,_,_|{}).words(),expected);
        if expected==0 { h.current_mut().invalidate() }
    }
}

#[test]
fn abandoned_activation_keeps_the_hidden_plan() {
    let mut h=History::new(layer(1).preload([16,16]));
    let mut f=Frame::<1024,96>::new();
    f.prepare_into(&mut h,|s,out|out.preload(s,COLS)).unwrap().publish(|_,_,_|{});
    let p=f.prepare_into(&mut h,|s,out|assert!(out.activate(s,None))).unwrap();
    drop(p);
    assert!(!h.current().visible());
    let p=f.prepare_into(&mut h,|s,out|assert!(out.activate(s,None))).unwrap();
    assert_eq!(p.publish(|_,_,_|{}).words,COLS as usize);
    assert!(h.current().visible());
}


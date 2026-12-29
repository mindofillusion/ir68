//! Exécution différée sur SER5. Le mode borné ne divulgue pas de pic exact.
use ir68_2d::{
    frame::{BoundError,Error,Frame,Timing},
    map::{Grid,Layer},
    pool::Pool,
    sprite::{Actor,Slots,Sprite,Tile},
    video::anchor::Window,
    volley::Volley,
};

fn tile() -> Tile { Tile::new(1,2,false,false).unwrap() }

#[test]
fn same_commands_and_timing_at_96() {
    let palette = [tile()];
    let grid = Grid::new(1,1,&palette).unwrap();
    let mut exact = (Layer::new(grid,tile(),1).unwrap(),Volley::<75>::new(22).unwrap());
    let mut bounded = exact.clone();
    let mut frame = Frame::<1200,96>::new();
    let mut shots = Pool::new();
    for _ in 0..75 { shots.spawn([120,208]).unwrap() }
    let timing = Timing { fixed:80,word:24,run:400,switch:32 };
    for xy in [[0,0],[16,16],[17,17],[17,17],[0,0]] {
        let ready = frame.prepare(&mut exact,|p,out| {
            out.layer(&mut p.0,Some(xy));
            out.volley(&mut p.1,&shots,tile(),|s|*s);
        }).unwrap();
        let mut a = Vec::new();
        let u = ready.publish(|at,step,w|a.push((at,step,w.to_vec())));
        let ready = frame.prepare_bounded(&mut bounded,|p,out| {
            out.layer(&mut p.0,Some(xy));
            out.volley(&mut p.1,&shots,tile(),|s|*s);
        }).unwrap();
        let mut b = Vec::new();
        let v = ready.usage();
        assert_eq!((v.words(),v.runs(),v.switches()),(u.words,u.runs,u.switches));
        assert_eq!((v.reserved(),u.peak),(96,96));
        assert_eq!(v.cycles(timing),u.cycles(timing));
        assert_eq!(v.schedule(Window::MVS,0,100,timing).map(|p|p.wait),
                   u.schedule(Window::MVS,0,100,timing).map(|p|p.wait));
        assert_eq!(ready.publish(|at,step,w|b.push((at,step,w.to_vec()))),v);
        assert_eq!(a,b);
    }
}

#[test]
fn reservations_over_96_can_retry_exact() {
    let tiles = [tile()];
    let grid = Grid::new(1,1,&tiles).unwrap();
    let mut page = (Layer::new(grid,tile(),1).unwrap(),Volley::<76>::new(22).unwrap());
    let mut frame = Frame::<1200,96>::new();
    let mut shots = Pool::new();
    for _ in 0..75 { shots.spawn([120,208]).unwrap() }
    shots.spawn([120,192]).unwrap();
    let err = frame.prepare_bounded(&mut page,|p,out| {
        out.layer(&mut p.0,Some([0,0]));
        out.volley(&mut p.1,&shots,tile(),|s|*s);
    }).err();
    assert_eq!(err,Some(BoundError::Reservations { required:97 }));
    let ready = frame.prepare(&mut page,|p,out| {
        out.layer(&mut p.0,Some([0,0]));
        out.volley(&mut p.1,&shots,tile(),|s|*s);
    }).unwrap();
    let u = ready.usage();
    assert_eq!((u.reserved,u.peak,u.words),(97,96,693+76*5));
}

#[test]
fn disjoint_hidden_slots_at_word_and_map_boundaries() {
    let mut actors = [
        Actor::new(Slots::new(1,15).unwrap()),
        Actor::new(Slots::new(16,16).unwrap()),
        Actor::new(Slots::new(32,1).unwrap()),
        Actor::new(Slots::new(350,31).unwrap()),
    ];
    let mut frame = Frame::<64,4>::new();
    let ready = frame.prepare_bounded(&mut actors,|pages,out|{
        for a in pages { out.actor(a,None) }
    }).unwrap();
    assert_eq!(ready.usage().reserved(),63);
    assert_eq!(ready.publish(|_,_,_|{}).words(),63);
    let ready = frame.prepare(&mut actors,|pages,out|{
        for a in pages { out.actor(a,None) }
    }).unwrap();
    let u = ready.usage();
    assert_eq!((u.reserved,u.peak,u.words),(63,0,0));
}

#[test]
fn first_overlap_and_retry_after_error() {
    let mut frame = Frame::<96,8>::new();
    for (first,len,other,count,clash) in [
        (15,2,16,2,16),(34,4,13,39,34),(359,22,352,29,359),(1,32,1,1,1)
    ] {
        let mut state = (Actor::new(Slots::new(first,len).unwrap()),
                         Actor::new(Slots::new(other,count).unwrap()));
        let fail = frame.prepare_bounded(&mut state,|p,out|{
            out.actor(&mut p.0,None);
            out.actor(&mut p.1,None);
        }).err();
        assert_eq!(fail,Some(BoundError::Frame(Error::Overlap(clash))));
        let ready = frame.prepare(&mut state,|p,out|out.actor(&mut p.0,None)).unwrap();
        assert_eq!(ready.usage().words,len as usize);
    }
}

#[test]
fn discard_and_capacity_checks_keep_history() {
    let slots = Slots::new(15,1).unwrap();
    let tiles = [tile()];
    let pose = Sprite::new(slots,1,&tiles).unwrap();
    let mut actor = Actor::new(slots);
    let mut ram = Frame::<5,4>::new();
    let mut small = Frame::<4,4>::new();
    let mut short = Frame::<5,3>::new();
    assert_eq!(small.prepare_bounded(&mut actor,|a,f|f.actor(a,Some((pose,[0,0])))).err(),
               Some(BoundError::Frame(Error::Words)));
    assert_eq!(short.prepare_bounded(&mut actor,|a,f|f.actor(a,Some((pose,[0,0])))).err(),
               Some(BoundError::Frame(Error::Runs)));
    let ready = ram.prepare_bounded(&mut actor,|a,f|f.actor(a,Some((pose,[0,0])))).unwrap();
    assert_eq!(ready.usage().words(),5);
    drop(ready);
    let ready = ram.prepare_bounded(&mut actor,|a,f|f.actor(a,Some((pose,[0,0])))).unwrap();
    assert_eq!(ready.publish(|_,_,_|{}).words(),5);
    let ready = ram.prepare(&mut actor,|a,f|f.actor(a,Some((pose,[0,0])))).unwrap();
    assert_eq!((ready.usage().words,ready.usage().peak),(0,1));
}

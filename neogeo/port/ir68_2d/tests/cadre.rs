//! Contrats à exécuter sur SER5 avec la bibliothèque complète.
use ir68_2d::{
    frame::{Error,Frame,Timing,Usage},
    map::{Grid,Layer},
    pool::Pool,
    sprite::{Actor,Slots,Sprite,Tile},
    video::anchor::Window,
    volley::Volley,
};

fn tile() -> Tile { Tile::new(1,2,false,false).unwrap() }

#[test]
fn abandon_retry_and_unchanged() {
    let mut frame=Frame::<5,4>::new();
    let slots=Slots::new(1,1).unwrap();
    let tiles=[tile()];
    let pose=Sprite::new(slots,1,&tiles).unwrap();
    let mut actor=Actor::new(slots);
    let initial=Usage {words:5,runs:4,peak:1,reserved:1,switches:0};
    for _ in 0..2 {
        let pending=frame.prepare(&mut actor,|a,f|f.actor(a,Some((pose,[0,0])))).unwrap();
        assert_eq!(pending.usage(),initial);
        drop(pending);
    }
    let pending=frame.prepare(&mut actor,|a,f|f.actor(a,Some((pose,[0,0])))).unwrap();
    let mut writes=Vec::new();
    assert_eq!(pending.publish(|at,step,w|writes.push((at,step,w.to_vec()))),initial);
    assert_eq!(writes.len(),4);
    let pending=frame.prepare(&mut actor,|a,f|f.actor(a,Some((pose,[0,0])))).unwrap();
    let cost=pending.publish(|_,_,_|panic!());
    assert_eq!((cost.words,cost.runs,cost.peak),(0,0,1));
}

#[test]
fn capacity_errors_preserve_page() {
    let slots=Slots::new(1,1).unwrap();
    let tiles=[tile()];
    let pose=Sprite::new(slots,1,&tiles).unwrap();
    let mut page=Actor::new(slots);
    let mut words=Frame::<4,4>::new();
    let mut runs=Frame::<5,3>::new();
    assert_eq!(words.prepare(&mut page,|a,f|f.actor(a,Some((pose,[3,4])))).err(),Some(Error::Words));
    assert_eq!(runs.prepare(&mut page,|a,f|f.actor(a,Some((pose,[3,4])))).err(),Some(Error::Runs));
    let mut frame=Frame::<5,4>::new();
    let ready=frame.prepare(&mut page,|a,f|f.actor(a,Some((pose,[3,4])))).unwrap();
    assert_eq!(ready.usage().words,5);
}

#[test]
fn occupied_even_when_hidden() {
    let mut frame=Frame::<32,8>::new();
    let mut state=(Actor::new(Slots::new(29,6).unwrap()),Actor::new(Slots::new(34,4).unwrap()));
    let failure=frame.prepare(&mut state,|p,f|{
        f.actor(&mut p.0,None);
        f.actor(&mut p.1,None);
    });
    assert_eq!(failure.err(),Some(Error::Overlap(34)));
}

#[test]
fn whole_page_limit_and_edge_exclusion() {
    let mut frame=Frame::<1200,64>::new();
    let tiles=[tile()];
    let grid=Grid::new(1,1,&tiles).unwrap();
    let mut page=(Layer::new(grid,tile(),1).unwrap(),Volley::<76>::new(22).unwrap());
    let mut shots=Pool::new();
    for _ in 0..76 { shots.spawn([120,208]).unwrap() }
    let failure=frame.prepare(&mut page,|p,f|{
        f.layer(&mut p.0,Some([0,0]));
        f.volley(&mut p.1,&shots,tile(),|xy|*xy);
    });
    assert_eq!(failure.err(),Some(Error::Line{y:208,required:97}));
    let mut first=true;
    shots.update(|xy| { if first { xy[1]=192;first=false } true });
    let pending=frame.prepare(&mut page,|p,f|{
        f.layer(&mut p.0,Some([0,0]));
        f.volley(&mut p.1,&shots,tile(),|xy|*xy);
    }).unwrap();
    let u=pending.publish(|_,_,_|{});
    assert_eq!((u.reserved,u.peak,u.words,u.switches),(97,96,693+76*5,2));
    let pending=frame.prepare(&mut page,|p,f|{
        f.layer(&mut p.0,Some([0,0]));
        f.volley(&mut p.1,&shots,tile(),|xy|*xy);
    }).unwrap();
    assert_eq!(pending.usage().peak,96);
    assert_eq!(pending.usage().words,0);
}

#[test]
fn scheduling_requires_one_period() {
    let u=Usage { words:20,runs:3,switches:2,..Usage::default() };
    let t=Timing { fixed:5,word:2,run:5,switch:2 };
    let w=Window { period:100,usable:64 };
    assert_eq!(u.cycles(t),Some(64));
    assert!(u.schedule(w,0,100,t).is_some());
    assert!(u.schedule(w,1,100,t).is_none());
    assert!(u.schedule(w,0,100,Timing {fixed:6,..t}).is_none());
    assert!(u.cycles(Timing {word:u32::MAX,..t}).is_none());
}

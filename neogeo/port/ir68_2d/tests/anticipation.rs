//! Contrats à exécuter uniquement sur le banc autorisé.
use ir68_2d::{ahead::{Motion,Ahead,Budget},play::PalInput,view::Phase,
    platform::{Body,Cell},map::Grid};

#[derive(Clone)]
struct Walk { last:i32, x:i32 }
impl Motion for Walk {
    type Key = i16;
    type Event = i32;
    fn advance(&mut self, dx:i16) -> i32 {
        self.last = self.x;
        self.x += dx as i32;
        self.x
    }
    fn continuous(&self, _: &Self, _: &i32) -> bool { self.x < 1_000_000 }
}
impl Walk {
    fn sample(&self, p:Phase) -> i32 { p.between([self.last,0],[self.x,0])[0] }
}

#[test]
fn one_period_no_delayed_step() {
    let mut time=PalInput::default();
    let mut motion=Ahead::new(Walk {last:0,x:0});
    let (mut committed,mut reused,mut work)=(0,0,0);
    for tick in 0..625 {
        let due=time.refresh(0).map(|_|1024);
        let frame=motion.refresh(time.clock(),due,Some(1024),Budget::One);
        assert!(frame.advances<=1);
        work+=frame.advances as u32;
        reused+=frame.reused as u32;
        if let Some(x)=frame.event {
            committed+=1;
            assert_eq!(x,committed*1024);
        }
        let shown=frame.visual.sample(frame.phase);
        let current=1024_i64*(625+tick as i64*528);
        assert!((shown as i64*625-current).abs()<=625);
        assert_eq!(motion.current().x,committed*1024);
    }
    assert_eq!((committed,reused,work),(528,527,529));
}

#[test]
fn reversal_discards_future() {
    let mut input=PalInput::default();
    let mut state=Ahead::new(Walk{ last:0,x:0 });
    for dx in [512i16,512,-512] {
        let due=input.refresh(0).map(|_|dx);
        let out=state.refresh(input.clock(),due,Some(dx),Budget::One);
        if dx<0 {
            assert_eq!(out.event,Some(0));
            assert_eq!(out.phase,Phase::LIVE);
            assert!(!out.reused);
        }
        assert_eq!(out.advances,1);
    }
    assert_eq!(state.current().x,0);
}

#[test]
fn edit_invalidation_and_rebuild() {
    let mut input=PalInput::default();
    let mut state=Ahead::new(Walk {last:0,x:0});
    for _ in 0..2 {
        let due=input.refresh(0).map(|_|10);
        state.refresh(input.clock(),due,Some(10),Budget::One);
    }
    state.edit().x=100;
    let due=input.refresh(0).map(|_|10);
    let frame=state.refresh(input.clock(),due,Some(10),Budget::Rebuild);
    assert!(!frame.reused);
    assert_eq!((frame.event,frame.advances),(Some(110),2));
    assert_eq!(frame.visual.x,120);
    assert_eq!(state.current().x,110);
}

#[test]
fn pending_edges_once_and_cut() {
    let mut input=PalInput::default();
    let mut state=Ahead::new(Walk {last:999998,x:999998});
    let due=input.refresh(0).map(|_|1);
    state.refresh(input.clock(),due,Some(1),Budget::One);
    assert!(input.refresh(1).is_none());
    assert_eq!(input.pending().pressed,1);
    let pending=state.refresh(input.clock(),None,Some(1),Budget::One);
    assert_eq!(pending.event,None);
    assert_eq!(pending.phase,Phase::LIVE);
    assert_eq!(pending.visual.x,999999);
    let keys=input.refresh(1).unwrap();
    assert_eq!(keys.pressed,1);
    assert_eq!(input.pending().pressed,0);
    let frame=state.refresh(input.clock(),Some(1),None,Budget::One);
    assert!(frame.reused);
    assert_eq!(frame.event,Some(1000000));
    assert_eq!(frame.phase,Phase::LIVE);
}

#[derive(Clone)]
struct Pawn<'a>(Body<'a>);
impl Motion for Pawn<'_> {
    type Key=i16;
    type Event=bool;
    fn advance(&mut self, dx:i16) -> bool {
        self.0.velocity=[dx,0];
        self.0.step(false).wall
    }
}
#[test]
fn forecast_stops_at_wall() {
    let mut tiles=[Cell::Air;64];
    tiles[10]=Cell::Solid;
    let map=Grid::new(8,8,&tiles).unwrap();
    let mut state=Ahead::new(Pawn(Body::spawn(map,[20*256,16*256],[8,8]).unwrap()));
    let mut input=PalInput::default();
    let due=input.refresh(0).map(|_|0);
    state.refresh(input.clock(),due,Some(2048),Budget::One);
    assert!(input.refresh(0).is_none());
    let future=state.refresh(input.clock(),None,Some(2048),Budget::One);
    assert_eq!(future.visual.0.pixels(),[24,16]);
    assert_eq!(future.event,None);
    assert_eq!(state.current().0.pixels(),[20,16]);
    let due=input.refresh(0).map(|_|2048);
    let now=state.refresh(input.clock(),due,None,Budget::One);
    assert!(now.reused);
    assert_eq!(now.event,Some(true));
}

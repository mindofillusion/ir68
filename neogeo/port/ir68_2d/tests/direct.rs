//! Exécution réservée au banc SER5.
use ir68_2d::{
    map::Grid, native::{Axis,Drive}, platform::{Body,Cell,Shuttle},
    view::{Follow,Phase,Tracker}, ONE as Q,
};

#[test]
fn signed_rounding_and_reversals() {
    let mut axis=Axis::default();
    let mut ideal=0i64;
    let mut actual=0i64;
    for value in (i16::MIN..=i16::MAX).chain([0,1024,-1024,0,-1,1]) {
        for v in [value,0,value.saturating_neg(),value] {
            let d=axis.take(v);
            assert!(d==0 || d.signum()==v.signum());
            if v==0 { assert_eq!(d,0) }
            ideal+=528*v as i64;
            actual+=625*d as i64;
            assert!((actual-ideal).abs()<=312);
        }
    }
}

#[test]
fn long_run_and_immediate_reverse() {
    let mut axis=Axis::default();
    for v in [i16::MIN,-1001,-1,0,1,1001,i16::MAX] {
        let total:i32=(0..625).map(|_|axis.take(v) as i32).sum();
        assert_eq!(total,528*v as i32);
    }
    let map=Grid::new(64,32,&[Cell::Air;2048]).unwrap();
    let mut hero=Body::spawn(map,[240*Q,240*Q],[16,16]).unwrap();
    let mut tracker=Tracker::new(Follow::new([160,144],[0;2],0,[2048;2]).unwrap(),&hero);
    let mut drive=Drive::default();
    let mut camera=[Axis::default();2];
    let start=hero.position();
    let mut previous=tracker.sample(Phase::LIVE).camera.pixels()[0];
    for v in [1024,-1024,-1024,0,1024] {
        hero.velocity=[v,0];
        let r=drive.step(&mut hero,false,&[]);
        let view=tracker.refresh(&hero,r.contacts.ground,&mut camera);
        assert_eq!(view.phase,Phase::LIVE);
        assert_eq!(view.hero,hero.position());
        let next=view.camera.pixels()[0];
        assert_eq!((next-previous).signum(),v.signum() as i32);
        assert!((next-previous).abs()<=4);
        previous=next;
    }
    assert_eq!(hero.position(),start);
}

#[test]
fn stop_at_wall_then_release() {
    let mut cells=[Cell::Air;64];
    cells[10]=Cell::Solid;
    let grid=Grid::new(8,8,&cells).unwrap();
    let mut body=Body::spawn(grid,[23*Q,16*Q],[8,8]).unwrap();
    let mut drive=Drive::default();
    body.velocity=[1024,0];
    assert!(drive.step(&mut body,false,&[]).contacts.wall);
    assert_eq!(body.position()[0],24*Q);
    assert_eq!(body.velocity[0],0);
    body.velocity[0]=-1024;
    assert!(!drive.step(&mut body,false,&[]).contacts.wall);
    assert_eq!(body.position()[0],24*Q-865);
}

#[test]
fn native_lift_and_rider() {
    let map=Grid::new(64,32,&[Cell::Air;2048]).unwrap();
    let mut lift=Shuttle::new([200*Q,224*Q],48,true,192*Q,353).unwrap();
    let mut hero=Body::spawn(map,[210*Q,208*Q],[8,16]).unwrap();
    let mut rate=Axis::default();
    let mut drive=Drive::default();
    for i in 0..625 {
        let p=lift.refresh(&mut rate);
        hero.velocity=[if i&1==0 {256} else {-256},0];
        assert_eq!(drive.step(&mut hero,false,&[p]).support,Some(0));
        assert_eq!(hero.foot_center()[1],p.position()[1]);
        assert!((192*Q..=224*Q).contains(&p.position()[1]));
    }
}
#[test]
fn upward_intent_even_when_fraction_rounds_to_zero() {
    let map=Grid::new(8,8,&[Cell::Air;64]).unwrap();
    let mut hero=Body::spawn(map,[20*Q,32*Q],[8,16]).unwrap();
    let mut drive=Drive::default();
    for _ in 0..3 {
        hero.velocity=[0,-1];
        drive.step(&mut hero,false,&[]);
    }
    let mut floor=ir68_2d::platform::Moving::new([10*Q,hero.foot_center()[1]],40).unwrap();
    floor.advance([256,0]);
    hero.velocity=[0,-1];
    let x=hero.position()[0];
    let ride=drive.step(&mut hero,false,&[floor]);
    assert_eq!(ride.support,None);
    assert_eq!(hero.position()[0],x);
}


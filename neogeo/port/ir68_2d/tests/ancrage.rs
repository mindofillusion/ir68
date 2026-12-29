//! Scénarios différés. Exécution réservée au banc SER5.
use ir68_2d::{
    map::Grid, native::{Axis,Drive}, platform::{Body,Cell,Moving},
    view::{Follow,Phase,Tracker}, ONE as Q,
};

fn follow() -> Follow {
    Follow::new([160,144],[16,8],32,[0,0]).unwrap()
}

#[test]
fn odd_and_even_widths_keep_the_same_pixel() {
    let grid = Grid::new(64,32,&[Cell::Air;2048]).unwrap();
    for width in [15u8,16,17] {
        let mut hero = Body::spawn(grid,[320*Q+127,220*Q],[width,16]).unwrap();
        let mut track = Tracker::new(follow().lock([true,false]),&hero);
        let mut drive = Drive::default();
        let mut axes = [Axis::default();2];
        let start = track.sample(Phase::LIVE);
        for v in [305,305,-305,0,-305,1,-1,1024,-1024] {
            hero.velocity = [v,0];
            drive.step(&mut hero,false,&[]);
            let view = track.refresh(&hero,false,&mut axes);
            assert_eq!(view.screen(view.hero).unwrap()[0],160 - i16::from(width)/2);
            assert_eq!(view.camera.layer([256,256]),view.camera.pixels());
        }
        assert_eq!(hero.position(),start.hero);
        assert_eq!(track.sample(Phase::LIVE).camera.pixels(),start.camera.pixels());
    }
}

#[test]
fn both_axes_follow_the_resolved_platform_motion() {
    let grid = Grid::new(64,32,&[Cell::Air;2048]).unwrap();
    let mut hero = Body::spawn(grid,[320*Q,220*Q],[15,16]).unwrap();
    let mut p = Moving::new([310*Q,236*Q],48).unwrap();
    let mut track = Tracker::new(follow().lock([true,true]),&hero);
    let mut drive = Drive::default();
    let mut axes = [Axis::default();2];
    for d in [[850,-431],[-850,431],[0,0]] {
        assert!(p.advance(d));
        let ride = drive.step(&mut hero,false,&[p]);
        assert_eq!(ride.support,Some(0));
        let view = track.refresh(&hero,ride.contacts.ground,&mut axes);
        assert_eq!(view.screen(view.hero),Some([153,128]));
        assert_eq!(view.screen(p.position()),Some([143,144]));
    }
}

#[test]
fn asymmetric_follow_and_snap_at_edges() {
    let grid = Grid::new(64,32,&[Cell::Air;2048]).unwrap();
    let make = |x,y| Body::spawn(grid,[x*Q,y*Q],[16,16]).unwrap();
    let hero = make(320,220);
    let mut track = Tracker::new(follow().lock([true,false]),&hero);
    track.step(&make(995,360),true);
    assert_eq!(track.sample(Phase::LIVE).camera.pixels(),[704,92]);
    track.snap(&make(0,0));
    assert_eq!(track.sample(Phase::LIVE).camera.pixels(),[0,0]);
    track.step(&hero,false);
    assert_eq!(track.sample(Phase::LIVE).camera.pixels(),[168,0]);
}

#[test]
fn map_smaller_than_screen_stays_fixed() {
    let grid = Grid::new(8,8,&[Cell::Air;64]).unwrap();
    let hero = Body::spawn(grid,[104*Q,104*Q],[16,16]).unwrap();
    let cfg = Follow::new([0,0],[0,0],0,[0,0]).unwrap();
    let mut track = Tracker::new(cfg.lock([true,true]),&hero);
    let view = track.refresh(&hero,true,&mut [Axis::default();2]);
    assert_eq!(view.camera.pixels(),[0,0]);
    assert_eq!(view.screen(view.hero),Some([104,104]));
}

#[test]
fn cached_opposite_velocities_preserve_signed_carry() {
    let mut axis = Axis::default();
    let mut residual = 0i64;
    for v in 1..=i16::MAX {
        for speed in [v,0,-v,v,-v,-v,v,v] {
            let d = axis.take(speed);
            residual += 528*i64::from(speed) - 625*i64::from(d);
            assert!(residual.abs() <= 312);
        }
    }
    for v in [i16::MIN,i16::MIN,0,i16::MAX,-i16::MAX] {
        residual += 528*i64::from(v) - 625*i64::from(axis.take(v));
        assert!(residual.abs() <= 312);
    }
}

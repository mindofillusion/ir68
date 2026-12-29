//! Contrats à exécuter sur SER5, sans hypothèse sur le temps du processeur hôte.
use ir68_2d::{
    map::{Camera,Grid},
    platform::{Body,Cell,Moving,Slope},
    timeline::Pal,
    view::{Phase,Follow,Tracker},
    ONE as Q,
};

#[test]
fn pal_loop_and_discontinuity() {
    let mut clock = Pal::new();
    for _ in 0..625 {
        let phase = Phase::from_pal(&clock);
        let at = phase.between([0,0],[32767,-32768]);
        for (v,d) in at.into_iter().zip([32767_i64,-32768]) {
            let error = v as i64 * Pal::SOURCE as i64 - d * clock.late_cycles() as i64;
            assert!(error.abs() <= 2 * Pal::SOURCE as i64);
        }
        assert_eq!(phase.between([1,1],[1,1]),[1,1]);
        assert_eq!(phase.between([i32::MIN,10],[i32::MAX,20]),[i32::MAX,20]);
        clock.advance();
    }
    assert_eq!((clock.frame(),clock.late_cycles()),(528,0));
    assert_eq!(Phase::LIVE.between([0,1],[2,3]),[2,3]);
}

#[test]
fn dead_zone_air_limit_and_snap() {
    let cells = [Cell::Air; 64*32];
    let map = Grid::new(64,32,&cells).unwrap();
    let mut b = Body::spawn(map,[200*Q,200*Q],[16,16]).unwrap();
    let cfg = Follow::new([160,144],[8,4],24,[3*256,2*256]).unwrap();
    let mut cam = Tracker::new(cfg,&b);
    assert_eq!(cam.sample(Phase::LIVE).camera.pixels(),[48,72]);
    b.velocity=[8*256,-20*256];
    b.step(false);
    cam.step(&b,false);
    assert_eq!(cam.sample(Phase::LIVE).camera.pixels(),[48,72]);
    b.velocity=[12*256,-12*256];
    b.step(false);
    cam.step(&b,false);
    assert_eq!(cam.sample(Phase::LIVE).camera.pixels(),[51,70]);
    let far = Body::spawn(map,[1008*Q,496*Q],[16,16]).unwrap();
    cam.snap(&far);
    let view=cam.sample(Phase::from_pal(&Pal::new()));
    assert_eq!(view.camera.pixels(),[704,288]);
    assert_eq!(view.hero,far.position());
    assert_eq!(view.screen(view.hero),Some([304,208]));
    assert_eq!(view.screen([i32::MAX,0]),None);
    assert!(Follow::new([160,144],[10,10],135,[256,256]).is_none());
}

#[test]
fn platform_feet_share_phase() {
    let map=Grid::new(64,32,&[Cell::Air;2048]).unwrap();
    let mut lift=Moving::new([210*Q,224*Q],48).unwrap();
    let mut b=Body::spawn(map,[220*Q,208*Q],[8,16]).unwrap();
    let cfg=Follow::new([160,144],[0,0],24,[8*256;2]).unwrap();
    let mut cam=Tracker::new(cfg,&b);
    assert!(lift.advance([321,-455]));
    let ride=b.step_with(false,&[lift]);
    assert_eq!(ride.support,Some(0));
    cam.step(&b,ride.contacts.ground);
    let mut clock=Pal::new();
    for _ in 0..625 {
        let phase=Phase::from_pal(&clock);
        let view=cam.sample(phase);
        let floor=lift.sample(phase);
        assert_eq!(view.hero[1]+16*Q,floor[1]);
        assert_eq!(view.screen(view.hero),Some([156,128]));
        assert_eq!(view.screen(floor),Some([146,144]));
        clock.advance();
    }
}

#[test]
fn uphill_tracking() {
    let mut cells=[Cell::Air;64*32];
    cells[14*64+13]=Cell::Solid;
    cells[13*64+14]=Cell::Slope(Slope::UP);
    cells[13*64+15]=Cell::Solid;
    let mut b=Body::spawn(Grid::new(64,32,&cells).unwrap(),[216*Q,216*Q],[8,8]).unwrap();
    let cfg=Follow::new([160,144],[0,0],20,[2*256;2]).unwrap();
    let mut cam=Tracker::new(cfg,&b);
    for _ in 0..16 {
        b.velocity=[256,64];
        let contact=b.step(false);
        assert!(contact.ground);
        cam.step(&b,contact.ground);
        let v=cam.sample(Phase::LIVE);
        assert_eq!(v.screen(v.hero),Some([156,136]));
    }
    assert_eq!(cam.sample(Phase::LIVE).camera.pixels(),[76,64]);
}

#[test]
fn parallax_signed_reference() {
    let map=Grid::new(65535,1,&[0u8;65535]).unwrap();
    let mut cam=Camera::default();
    for x in [0,32767,32768,65535,65536,65537,1_000_000,260_000_001] {
        cam.focus(&map,[x+160*Q,0]);
        for r in [i16::MIN,-256,-1,0,1,64,127,128,255,256,257,i16::MAX] {
            assert_eq!(cam.layer([r,r]),[((x as i64 * r as i64)>>16) as i32,0]);
        }
    }
}

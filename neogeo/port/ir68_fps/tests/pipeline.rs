//! Scénarios sans ROM. Le banc commun découvre ce fichier automatiquement.
#[path = "../examples/corridor.rs"]
mod corridor;
use ir68_fps::{
    attributes::{Attributes, Column}, bake, cadence,
    candidates::{Candidates, Roles}, intersections::RayCache,
    publication::{Outcome, Publication}, view::{visible_runs, Pose},
    DepthRange, Hit, Placement, Sight, WorldPoint, WorldView,
};

const P: Pose = Pose { x: 384, y: 384, angle: 0 };
const HIT: Hit = Hit { depth: 32, face: 2, edge: 1, u: 15 };

#[test]
fn collision_rays_projection_and_revision() {
    let mut map = [[0; 8]; 4096];
    map[65][3] = 2;
    map[65][1] = 4;
    map[66][1] = 8;
    let mut cache = corridor::Cache::new(2);
    let mut sight = Sight::new();
    let mut hits = [HIT; 4];
    let rays = [bake::ray(0, 0, 1, 1.); 4];
    let pose = Pose { x: 270, ..P };
    for pass in 0..3 {
        if pass == 2 { map[65][1] = 32; }
        sight.clear();
        sight.insert(9);
        let (view, reused) = corridor::corridor(&map, pose, (4096,0), &rays, pass / 2,
                                               &mut cache, &mut sight, &mut hits).unwrap();
        assert_eq!(view.eye.x, 257);
        assert_eq!(view.player.x, 270);
        assert_eq!(reused, pass == 1);
        let x = if pass == 2 { 768 } else { 512 };
        assert_eq!(hits[0].depth, x - view.eye.x);
        assert_eq!(sight.iter(), &([65,66][..if pass == 2 {2} else {1}]));
        sight.insert(65);
        assert_eq!(sight.iter().len(), if pass == 2 {2} else {1});
        let p = view.project_sprite(WorldPoint { x, y: 384 }, DepthRange::new(16, 3000),
                                    219, 160, |a,b| a*b, |a,b| a/b).unwrap();
        assert_eq!(p, Placement { center: 160, depth: hits[0].depth });
    }
}

#[test]
fn furthest_free_point_including_edges() {
    for limit in 0..=127 {
        let c = P.camera_with((4096, 0), 127, |a,b| a*b, |dx, _| -dx <= limit).unwrap();
        assert_eq!(c.reach as i16, limit);
        assert_eq!(c.optical().x, P.x - limit as u16);
    }
    let p = Pose { x: 5, ..P };
    assert_eq!(p.camera_with((4096,0), 87, |a,b|a*b, |_,_|true).unwrap().reach, 5);
    assert!(p.camera_with((0,0), 87, |a,b|a*b, |_,_|true).is_none());
    assert!(p.camera_with((4096,0), 128, |a,b|a*b, |_,_|true).is_none());
}

#[test]
fn every_pair_of_headings() {
    for a in 0..=255u8 {
        for b in 0..=255u8 {
            let from = Pose { x: 65535, y: 1, angle: a };
            let to = Pose { x: 65533, y: 2, angle: b };
            let m = from.midpoint(to);
            let d = (b as i32 - a as i32 + 128).rem_euclid(256) - 128;
            assert_eq!(m.angle, (a as i32 + d.div_euclid(2)) as u8);
            assert_eq!((m.x,m.y), (65534,1));
        }
    }
}

#[test]
fn independent_roles_and_saturation() {
    let mut c = Candidates::<1,3,2>::new();
    c.rebuild(5, |id| Roles { visible: id < 2, simulate: id > 1, target: id == 2 || id == 0 });
    assert!(c.visible.complete().is_none());
    c.preview(5, |id| id == 3);
    assert_eq!(c.visible.complete().unwrap(), &[3]);
    assert_eq!(c.simulation.complete().unwrap(), &[2,3,4]);
    assert_eq!(c.targets.complete().unwrap(), &[0,2]);
    c.rebuild(0, |_| unreachable!());
    assert!(c.targets.complete().unwrap().is_empty());
}

#[test]
fn wide_sprite_with_outside_center() {
    let player = WorldPoint { x: 512, y: 512 };
    let v = WorldView { player, eye: player, cos: 4096, sin: 0 };
    let range = DepthRange::new(16,4095);
    let obj = WorldPoint { x: 640, y: 710 };
    assert!(v.project(obj, range, 100, 150, |a,b| a*b, |a,b| a/b).is_none());
    let p = v.project_sprite(obj, range, 100, 150, |a,b| a*b, |a,b| a/b).unwrap();
    assert_eq!(p.center, -5);
    let mut runs = vec![];
    visible_runs(p, 20, 20, 300, |_| 128, |a,b| runs.push((a,b)));
    assert_eq!(runs, [(0,15)]);
    let far = WorldPoint { x: 528, y: 16383 };
    assert!(v.project_sprite(far, range, 512, 150, |a,b| {
        assert!(a.abs() < 32768 && b.abs() < 32768); a*b
    }, |_,_| panic!("DIVU hors plage")).is_none());
}

#[test]
fn every_visible_pixel_once() {
    for center in -32..=64 {
        for w in 0..=32u16 {
            let p = Placement { center, depth: 20 };
            let mut seen = [false; 32];
            let mut probes = [0; 32];
            visible_runs(p, w, w, 32, |x| {
                probes[x as usize] += 1;
                if x % 4 == 2 { 19 } else { 20 }
            }, |a,b| {
                assert!(a < b);
                for i in a..b { assert!(!seen[i as usize]); seen[i as usize] = true; }
            });
            for x in 0..32 {
                let inside = (center-w as i32..center+w as i32).contains(&(x as i32));
                assert_eq!(seen[x], inside && x % 4 != 2);
                assert_eq!(probes[x], inside as u8);
            }
        }
    }
}

#[test]
fn independent_banks_and_invalidation() {
    let mut c = RayCache::<1,1,1,1>::new(2);
    let mut s = Sight::new();
    s.insert(17);
    let half = Pose { angle: 2, ..P };
    assert!(c.store(8, P, &[HIT], &s));
    assert!(c.store(8, half, &[HIT], &s));
    s.insert(18);
    assert!(!c.store(8, Pose { x: 383, ..P }, &[HIT], &s));
    assert!(c.recall(8, Pose { x: 383, ..P }, &mut s).is_none());
    assert_eq!(s.iter(), &[17,18]);
    assert_eq!(c.recall(8, P, &mut s), Some(&[HIT]));
    assert_eq!(s.iter(), &[17]);
    assert!(c.store(8, Pose { angle: 4, ..P }, &[HIT], &s));
    assert!(c.recall(8, P, &mut s).is_none());
    assert!(c.recall(8, half, &mut s).is_some());
    assert!(c.recall(9, half, &mut s).is_none());
    assert!(c.recall(8, half, &mut s).is_none());
    let mut no = RayCache::<1,128,0,1>::new(2);
    assert!(!no.store(0, P, &[HIT], &s));
    for i in 0..128 { s.insert(i); }
    assert!(!no.store(0, half, &[HIT], &s));
}

#[test]
fn irq_once_at_deadline() {
    let mut pages = Publication::new();
    let mut h = [0;96];
    h[1] = 42;
    let mut addresses = vec![];
    let mut words = vec![];
    let mut irq = |p: &mut Publication, now, axes| {
        p.vblank(now, axes, |a| addresses.push(a), |d| words.push(d))
    };
    assert!(!pages.arm(&h,0,1,None));
    assert_eq!(pages.begin(),Some(0));
    assert_eq!(irq(&mut pages,65535,0), Outcome::Idle);
    assert!(!pages.arm(&h,0,0,None));
    assert!(pages.arm(&h,65535,2,Some(3)));
    h[1] = 99;
    assert_eq!(pages.begin(),None);
    assert_eq!(irq(&mut pages,0,0), Outcome::Waiting);
    assert_eq!(irq(&mut pages,1,3), Outcome::Published);
    assert_eq!(irq(&mut pages,1,3), Outcome::Idle);
    assert_eq!(pages.begin(),Some(96));
    assert!(pages.arm(&h,1,1,Some(3)));
    assert_eq!(irq(&mut pages,2,4), Outcome::Changed);
    assert_eq!(pages.begin(),Some(96));
    assert!(pages.arm(&h,2,1,None));
    assert_eq!(irq(&mut pages,4,0), Outcome::Expired);
    assert_eq!(pages.active(),0);
    assert_eq!(addresses,[0x8260,0x8200]);
    assert_eq!(words.len(),192);
    assert!(words[..96].iter().all(|&d|d==0));
    assert_eq!(words[97],42);
    assert_eq!(pages.begin(),Some(96));
    pages.cancel();
    assert!(!pages.arm(&h,4,1,None));
    assert_eq!(cadence::schedule_with_limit(3,1,156,156),cadence::WAIT);
    assert_eq!(cadence::schedule_with_limit(3,1,155,156),cadence::NOW);
}

#[test]
fn scb1_matches_full_rewrite_on_both_pages() {
    use std::cell::Cell;
    let mut pages = [Column::new(); 2];
    let mut ram = [[0u16;64];2];
    let mut full = ram;
    let mut saved = 0;
    for frame in 0..512 {
        let page = frame % 2;
        let n = if frame / 10 % 2 == 0 {16} else {32};
        let mut a = Attributes::uniform((frame / 24) as u16);
        if n == 16 {
            a.first = (frame / 12) as u16;
            a.last = a.first ^ 1;
        }
        let tile = |i: u16| (frame * 64) as u16 + i;
        let stride = Cell::new(0);
        let mut at = 0;
        if frame % 17 == 0 { pages[page].invalidate(); ram[page] = [0;64]; }
        let words = pages[page].write(n, a, tile, |step|stride.set(step),
            |word| {ram[page][at] = word; at += stride.get() as usize;}).unwrap();
        assert_eq!(stride.get(),1);
        assert_eq!(at, 2*n as usize);
        if frame % 17 == 0 || frame < 2 { assert_eq!(words,2*n); }
        saved += 2*n - words;
        for i in 0..n as usize {
            full[page][i*2] = tile(i as u16);
            full[page][i*2+1] = if i==0 {a.first} else if i+1==n as usize {a.last} else {a.body};
        }
        assert_eq!(ram[page][..at],full[page][..at]);
    }
    assert!(saved > 0);
    assert_eq!(pages[0].write(33,Attributes::uniform(0),|i|i, |_|panic!(), |_|panic!()), None);
}

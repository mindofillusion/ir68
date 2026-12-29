//! Cas différés sur SER5, en pixels pour les tirs, en Q8 pour les corps.
use ir68_2d::{map::Grid,platform::{Body,Cell,Disk,hit_disk},pool::Pool,gameplay::sweep,ONE};

#[test]
fn shared_edges_are_not_overlaps() {
    let cells=[Cell::Air; 8];
    let map=Grid::new(4,2,&cells).unwrap();
    let body=|x,y| Body::spawn(map,[x,y],[8,8]).unwrap();
    let a=body(0,0);
    let bounds=a.bounds();
    for (x,y,want) in [(0,0,true),(8*ONE,0,false),(0,8*ONE,false),
                       (8*ONE-1,8*ONE-1,true),(16*ONE,0,false)] {
        let b=body(x,y);
        assert_eq!(a.overlaps(&b),want);
        assert_eq!(b.bounds().overlaps(&bounds),want);
    }
}

#[test]
fn grazing_and_zero_radius() {
    assert!(hit_disk([-32,6],[32,6],6));
    assert!(!hit_disk([-32,7],[32,7],6));
    assert!(hit_disk([0,0],[0,0],0));
    assert!(!hit_disk([5,5],[5,5],6));
    assert!(hit_disk([0,-32],[0,32],0));
    assert!(!hit_disk([-32,0],[33,0],6));
}

#[test]
fn moving_target_and_bolt_cross_between_steps() {
    let d=Disk::moving([42,16],[22,16],3);
    assert!(d.hits([12,19],[52,19]));
    assert!(!d.hits([12,20],[52,20]));
    assert!(!d.hits([42,22],[22,22]));
    assert!(d.hits([42,16],[22,16]));
}

#[test]
fn near_limits_no_wrapping() {
    let d=Disk::moving([i16::MIN,0],[i16::MIN+1,0],255);
    assert!(d.hits([i16::MIN+255,0],[i16::MIN+256,0]));
    assert!(!d.hits([i16::MAX,0],[i16::MAX,0]));
    let hi=Disk::fixed([0,i16::MAX],1);
    assert!(hi.hits([0,i16::MAX-1],[0,i16::MAX-1]));
    assert!(!hi.hits([0,i16::MIN],[0,i16::MIN]));
}

#[test]
fn same_as_full_sweep() {
    for r in [0u8,1,6,32,255] {
        let d=Disk::moving([10,0],[16,-4],r);
        for x in [-1024i16,-300,-255,-64,-1,0,1,64,255,300,1024] {
            for y in [-12i16,-1,0,1,12] {
                for dx in [-65i16,-64,-12,0,12,64,65] {
                    let want=sweep([x as i32,y as i32,0],
                                   [(x+dx) as i32,-(y as i32),0],r as i32);
                    assert_eq!(d.hits([x+10,y],[x+dx+16,-y-4]),want);
                }
            }
        }
    }
}

#[test]
fn clear_then_reuse_in_order() {
    let mut p=Pool::<i16,5>::new();
    for i in 0..5 { p.spawn(i).unwrap() }
    p.update(|x|*x!=2);
    p.clear();
    assert!(p.is_empty());
    assert_eq!(p.iter().count(),0);
    for i in 10..15 {
        p.spawn(i).unwrap();
        assert!(p.iter().copied().eq(10..=i));
    }
    assert_eq!(p.spawn(99),Err(99));
    p.update(|x|*x==14);
    p.clear();
    p.clear();
    p.spawn(8).unwrap();
    assert!(p.iter().copied().eq([8]));
}

#[test]
fn clear_respects_destructors() {
    use std::cell::Cell as Count;
    struct Item<'a>(&'a Count<u32>);
    impl Drop for Item<'_> {
        fn drop(&mut self) { self.0.set(self.0.get()+1); }
    }
    let count=Count::new(0);
    {
        let mut p=Pool::<Item<'_>,4>::new();
        for _ in 0..3 { assert!(p.spawn(Item(&count)).is_ok()) }
        p.clear();
        p.clear();
        assert_eq!(count.get(),3);
        assert!(p.spawn(Item(&count)).is_ok());
    }
    assert_eq!(count.get(),4);
}

#[test]
fn clear_zero_capacity() {
    let mut p=Pool::<i16,0>::new();
    p.clear();
    assert_eq!(p.spawn(7),Err(7));
    assert_eq!(p.len(),0);
}


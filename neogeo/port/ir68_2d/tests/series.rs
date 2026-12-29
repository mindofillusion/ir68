//! Scénarios différés sur SER5.
use ir68_2d::{
    frame::{BoundError,Error,Frame,History,Timing},
    sprite::{Actor,Slots},
    video::transfer::{address,last_address,Run},
};

fn line()->[Actor<'static>;12] {
    core::array::from_fn(|i|Actor::new(Slots::new(1+8*i as u16,8).unwrap()))
}

#[test]
fn same_addresses_and_words_at_all_limits() {
    let timing=Timing {fixed:70,word:24,run:400,switch:32};
    for (limit,runs) in [(0,12),(1,12),(8,12),(15,12),(16,6),(32,3),(96,1)] {
        let mut f=Frame::<96,12>::coalesced(limit);
        let mut state=line();
        let p=f.prepare(&mut state,|objects,c|for obj in objects { c.actor(obj,None) }).unwrap();
        let u=p.usage();
        assert_eq!((u.words,u.runs,u.reserved,u.peak,u.switches),(96,runs,96,0,0));
        assert_eq!(u.cycles(timing),Some(70+24*96+400*runs as u32));
        let mut at=0x8201;
        p.publish(|addr,step,words| {
            assert_eq!((addr,step),(at,1));
            assert!(words.iter().all(|&x|x==0));
            at+=words.len() as u16;
        });
        assert_eq!(at,0x8261);
    }
}

#[test]
fn full_command_buffer_can_extend_last_series() {
    let mut f=Frame::<96,1>::coalesced(96);
    let mut h=History::new(line());
    let p=f.prepare_bounded_into(&mut h,|a,c|for s in a {c.actor(s,None)}).unwrap();
    assert_eq!(p.usage().runs(),1);
    drop(p);
    let p=f.prepare_into(&mut h,|a,c|for s in a {c.actor(s,None)}).unwrap();
    assert_eq!(p.publish(|_,_,w|assert_eq!(w.len(),96)).runs,1);
    let p=f.prepare_into(&mut h,|a,c|for s in a {c.actor(s,None)}).unwrap();
    assert_eq!(p.publish(|_,_,_|panic!()).words,0);
}

#[test]
fn refusals_preserve_history() {
    let mut page=line();
    let mut f=Frame::<96,1>::coalesced(95);
    let err=f.prepare_bounded(&mut page,|a,c|for s in a {c.actor(s,None)}).err();
    assert_eq!(err,Some(BoundError::Frame(Error::Runs)));
    let mut f=Frame::<95,12>::coalesced(96);
    let err=f.prepare(&mut page,|a,c|for s in a {c.actor(s,None)}).err();
    assert_eq!(err,Some(Error::Words));
    let mut f=Frame::<96,12>::new();
    let p=f.prepare(&mut page,|a,c|for s in a {c.actor(s,None)}).unwrap();
    assert_eq!((p.usage().runs,p.usage().words),(12,96));
}

#[test]
fn both_ends_of_vram() {
    for (base,step,r,first,last) in [
        (0,1,Run{start:0,len:32768},0,0x7fff),
        (0,64,Run{start:1,len:511},64,0x7fc0),
        (0,128,Run{start:1,len:255},128,0x7f80),
        (0x8000,1,Run{start:1,len:2047},0x8001,0x87ff),
        (0,32767,Run{start:1,len:1},0x7fff,0x7fff),
    ] {
        assert_eq!(address(base,step,r),Ok(first));
        assert_eq!(last_address(base,step,r),Ok(last));
        assert!(last_address(base,step,Run{len:r.len+1,..r}).is_err());
    }
    for (start,len) in [(1,0),(65535,65535),(32768,1)] {
        assert!(last_address(0,1,Run{start,len}).is_err());
    }
    for step in [0,32768,65535] {
        assert!(last_address(0,step,Run{start:0,len:1}).is_err());
    }
}


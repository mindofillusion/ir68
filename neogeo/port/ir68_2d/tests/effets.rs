//! Scénarios différés sur SER5, profils synthétiques.
use ir68_2d::{fx::{Limits,Load,Variant},frame::Timing,video::anchor::Window};
const EMPTY:Load = Load { work:0,words:0,runs:0,switches:0,columns:0 };
const CAP:Limits = Limits {
    window:Window { period:200,usable:60 },
    timing:Timing { fixed:4,word:2,run:4,switch:2 },
    base:Load { work:60,words:6,runs:1,columns:55,..EMPTY },
    reserve:20,words:22,runs:3,columns:96,rom:32,ram:8,
};
const GROUP:Variant = Variant {
    shared:Load { work:10,runs:2,..EMPTY },
    each:Load { work:25,words:8,columns:20,..EMPTY },
    rom:32,ram:8,
};

#[test]
fn exact_limits_and_unchanged_count() {
    const CHOICE:Option<ir68_2d::fx::Plan> = CAP.select(2,&[GROUP]);
    let p = CHOICE.unwrap();
    assert_eq!((p.work,p.transfer,p.columns),(120,60,95));
    assert_eq!((p.work_left,p.transfer_left),(0,0));
    assert_eq!(CAP.window.schedule(60,p.work+CAP.reserve,p.transfer,1).unwrap().periods,1);
    assert_eq!(CAP.select(3,&[GROUP]),None);
}

#[test]
fn all_limits_remain_mandatory() {
    for cap in [
        Limits { reserve:21,..CAP },Limits { words:21,..CAP },Limits { runs:2,..CAP },
        Limits { columns:94,..CAP },Limits { rom:31,..CAP },Limits { ram:7,..CAP },
        Limits { timing:Timing { fixed:5,..CAP.timing },..CAP },
    ] { assert_eq!(cap.select(2,&[GROUP]),None) }
    let too_wide = Variant { each:Load { columns:21,..GROUP.each },..GROUP };
    assert_eq!((Limits { columns:128,..CAP }).select(2,&[too_wide]),None);
}

#[test]
fn choose_first_complete_variant() {
    let extra = Variant { shared:Load { switches:1,..GROUP.shared },..GROUP };
    assert_eq!(CAP.select(2,&[extra,GROUP,GROUP]).unwrap().index,1);
    assert_eq!(CAP.select(2,&[]),None);
    assert_eq!(CAP.select(0,&[GROUP]),None);
}

#[test]
fn invalid_window_and_saturated_costs() {
    let overflow = Variant { each:Load { work:u32::MAX,..EMPTY },..GROUP };
    assert_eq!(CAP.select(2,&[overflow]),None);
    let price = Timing { word:u32::MAX,..CAP.timing };
    assert_eq!((Limits { timing:price,..CAP }).select(2,&[GROUP]),None);
    for usable in [0,201] {
        let w = Window { period:200,usable };
        assert_eq!((Limits { window:w,..CAP }).select(1,&[GROUP]),None);
    }
}

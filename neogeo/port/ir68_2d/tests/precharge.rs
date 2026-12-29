//! Réservé au banc SER5. Aucune commande ne doit exposer un plan incomplet.
use ir68_2d::{
    frame::{BoundError,Error,Frame,Timing},
    map::{Grid,Layer,Traffic,COLS},
    sprite::Tile,
    video::anchor::Window,
};

fn tile(id:u32) -> Tile { Tile::new(id,2,false,false).unwrap() }
fn layer(first:u16) -> Layer<'static> {
    static DATA:[Tile;1]=[match Tile::new(1,2,false,false) { Some(t)=>t,None=>panic!() }];
    Layer::new(Grid::new(1,1,&DATA).unwrap(),tile(8),first).unwrap()
}

fn write(vram:&mut [u16],addr:u16,step:u16,data:&[u16]) {
    for (i,&word) in data.iter().enumerate() {
        vram[addr as usize+i*step as usize] = word;
    }
}

#[test]
fn same_vram_and_no_early_reveal() {
    let tiles:Vec<_>=(0..48*64).map(tile).collect();
    let map=Grid::new(48,64,&tiles).unwrap();
    for xy in [[0,0],[17,17],[35,287],[42,288],[29,511],[-13,-11]] {
        let mut direct=Layer::new(map,tile(4000),31).unwrap();
        let mut stage=direct.clone().preload(xy);
        let mut expected=vec![0xabba;0x8800];
        let mut actual=expected.clone();
        direct.draw_strided(xy,|a,s,d|write(&mut expected,a,s,d));
        let mut frame=Frame::<245,17>::new();
        for left in [14,7,0] {
            let forecast=stage.traffic(7);
            let ready=frame.prepare(&mut stage,|p,out|out.preload(p,7)).unwrap();
            let u=ready.usage();
            assert_eq!((u.words,u.runs,u.peak),(forecast.words as usize,forecast.runs as usize,0));
            ready.publish(|a,s,d|write(&mut actual,a,s,d));
            assert_eq!(stage.remaining(),left);
            assert!(!stage.visible());
            assert!(actual[0x8200+31..0x8200+52].iter().all(|&w|w==0));
        }
        let ready=frame.prepare(&mut stage,|p,out|assert!(out.activate(p,None))).unwrap();
        assert_eq!((ready.usage().peak,ready.usage().words),(COLS,21));
        ready.publish(|a,s,d|write(&mut actual,a,s,d));
        assert_eq!(actual,expected);
        let mut resumed=stage.finish().ok().unwrap();
        assert_eq!(resumed.draw_strided(xy,|_,_,_|panic!()),Traffic::default());
        let next=[xy[0]+16,xy[1]+16];
        resumed.draw_strided(next,|a,s,d|write(&mut actual,a,s,d));
        direct.draw_strided(next,|a,s,d|write(&mut expected,a,s,d));
        assert_eq!(actual,expected);
    }
}

#[test]
fn batch_limits_across_the_ring() {
    for (y,runs) in [(0,4),(287,4),(288,5),(511,5),(512,4),(-1,5)] {
        let stage=layer(1).preload([0,y]);
        assert_eq!(stage.batch(52,99),0);
        assert_eq!(stage.batch(53,runs-1),0);
        assert_eq!(stage.batch(53,runs),1);
        assert_eq!(stage.traffic(1),Traffic { columns:1,words:53,runs });
        assert_eq!(stage.traffic(0),Traffic::default());
        assert_eq!(stage.batch(u16::MAX,u16::MAX),COLS);
    }
}

#[test]
fn late_or_failed_slice_does_not_move_the_cursor() {
    let mut stage=layer(1).preload([0,288]);
    let mut small=Frame::<52,5>::new();
    let mut short=Frame::<53,4>::new();
    assert_eq!(small.prepare_bounded(&mut stage,|p,f|f.preload(p,1)).err(),
               Some(BoundError::Frame(Error::Words)));
    assert_eq!(short.prepare_bounded(&mut stage,|p,f|f.preload(p,1)).err(),
               Some(BoundError::Frame(Error::Runs)));
    let mut frame=Frame::<53,5>::new();
    let ready=frame.prepare_bounded(&mut stage,|p,f|f.preload(p,1)).unwrap();
    let t=Timing {fixed:1000,word:24,run:400,switch:32};
    assert!(ready.usage().schedule(Window::MVS,0,300000,t).is_none());
    drop(ready);
    assert_eq!(stage.remaining(),21);
    let ready=frame.prepare_bounded(&mut stage,|p,f|f.preload(p,1)).unwrap();
    assert_eq!(ready.usage().words(),53);
    ready.publish(|_,_,_|{});
    assert_eq!(stage.remaining(),20);
    assert_eq!(stage.batch(32,4),1);
    assert!(stage.clone().finish().is_err());
    let mut reset=stage.cancel();
    assert_eq!(reset.draw_strided([0,288],|_,_,_|{}).words,693);
}

#[test]
fn swap_only_on_commit() {
    let mut old=layer(1);
    old.draw_strided([0,0],|_,_,_|{});
    let mut pair=(old,layer(22).preload([0,0]));
    let mut frame=Frame::<693,24>::new();
    let pending=frame.prepare(&mut pair,|p,f| {
        assert!(!f.activate(&mut p.1,Some(&mut p.0)));
        f.layer(&mut p.0,Some([0,0]));
        f.preload(&mut p.1,99);
    }).unwrap();
    assert_eq!((pending.usage().words,pending.usage().peak),(693,21));
    pending.publish(|_,_,_|{});
    for commit in [false,true] {
        let ready=frame.prepare(&mut pair,|p,f|assert!(f.activate(&mut p.1,Some(&mut p.0)))).unwrap();
        assert_eq!((ready.usage().words,ready.usage().runs,ready.usage().peak),(42,2,21));
        if !commit {
            drop(ready);
            assert!(!pair.1.visible());
            assert_eq!(pair.0.draw_strided([0,0],|_,_,_|{}).words,0);
        } else {
            let mut addrs=Vec::new();
            ready.publish(|a,_,_|addrs.push(a));
            assert_eq!(addrs,vec![0x8201,0x8216]);
        }
    }
    assert!(pair.1.visible());
    assert_eq!(pair.0.draw_strided([0,0],|_,_,_|{}).words,693);
}

#[test]
fn reject_shared_columns_even_while_hidden() {
    let mut pair=(layer(1),layer(21).preload([0,0]));
    let mut frame=Frame::<1024,64>::new();
    let err=frame.prepare_bounded(&mut pair,|p,f|{
        f.layer(&mut p.0,Some([0,0]));
        f.preload(&mut p.1,0);
    }).err();
    assert_eq!(err,Some(BoundError::Frame(Error::Overlap(21))));
    assert_eq!(pair.1.remaining(),COLS);
}

#[test]
fn column_stride_and_outside_tiles() {
    let tiles:Vec<_>=(0..35).map(|id|tile(id+1)).collect();
    let grid=Grid::new(5,7,&tiles).unwrap();
    let edge=tile(500);
    for origin in [[-16,-32],[0,0],[64,80],[80,112],[i32::MIN,i32::MAX]] {
        let mut page=Layer::new(grid,edge,1).unwrap();
        let mut ram=vec![0u16;0x8800];
        page.draw_strided(origin,|a,s,d|write(&mut ram,a,s,d));
        for col in 0..21usize {
            for j in 0..15 {
                let x=(origin[0]>>4)+col as i32;
                let y=(origin[1]>>4)+j;
                let addr=(col+1)*64+2*(y as usize&31);
                let expected=grid.get(x,y).copied().unwrap_or(edge).words();
                assert_eq!(&ram[addr..addr+2],&expected);
            }
        }
    }
}

#[test]
fn full_preload_at_each_budget_boundary() {
    for (y,runs) in [(0,24), (287,24), (288,45), (-1,45), (i32::MIN,24), (i32::MAX,45)] {
        let mut stage=layer(1).preload([0,y]);
        assert_eq!(stage.batch(693,runs),COLS);
        assert_eq!(stage.batch(692,runs),COLS-1);
        assert_eq!(stage.batch(693,runs-1),COLS-1);
        let mut frame=Frame::<693,45>::new();
        for left in (1..=COLS).rev() {
            let cost=stage.traffic(u16::MAX);
            assert_eq!(cost.columns,left);
            assert_eq!(stage.batch(cost.words,cost.runs),left);
            assert_eq!(stage.batch(cost.words-1,cost.runs),left-1);
            assert_eq!(stage.batch(cost.words,cost.runs-1),left-1);
            frame.prepare(&mut stage,|p,out|out.preload(p,1)).unwrap().publish(|_,_,_|{});
        }
        assert_eq!(stage.traffic(u16::MAX),Traffic::default());
        assert_eq!(stage.batch(u16::MAX,u16::MAX),0);
    }
}

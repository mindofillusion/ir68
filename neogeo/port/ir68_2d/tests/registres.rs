//! Réservé au banc. Conserver l'ordre des mots sans se limiter au trafic.
use ir68_2d::{frame::Frame,map::{Grid,Layer},sprite::{Actor,Slots,Sprite,Tile}};

fn tile() -> Tile { Tile::new(1,2,false,false).unwrap() }

fn controls(ops:&[(u16,Vec<u16>)], at:u16, count:usize, f:impl Fn(usize)->u16) {
    let rows:Vec<_>=ops.iter().filter(|(a,_)|*a==at).collect();
    assert_eq!(rows.len(),1);
    let expected:Vec<u16>=(0..count).map(f).collect();
    assert_eq!(rows[0].1,expected);
}

#[test]
fn actor_full_width_and_reentry() {
    let slots=Slots::new(8,21).unwrap();
    let data=[tile();21];
    let pose=Sprite::new(slots,1,&data).unwrap();
    let mut actor=Actor::new(slots);
    for x in [-15i16,-1,-320,-15] {
        let mut ops=vec![];
        actor.show(pose,x,-3,|a,d|ops.push((a,d.to_vec()))).unwrap();
        let first=((-x)/16) as usize;
        controls(&ops,0x8408+first as u16,21-first,|i|((x+16*(i+first) as i16) as u16)<<7);
        if x==-15 {
            controls(&ops,0x8008,21,|_|0x0fff);
            controls(&ops,0x8208,21,|_|(499u16<<7)|1);
        }
    }
}

#[test]
fn preloaded_coordinates_in_order() {
    let data=[tile()];
    let mut stage=Layer::new(Grid::new(1,1,&data).unwrap(),tile(),42).unwrap().preload([13,511]);
    let mut work=Frame::<700,48>::new();
    let mut slot=0usize;
    for n in [3u16,1,7,10] {
        let mut ops=vec![];
        work.prepare(&mut stage,|p,c|c.preload(p,n)).unwrap()
            .publish(|a,s,d|{assert_eq!(s,1);ops.push((a,d.to_vec()));});
        controls(&ops,0x802a+slot as u16,n as usize,|_|0x0fff);
        controls(&ops,0x842a+slot as u16,n as usize,|i|((16*(slot+i) as i16-13) as u16)<<7);
        slot+=n as usize;
    }
    let mut ops=vec![];
    work.prepare(&mut stage,|p,c|assert!(c.activate(p,None))).unwrap()
        .publish(|a,_,d|ops.push((a,d.to_vec())));
    controls(&ops,0x822a,21,|_|(1007u16<<7)|32);
}

#[test]
fn axes_separes_et_reprise_apres_masquage() {
    let data=[tile()];
    let mut page=Layer::new(Grid::new(1,1,&data).unwrap(),tile(),2).unwrap();
    for _ in 0..2 {
        let mut ops=vec![];
        page.draw_strided([-7,-1],|a,_,d|ops.push((a,d.to_vec())));
        controls(&ops,0x8002,21,|_|0x0fff);
        controls(&ops,0x8202,21,|_|(1007u16<<7)|32);
        controls(&ops,0x8402,21,|i|((16*i as i16-9) as u16)<<7);
        ops.clear();
        page.draw_strided([-6,-1],|a,_,d|ops.push((a,d.to_vec())));
        assert_eq!(ops.len(),1);
        controls(&ops,0x8402,21,|i|((16*i as i16-10) as u16)<<7);
        ops.clear();
        page.draw_strided([-6,-2],|a,_,d|ops.push((a,d.to_vec())));
        assert_eq!(ops.len(),1);
        controls(&ops,0x8202,21,|_|(1006u16<<7)|32);
        page.hide(|_,_|{});
    }
}


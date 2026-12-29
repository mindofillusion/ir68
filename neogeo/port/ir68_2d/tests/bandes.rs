//! Contrats à jouer sur SER5. Référence cellule par cellule et ordre des séries.
use ir68_2d::{frame::Frame,map::{Grid,Layer,COLS,ROWS},sprite::Tile};

fn tile(id:u32) -> Tile {
    Tile::new(id,(id*13) as u8,id&1!=0,id&2!=0).unwrap()
}

fn step(width:u16,height:u16,start:[i32;2],end:[i32;2]) {
    let data:Vec<_>=(0..width as u32*height as u32).map(|i|tile(65530+i)).collect();
    let grid=Grid::new(width,height,&data).unwrap();
    let edge=tile(500000);
    let mut layer=Layer::new(grid,edge,31).unwrap();
    layer.draw(start,|_,_|{}).unwrap();
    let mut actual=vec![];
    let sent=layer.draw(end,|a,w| {
        if a<0x8000 { actual.push((a,w.to_vec())) }
    }).unwrap();
    let [a,b]=start.map(|v|v>>4);
    let [x,y]=end.map(|v|v>>4);
    let dx=x-a;
    let dy=y-b;
    let full=dx.abs()>=COLS as i32 || dy.abs()>=ROWS as i32;
    let mut expected=vec![];
    let mut columns=0;
    for c in 0..COLS as i32 {
        let new=full || !(a..a+COLS as i32).contains(&(x+c));
        let slot=31+if full {c} else {(dx+c).rem_euclid(COLS as i32)};
        let mut previous=None;
        for r in y..y+ROWS as i32 {
            if !new && (b..b+ROWS as i32).contains(&r) { continue }
            let at=(slot*64+2*(r&31)) as u16;
            if previous.is_none() { columns+=1 }
            if previous!=Some(at) {expected.push((at,Vec::new()))}
            expected.last_mut().unwrap().1.extend_from_slice(&grid.get(x+c,r).unwrap_or(&edge).words());
            previous=Some(at+2);
        }
    }
    assert_eq!(sent,columns);
    assert_eq!(actual,expected);
}

#[test]
fn entrees_et_retours_dans_les_deux_sens() {
    for dx in [-20,-7,-1,0,1,7,20] {
        for dy in [-14,-3,-1,0,1,3,14] {
            step(64,48,[320,288],[320+dx*16,288+dy*16]);
        }
    }
}

#[test]
fn bord_haut_bas_et_reutilisation_du_tampon() {
    for y in [-16,-14,-7,-1,0,2,4,6] {
        step(4,5,[1024,0],[-64,y*16]);
        step(4,5,[-64,0],[-48,y*16]);
        step(4,5,[-48,y*16],[-64,0]);
    }
}

#[test]
fn limites_de_reconstruction_et_origines_extremes() {
    for dst in [[336,0],[-336,0],[0,240],[0,-240],[i32::MIN,i32::MAX],[i32::MAX,i32::MIN]] {
        step(32,32,[0,0],dst);
        step(32,32,dst,[0,0]);
    }
}

#[test]
fn carte_haute_et_derniere_cellule() {
    step(2,65535,[0,0],[-16,65530*16]);
    step(2,65535,[-16,65530*16],[0,65521*16]);
}

#[test]
fn morceaux_de_rangee_et_coordonnees_tournees() {
    let cells:Vec<_>=(0..48*32).map(|i|tile(65530+i)).collect();
    let grid=Grid::new(48,32,&cells).unwrap();
    let mut page=Layer::new(grid,tile(0),11).unwrap();
    page.draw_strided([0,0],|_,_,_|{});
    page.draw_strided([64,0],|_,_,_|{});
    let mut stripes=vec![];
    let mut xs=vec![];
    page.draw_strided([83,16],|a,s,d| {
        if s==64 {stripes.push((a,d.to_vec()))}
        if a==0x840b {xs.extend_from_slice(d)}
    });
    let mut expected=vec![];
    for (slot,source,n) in [(16u16,5usize,16usize),(11,21,4)] {
        for k in 0..2 {
            let words:Vec<_>=(source..source+n).map(|x|cells[15*48+x].words()[k]).collect();
            expected.push((slot*64+30+k as u16,words));
        }
    }
    assert_eq!(stripes,expected);
    assert_eq!(xs.len(),21);
    for i in 0..21 {assert_eq!(xs[(5+i)%21],((16*i as i16-3) as u16)<<7)}
}

#[test]
fn precharge_par_tranches_inegales_et_anneau_coupe() {
    let cells:Vec<_>=(0..14*13).map(|i|tile(65530+i)).collect();
    let grid=Grid::new(14,13,&cells).unwrap();
    let edge=tile(400000);
    let mut page=Layer::new(grid,edge,1).unwrap().preload([-32,-48]);
    let mut frame=Frame::<700,48>::new();
    let mut next=0u16;
    for count in [1,6,9,5] {
        let t=page.traffic(count);
        let pending=frame.prepare(&mut page,|p,c|c.preload(p,count)).unwrap();
        let mut dst=vec![];
        let u=pending.publish(|a,s,d| {
            assert_eq!(s,1);
            if a<0x8000 {dst.push((a,d.to_vec()))}
        });
        assert_eq!((u.words,u.runs),(t.words as usize,t.runs as usize));
        assert_eq!(dst.len(),2*count as usize);
        for col in dst.chunks_exact(2) {
            assert_eq!((col[0].0,col[1].0),((1+next)*64+58,(1+next)*64));
            assert_eq!(col[0].1,edge.words().repeat(3));
            let expected:Vec<_>=(0..12).flat_map(|y|grid.get(next as i32-2,y).unwrap_or(&edge).words()).collect();
            assert_eq!(col[1].1,expected);
            next+=1;
        }
    }
    assert_eq!(page.remaining(),0);
}


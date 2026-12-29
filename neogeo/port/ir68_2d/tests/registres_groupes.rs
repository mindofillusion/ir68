//! Tirs et effets. Exécution réservée au banc SER5.
use ir68_2d::{map::{Grid,Layer},pool::Pool,sprite::{Actor,Slots,Sprite,Tile},volley::{Quad,Quads,Volley}};

fn tile(id:u32,pal:u8) -> Tile { Tile::new(id,pal,false,false).unwrap() }

#[test]
fn volley_distingue_mot_bas_et_attribut() {
    let mut group=Volley::<32>::new(6).unwrap();
    let mut pool=Pool::new();
    pool.spawn([0,5]).unwrap();
    let a=tile(0xffff,0x80);
    group.draw(&pool,a,|p|*p,|_,_,_|{});
    let mut previous=a;
    for next in [tile(0x1ffff,0x80),tile(0x10000,0x80),tile(0x10000,1),
                 tile(0x7ffff,255),tile(0,0),tile(0,0)] {
        let mut got=Vec::new();
        group.draw_split(&pool,next,|p|*p,0,|addr,step,d|got.push((addr,step,d.to_vec())));
        let mut expected=Vec::new();
        for part in 0..2 {
            if previous.words()[part]!=next.words()[part] {
                expected.push((384+part as u16,64,vec![next.words()[part];32]));
            }
        }
        assert_eq!(got,expected);
        previous=next;
    }
}

#[test]
fn quatre_mots_independants_sans_changement_de_position() {
    let a=[tile(33,1);4];
    let mut b=a;
    b[0]=tile(36,1);
    let mut c=a;
    c[2]=tile(33,3);
    let mut d=a;
    d[1]=tile(55,1);
    let mut e=a;
    e[3]=tile(33,5);
    let mut pool=Pool::new();
    let mut group=Quads::<4>::new(10).unwrap();
    for x in [0,32,64,96] {pool.spawn(Quad{xy:[x,0],tiles:&a}).unwrap()}
    group.draw(&pool,|_,_,_|{});
    pool.update(|q|{ q.tiles=[&b,&c,&d,&e][q.xy[0] as usize/32];true });
    let mut writes=Vec::new();
    group.draw(&pool,|a,s,d|writes.push((a,s,d.to_vec())));
    assert_eq!(writes,[(10*64,64,vec![36]),(13*64+1,64,vec![768]),
                       (14*64+2,64,vec![55]),(17*64+3,64,vec![1280])]);
    group.draw_split(&pool,0,|_,_,_|panic!());
}

#[test]
fn intervalles_distincts_pour_les_quatre_registres() {
    let mut poses=[[tile(9,1);4];8];
    let a=poses[0];
    for i in [0,7] {poses[i][0]=tile(10,1)}
    for i in [1,6] {poses[i][2]=tile(9,2)}
    for i in [2,5] {poses[i][1]=tile(11,1)}
    for i in [3,4] {poses[i][3]=tile(9,3)}
    let mut group=Quads::<8>::new(21).unwrap();
    let mut pool=Pool::new();
    for i in 0..8 {pool.spawn(Quad{xy:[32*i,0],tiles:&a}).unwrap()}
    group.draw(&pool,|_,_,_|{});
    pool.update(|q|{q.tiles=&poses[q.xy[0] as usize/32];true});
    let mut writes=vec![];
    group.draw_split(&pool,0,|a,s,d|writes.push((a,s,d.to_vec())));
    let mut expected:Vec<(u16,u16,Vec<u16>)>=vec![];
    for (part,one,two,value) in [(0u16,0u16,14u16,10u16),(1,3,13,512),(2,4,10,11),(3,7,9,768)] {
        for col in [one,two] {expected.push(((21+col)*64+part,64,vec![value]))}
    }
    assert_eq!(writes,expected);
}

#[test]
fn zoom_aux_largeurs_maximales() {
    let mut results=vec![];
    let mut take=|addr:u16,step:u16,d:&[u16]| {
        if (0x8000..0x8200).contains(&addr) {
            assert_eq!(step,1);
            assert!(d.iter().all(|&w|w==0x0fff));
            results.push((addr,d.len()));
        }
    };
    let tiles=[tile(3,2);21];
    let slots=Slots::new(1,21).unwrap();
    let sprite=Sprite::new(slots,1,&tiles).unwrap();
    Actor::new(slots).show(sprite,-1,0,|a,d|take(a,1,d)).unwrap();
    Layer::new(Grid::new(21,1,&tiles).unwrap(),tiles[0],22).unwrap()
        .draw_strided([0,0],&mut take);
    let pool=Pool::<[i16;2],96>::new();
    Volley::new(43).unwrap().draw(&pool,tiles[0],|p|*p,&mut take);
    Quads::<48>::new(139).unwrap().draw(&Pool::new(),&mut take);
    assert_eq!(results,[(0x8001,21),(0x8016,21),(0x802b,96),(0x808b,96)]);
}

#[test]
fn groupe_vide_masquage_et_reprise() {
    let tiles=[tile(17,5);4];
    let mut q=Quads::<3>::new(20).unwrap();
    let mut items=Pool::new();
    let mut ops=vec![];
    q.draw_split(&items,0,|a,_,d|ops.push((a,d.len())));
    assert_eq!(ops,[(0x8014,6),(0x8214,6)]);
    for _ in 0..2 {
        items.spawn(Quad{xy:[304,1],tiles:&tiles}).unwrap();
        ops.clear();
        q.draw_split(&items,0,|a,_,d|ops.push((a,d.len())));
        assert_eq!(ops,[(1280,1),(1281,1),(1282,1),(1283,1),(0x8414,1),(0x8214,1)]);
        items.clear();
        ops.clear();
        q.draw(&items,|a,_,d|ops.push((a,d.len())));
        assert_eq!(ops,[(0x8214,1)]);
    }
}


//! Contrats à exécuter sur SER5.
use ir68_2d::{pool::Pool,sprite::Tile,volley::Volley};

fn tile(id: u32) -> Tile {
    Tile::new(id,2,false,false).unwrap()
}

#[test]
fn first_free_and_tail() {
    let mut empty=Pool::<i32,0>::new();
    assert_eq!(empty.spawn(1),Err(1));
    empty.update(|_| panic!());
    let mut q=Pool::<u16,6>::new();
    for x in 0..6 { q.spawn(x).unwrap() }
    assert_eq!(q.spawn(9),Err(9));
    q.update(|v| *v==0 || *v==3);
    q.spawn(8).unwrap();
    q.spawn(7).unwrap();
    q.spawn(6).unwrap();
    assert_eq!(q.iter().copied().collect::<Vec<_>>(),[0,8,7,3,6]);
    q.update(|_|false);
    assert_eq!(q.len(),0);
    for x in 10..16 { q.spawn(x).unwrap() }
    assert_eq!(q.len(),6);
    assert_eq!(q.iter().next(),Some(&10));
}

#[test]
fn volley_grouped_and_clipped() {
    assert!(Volley::<0>::new(1).is_none());
    assert!(Volley::<97>::new(1).is_none());
    assert!(Volley::<3>::new(379).is_none());
    let mut bank=Volley::<4>::new(10).unwrap();
    let mut pool=Pool::new();
    for x in [-16,0,319,320] { pool.spawn([x,0]).unwrap() }
    let mut writes=Vec::new();
    let n=bank.draw(&pool,tile(8),|p|*p,|a,s,v|writes.push((a,s,v.to_vec())));
    assert_eq!(n,2);
    assert_eq!(writes,vec![
        (640,64,vec![8;4]),(641,64,vec![512;4]),(0x800a,1,vec![4095;4]),
        (0x840a,1,vec![0,319<<7]),(0x820a,1,vec![0xf801,0xf801,0,0]),
    ]);
    bank.draw(&pool,tile(8),|p|*p,|_,_,_|panic!());
    writes.clear();
    bank.draw(&pool,tile(9),|p|*p,|a,s,v|writes.push((a,s,v.to_vec())));
    assert_eq!(writes,vec![(640,64,vec![9;4])]);
    pool.update(|p| {p[1]=1;true});
    writes.clear();
    bank.draw(&pool,tile(9),|p|*p,|a,s,v|writes.push((a,s,v.to_vec())));
    assert_eq!(writes,vec![(0x820a,1,vec![0xf781;2])]);
    pool.update(|_|false);
    writes.clear();
    bank.draw(&pool,tile(9),|p|*p,|a,s,v|writes.push((a,s,v.to_vec())));
    assert_eq!(writes,vec![(0x820a,1,vec![0;2])]);
    pool.spawn([0,0]).unwrap();
    bank.invalidate();
    writes.clear();
    bank.draw(&pool,tile(9),|p|*p,|a,s,v|writes.push((a,s,v.to_vec())));
    assert_eq!(writes.len(),5);
}

#[test]
fn volley_alternating_pages_and_edges() {
    let mut pages=[Volley::<3>::new(1).unwrap(),Volley::new(4).unwrap()];
    let mut ram=vec![0xaaaa;0x8800];
    let mut q=Pool::new();
    for v in [[0,0],[16,16],[32,32]] { q.spawn(v).unwrap() }
    for (tick,y) in [-16,-15,0,223,224,255,i16::MIN,i16::MAX,0,0].into_iter().enumerate() {
        let p=tick%2;
        let x=if tick==9 { 319 } else { -15 };
        let n=pages[p].draw(&q,tile(7),|v|[x+v[0],y],|a,step,words|{
            for (i,&word) in words.iter().enumerate() {
                ram[a as usize+i*step as usize]=word;
            }
        });
        let mut visible=0;
        for i in 0..3 {
            let at=1+3*p+i;
            let left=x+16*i as i16;
            if left < 320 && (-15..224).contains(&y) {
                visible+=1;
                assert_eq!(ram[0x8200+at],(((496-y) as u16)<<7)|1);
                assert_eq!(ram[0x8400+at],(left as u16)<<7);
                assert_eq!(ram[at*64],7);
            } else {
                assert_eq!(ram[0x8200+at],0);
            }
        }
        assert_eq!(visible,n);
    }
}

//! Réservé au banc SER5. Référence logique indépendante de la tête d'anneau.
use ir68_2d::{map::{COLS,Grid,Layer,ROWS,Traffic},sprite::Tile};

fn replay(width:u16,height:u16,origins:&[[i32;2]]) -> Vec<Traffic> {
    let edge=Tile::new(0x7ffff,255,true,true).unwrap();
    let data:Vec<_>=(0..width as u32*height as u32)
        .map(|n|Tile::new(65533+n,(n*11) as u8,n&1!=0,n&2!=0).unwrap()).collect();
    let grid=Grid::new(width,height,&data).unwrap();
    let mut fast=Layer::new(grid,edge,11).unwrap();
    let mut linear=fast.clone();
    let mut vram=vec![0xbeef;0x8800];
    let mut reference=vram.clone();
    let mut log=Vec::new();
    for &[x,y] in origins {
        let mut words=0;
        let mut runs=0;
        let stats=fast.draw_strided([x,y],|address,step,src| {
            assert!(step==1 || step==64);
            assert!(!src.is_empty());
            for (i,&word) in src.iter().enumerate() {
                vram[address as usize+i*step as usize]=word;
            }
            runs+=1;
            words+=src.len() as u16;
        });
        let columns=linear.draw([x,y],|a,src| {
            reference[a as usize..a as usize+src.len()].copy_from_slice(src);
        }).unwrap();
        assert_eq!(stats,Traffic{columns,words,runs});
        assert_eq!(vram,reference);
        let mut seen=[false;COLS as usize];
        for slot in 11..11+COLS as usize {
            let px=(vram[0x8400+slot]>>7) as i32;
            let screen=if px>=497 {px-512} else {px};
            let relative=screen+(x&15);
            assert_eq!(relative&15,0);
            let col=(relative>>4) as usize;
            assert!(col<seen.len() && !seen[col]);
            seen[col]=true;
            let tx=(x>>4)+col as i32;
            for dy in 0..ROWS as i32 {
                let ty=(y>>4)+dy;
                let wanted=if (0..width as i32).contains(&tx) && (0..height as i32).contains(&ty) {
                    data[ty as usize*width as usize+tx as usize]
                } else {edge};
                let index=slot*64+(ty as usize&31)*2;
                assert_eq!(&vram[index..index+2],&wanted.words());
            }
        }
        log.push(stats);
    }
    log
}

#[test]
fn toutes_les_rotations_et_fractions() {
    let mut path=vec![];
    for col in 0..21 {
        for fraction in 0..16 {path.push([col*16+fraction,0]);}
        path.push([col*16+15,16]);
        path.push([col*16+15,0]);
    }
    replay(48,24,&path);
}

#[test]
fn diagonales_sur_deux_segments() {
    let result=replay(48,32,&[[0,0],[64,0],[80,16],[64,0]]);
    // 20 colonnes communes, une colonne neuve et deux séries de position.
    for t in &result[2..] {assert_eq!(*t,Traffic{columns:21,words:112,runs:7})}
}

#[test]
fn bordures_et_lignes_negatives() {
    replay(3,3,&[[-64,-320],[-64,-192],[-48,-144],[-32,-208],[-32,-160],
                  [0,-128],[0,16],[0,64],[-16,48],[-16,-32],[-16,-96]]);
}

#[test]
fn dix_lignes_et_bouclage_vertical() {
    let log=replay(64,64,&[[0,256],[112,256],[112,416],[112,256],[112,256]]);
    for t in &log[2..4] {assert_eq!(*t,Traffic{columns:21,words:441,runs:21})}
    assert_eq!(log[4],Traffic::default());
}

#[test]
fn carte_large_et_adresses_extremes() {
    replay(65535,2,&[[1048528,-224],[1048528,-208],[1048544,-192],
        [i32::MIN,i32::MIN],[i32::MIN+16,i32::MIN+16],
        [i32::MAX,i32::MAX],[i32::MAX-16,i32::MAX-16]]);
}

#[test]
fn changement_de_strategie_et_retour() {
    let path=[[8,0],[8,160],[8,336],[40,352],[24,288],[8,224],[8,0],[8,160]];
    let log=replay(37,34,&path);
    assert_eq!(log[1].runs,21);
    assert_eq!(log[2].words,21*11*2+21);
    assert_eq!(log[1],log[7]);
}


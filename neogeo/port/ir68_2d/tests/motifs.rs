//! Réservé au banc SER5. Toutes les formes sont synthétiques.
use ir68_2d::{
    amiga::{Bitmap,Composite,Layout},
    assets::{atlas::Atlas,motif,palette,patterns::{Bank,Error,Pose}},
    sprite::Tile,
};

fn pose(px:[u8;256])->Composite {
    let mut raw=[0u8;256];
    for (i,c) in px.iter().copied().enumerate() {
        for plane in 0..8 {
            raw[(i/16)*16+2*plane+(i%16)/8]|=((c>>plane)&1)<<(7-(i%8));
        }
    }
    let b=Bitmap::new(&raw,16,16,8,2,Layout::Interleaved).unwrap();
    let mut result=Composite::new();
    result.blit(&b,[0,0],[16,16],[0,0],Some(255),None).unwrap();
    result
}

fn series(n:usize) -> Composite {
    pose(core::array::from_fn(|i|if i<n {i as u8} else {255}))
}

#[test]
fn mirror_and_recolor() {
    let mut bank=Bank::new(0x70000,1).unwrap();
    let mut a=[255;256];
    a[0]=0;
    a[1]=1;
    a[17]=0;
    let first=bank.insert(&pose(a),&[0,65535]).unwrap();
    let orig=first.layers()[0].tile(12).words();
    for (flip,xor) in [0,15,240,255].into_iter().enumerate() {
        let p=pose(core::array::from_fn(|i|a[i^xor]));
        let item=bank.insert(&p,&[17,23]).unwrap();
        let tile=item.layers()[0].tile(12);
        assert_eq!(tile.words()[0],0);
        assert_eq!(tile.words()[1]^orig[1],flip as u16);
        assert_eq!(tile.words()[1]&0xfff0,0x0c70);
        assert_ne!(first.layers()[0].ink(),item.layers()[0].ink());
        assert_eq!(bank.data().len(),128);
    }
}

#[test]
fn empty_and_black() {
    let mut b=Bank::new(0,1).unwrap();
    assert!(b.insert(&Composite::new(),&[]).unwrap().layers().is_empty());
    assert!(b.data().is_empty());
    assert_eq!(b.insert(&series(1),&[]),Err(Error::MissingColor));
    let black=b.insert(&series(1),&[0]).unwrap();
    assert_eq!(black.layers()[0].ink(),palette::Ink::new(&[0]).unwrap());
    assert_eq!(b.data().len(),128);
}

#[test]
fn split_or_reject_without_truncation() {
    let mut b=Bank::new(1,8).unwrap();
    let table:[u16;31]=core::array::from_fn(|i|i as u16);
    for (count,layers) in [(15,1),(16,2),(30,2)] {
        assert_eq!(b.insert(&series(count),&table).unwrap().layers().len(),layers);
    }
    let before=b.data().to_vec();
    assert_eq!(b.insert(&series(31),&table),Err(Error::TooManyColors));
    assert_eq!(b.data(),before.as_slice());
    assert_eq!(b.insert(&series(31),&[3;31]).unwrap().layers().len(),1);
}

#[test]
fn two_layers_or_nothing_at_rom_limit() {
    let mut b=Bank::new(Tile::LIMIT-1,1).unwrap();
    assert!(Bank::new(Tile::LIMIT,1).is_none());
    assert!(Bank::new(u32::MAX,2).is_none());
    assert!(Bank::new(0,0).is_none());
    let table:[u16;16]=core::array::from_fn(|i|i as u16);
    assert_eq!(b.insert(&series(16),&table),Err(Error::Full));
    assert!(b.data().is_empty());
    let last=b.insert(&series(1),&table).unwrap();
    assert_eq!(last.layers()[0].id(),Tile::LIMIT-1);
    assert_eq!(b.insert(&series(1),&table).unwrap(),last);
}

#[test]
fn duplicate_in_one_batch_and_legacy_plane() {
    let mut a=Atlas::new(8,&[0,0xffffff],&[[1;16]]);
    let p=[0u8;128];
    let q=[7u8;128];
    assert_eq!(a.intern([&p,&p],9),Some([8,8]));
    assert_eq!(a.intern([&q,&p],9),None);
    assert_eq!(a.data.len(),128);
    a.plane(&[1;512],32,12);
    assert_eq!(a.map,[0,9,12,0,0,9,12,0]);
    assert_eq!(a.data.len(),256);
}

// Reconstituer uniquement depuis la ROM, les attributs SCB et les écritures
// de la banque de palettes. Relire les pixels avec le décodeur commun.
fn decode(b:&Bank, pose:&Pose)->motif::Tile {
    let inks:Vec<_>=pose.layers().iter().map(|p|p.ink()).collect();
    let colors=palette::Bank::new(1,2).unwrap().assign(&inks).unwrap();
    let mut out=motif::Tile::direct(&[0;256]).unwrap();
    for (i,p) in pose.layers().iter().enumerate() {
        let slot=colors.slots[i];
        let [lo,attr]=p.tile(slot).words();
        let number=lo as usize | ((attr as usize&0x70)<<12);
        assert_eq!(attr>>8,slot as u16);
        let start=number*128;
        out.layers[i].planes.copy_from_slice(&b.data()[start..start+128]);
        out.flip=(attr&3) as u8;
        for &(addr,word) in &colors.writes {
            if addr/16==slot as u16 {
                out.layers[i].palette[addr as usize&15]=1+word as u32;
            }
        }
    }
    out
}

#[test]
fn two_layers_round_trip() {
    let table:[u16;30]=core::array::from_fn(|i|(i as u16)*2259);
    let mut bank=Bank::new(0,2).unwrap();
    for xor in [0,15,240,255] {
        let px=core::array::from_fn(|i| if (i^xor)<30 {(i^xor) as u8} else {255});
        let p=bank.insert(&pose(px),&table).unwrap();
        let t=decode(&bank,&p);
        for (i,c) in px.into_iter().enumerate() {
            let expected=if c==255 {0} else {1+table[c as usize] as u32};
            assert_eq!(t.color_at(i&15,i>>4),Some(expected));
        }
    }
    assert_eq!(bank.data().len(),256);
}


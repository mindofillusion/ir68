use ir68_2d::assets::{silhouette::{columns,Mode},tiles};

#[test]
fn empty_and_invalid() {
    for mode in [Mode::Aligned, Mode::Repack] {
        for (len,h) in [(0,1),(128,0),(127,1),(128,2),(2176,17),(4097*128,1)] {
            assert!(columns(&vec![1;len],h,mode,|_|panic!()).is_none());
        }
        columns(&[0;2048],16,mode,|_|panic!()).unwrap();
    }
}

#[test]
fn gaps_and_shared_tiles() {
    let mut data = [0; 128*8];
    data[512+128] = 4;
    data[1023] = 128;
    for mode in [Mode::Aligned, Mode::Repack] {
        let mut count=0;
        columns(&data,4,mode,|s| {
            assert_eq!((s.x,s.y,s.height()),(16,16,3));
            assert_eq!(s.tiles,&data[640..]);
            count+=1;
        }).unwrap();
        assert_eq!(count,1);
    }
}

#[test]
fn all_offsets_and_palette_bits() {
    for start in 1..16 {
        let mut data = Vec::new();
        for n in 0..2 {
            let px=core::array::from_fn(|i| {
                let y=n*16+i/16;
                if (start..start+16).contains(&y) { ((i%16+y)%15+1) as u8 } else { 0 }
            });
            data.extend(tiles::sprite(&px).unwrap());
        }
        let mut count=0;
        columns(&data,2,Mode::Repack,|s| {
            assert_eq!((s.x,s.y as usize,s.height()),(0,start,1));
            let px=core::array::from_fn(|i| ((i%16+i/16+start)%15+1) as u8);
            assert_eq!(s.tiles,&tiles::sprite(&px).unwrap());
            count+=1;
        }).unwrap();
        columns(&data,2,Mode::Aligned,|s| {
            assert_eq!(s.tiles,data);
            count+=1;
        }).unwrap();
        assert_eq!(count,2);
    }
}

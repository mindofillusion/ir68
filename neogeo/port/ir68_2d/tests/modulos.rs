use ir68_2d::amiga::{Bitmap,Layout,Strip,gather_plane,Error};
#[test]
fn signed_pitch() {
    // Valeur fffc du lot 3. Largeur de lecture de test, indépendante du jeu.
    let src=[0x80,1,2,3,4,0x55,0,9];
    let mut dst=[0;12];
    gather_plane(&src,6,&[Strip{offset:0,rows:2,modulo:0xfffcu16 as i16}],&mut dst).unwrap();
    assert_eq!(&dst[6..],&src[2..]);
    let b=Bitmap::new(&dst,48,2,1,6,Layout::Separate).unwrap();
    assert_eq!(b.index(0,0),Some(1));
    assert_eq!(b.index(0,1),Some(0));
}
#[test]
fn switching_pitch(){
    // Lot 22, pas discontinu avec modulo 0x0256.
    let mut src=[0;608];src[606]=7;
    let mut dst=[0;10];
    gather_plane(&src,2,&[Strip{offset:0,rows:2,modulo:0},Strip{offset:6,rows:2,modulo:0x256},
        Strip{offset:2,rows:1,modulo:0}],&mut dst).unwrap();
    assert_eq!(dst,[0,0,0,0,0,0,7,0,0,0]);
}
#[test]
fn reuse_and_reverse(){
    let mut dst=[0;8];
    gather_plane(&[1,2,3,4],2,&[Strip{offset:2,rows:2,modulo:-2},
        Strip{offset:2,rows:2,modulo:-4}],&mut dst).unwrap();
    assert_eq!(dst,[3,4,3,4,3,4,1,2]);
}
#[test]
fn atomic_range(){
    let mut dst=[9;4];
    let valid=Strip{offset:0,rows:1,modulo:0};
    for s in [Strip{offset:usize::MAX,..valid},Strip{rows:2,modulo:-4,..valid},
              Strip{offset:1,..valid},Strip{rows:0,..valid}]{
        assert!(gather_plane(&[1,2],2,&[valid,s],&mut dst).is_err());
        assert_eq!(dst,[9;4]);
    }
    assert_eq!(gather_plane(&[1,2],2,&[valid],&mut dst),Err(Error::Length));
    assert_eq!(dst,[9;4]);
}


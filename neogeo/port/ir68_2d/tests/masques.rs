//! Scénarios hôte à réserver au banc SER5. Motifs synthétiques.
use ir68_2d::{amiga::{Bitmap,Composite,Error,Layout,TilePalette},
              assets::{palette::Ink,tiles}};

fn mono(src:&[u8]) -> Bitmap<'_> {
    Bitmap::new(src,16,16,1,2,Layout::Separate).unwrap()
}

fn pose(src:&Bitmap<'_>) -> Composite {
    let mut tile=Composite::new();
    tile.blit(src,[0,0],[16,16],[0,0],None,None).unwrap();
    tile
}

#[test]
fn no_mask_matches_direct_encoding() {
    let mut bytes=[0;128];
    for i in 0..16 { bytes[i*8]=0xaa; bytes[i*8+5]=0x55; }
    let bitmap=Bitmap::new(&bytes,16,16,2,4,Layout::Interleaved).unwrap();
    assert_eq!(pose(&bitmap).pack(),bitmap.tile([0,0],None,None));
}

#[test]
fn opaque_zero_covers_background_only_inside_mask() {
    let mut c=pose(&mono(&[255;32]));
    let mut mask=[0u8;64];
    mask[0]=0x80;
    mask[2]=0xff;
    let m=Bitmap::new(&mask,16,16,1,4,Layout::Interleaved).unwrap();
    c.blit(&mono(&[0;32]),[0,0],[16,16],[0,0],None,Some(&m)).unwrap();
    let t=c.pack().unwrap();
    assert_eq!(&t.opaque[..2],&[0,1]);
    let mut ids=[2;256];
    ids[0]=1;
    assert_eq!(t.bytes,tiles::sprite(&ids).unwrap());
}

#[test]
fn color_key_wins_even_with_mask() {
    let mut c=pose(&mono(&[0;32]));
    let before=c.pack().unwrap();
    let a=mono(&[255;32]);
    c.blit(&a,[0,0],[16,16],[0,0],Some(1),Some(&a)).unwrap();
    assert_eq!(c.pack().unwrap(),before);
}

#[test]
fn clipped_copy_and_offscreen_extremes() {
    let mut c=Composite::new();
    let mut bits=[0;32];
    bits[2]=0x40;
    let src=mono(&bits);
    c.blit(&src,[0,0],[2,2],[-1,-1],None,None).unwrap();
    c.blit(&src,[1,1],[2,2],[15,15],None,None).unwrap();
    for xy in [[i16::MIN,0],[0,i16::MIN],[i16::MAX,i16::MAX]] {
        c.blit(&src,[0,0],[16,16],xy,None,None).unwrap();
    }
    let mut ids=[0;256];
    ids[0]=1;
    ids[255]=1;
    assert_eq!(c.pack().unwrap().bytes,tiles::sprite(&ids).unwrap());
}

#[test]
fn refusal_leaves_previous_layers_intact() {
    let a=mono(&[0;32]);
    let b=Bitmap::new(&[0;64],16,16,2,2,Layout::Separate).unwrap();
    let mut c=pose(&a);
    let before=c.pack().unwrap();
    assert_eq!(c.blit(&a,[0,0],[0,1],[0,0],None,None),Err(Error::Dimensions));
    assert_eq!(c.blit(&a,[1,0],[16,16],[30,30],None,None),Err(Error::Outside));
    assert_eq!(c.blit(&a,[65535,0],[2,1],[0,0],None,None),Err(Error::Outside));
    assert_eq!(c.blit(&a,[0,0],[1,1],[0,0],None,Some(&b)),Err(Error::Mask));
    assert_eq!(c.pack().unwrap(),before);
}

#[test]
fn one_palette_keeps_indices_across_poses() {
    let mut p=TilePalette::default();
    let first=pose(&mono(&[255;32])).pack_into(&mut p).unwrap();
    let last=pose(&mono(&[0;32])).pack_into(&mut p).unwrap();
    assert_eq!(p.indices(),&[1,0]);
    assert_eq!(p.ink(&[0]),None);
    assert_eq!(p.ink(&[0,42]),Ink::new(&[42,0]));
    assert_eq!(first,tiles::sprite(&[1;256]).unwrap());
    assert_eq!(last,tiles::sprite(&[2;256]).unwrap());
}

#[test]
fn only_final_visible_colors_count() {
    let mut bytes=[0;128];
    for (i,pair) in [[0x55,0x55],[0x33,0x33],[0x0f,0x0f],[0,0xff]].iter().enumerate() {
        bytes[i*32..i*32+2].copy_from_slice(pair);
    }
    let src=Bitmap::new(&bytes,16,16,4,2,Layout::Separate).unwrap();
    let mut c=pose(&src);
    let mut p=TilePalette::default();
    pose(&mono(&[0;32])).pack_into(&mut p).unwrap();
    let before=p;
    assert_eq!(c.pack_into(&mut p),Err(Error::TooManyColors));
    assert_eq!(p,before);
    c.blit(&mono(&[0;32]),[0,0],[1,1],[15,0],None,None).unwrap();
    c.pack_into(&mut p).unwrap();
    assert_eq!(p.indices().len(),15);
}


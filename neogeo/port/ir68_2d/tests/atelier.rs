//! Exécution réservée au banc autorisé.
use ir68_2d::{amiga::{Bitmap,Error,Layout}, play::{PalInput,Event,Wave},
              map::{Grid,Layer}, sprite::{Slots,Tile}, pool::Pool};

#[test]
fn pal_fronts() {
    let mut pad = PalInput::default();
    assert_eq!(pad.refresh(0).unwrap().pressed,0);
    assert!(pad.refresh(1).is_none());
    let keys = pad.refresh(0).unwrap();
    assert_eq!((keys.held,keys.pressed,keys.released),(0,1,1));
    assert_eq!(pad.refresh(0).unwrap().pressed,0);
}

#[test]
fn wave_retry() {
    let events = [Event{at:4,value:7}, Event{at:4,value:9}];
    let mut q = Wave::new(&events).unwrap();
    let mut pool = Pool::<u16,1>::new();
    assert_eq!(q.dispatch(3,3,|_|true),0);
    assert_eq!(q.dispatch(4,3,|v|pool.spawn(*v).is_ok()),1);
    assert_eq!(pool.iter().next(),Some(&7));
    pool.update(|_|false);
    assert_eq!(q.dispatch(6,1,|v|pool.spawn(*v).is_ok()),1);
    assert_eq!(pool.iter().next(),Some(&9));
    assert!(q.finished());
    q.restart();
    assert_eq!(q.dispatch(8,0,|_|true),0);
    assert!(!q.finished());
}

#[test]
fn planar_padding_mask() {
    let mut a = [0;128];
    let mut b = a;
    a[0]=128;
    a[64+4]=64;
    b[0]=128;
    b[8+4]=64;
    let x = Bitmap::new(&a,16,16,2,4,Layout::Separate).unwrap();
    let y = Bitmap::new(&b,16,16,2,4,Layout::Interleaved).unwrap();
    let tile = x.tile([0,0],None,None).unwrap();
    assert_eq!(tile,y.tile([0,0],None,None).unwrap());
    assert_eq!(&tile.opaque[..3], &[1,0,2]);
    assert_eq!(tile.count,3);
    let mask = Bitmap::new(&[0;32],16,16,1,2,Layout::Separate).unwrap();
    assert_eq!(x.tile([0,0],None,Some(&mask)).unwrap().count,0);
    assert_eq!(x.tile([1,0],None,None),Err(Error::Outside));
    let mut colors = [0;128];
    colors[..8].copy_from_slice(&[0x55,0x55,0x33,0x33,0x0f,0x0f,0,255]);
    let c = Bitmap::new(&colors,16,16,4,2,Layout::Interleaved).unwrap();
    assert_eq!(c.tile([0,0],None,None),Err(Error::TooManyColors));
    assert_eq!(c.tile([0,0],Some(0),None).unwrap().count,15);
}

#[test]
fn strided_and_linear() {
    let cells: Vec<_> = (0..64*64).map(|id| Tile::new(id,id as u8,false,true).unwrap()).collect();
    let grid = Grid::new(64,64,&cells).unwrap();
    let mut a = Layer::new(grid,cells[0],3).unwrap();
    let mut b = Layer::new(grid,cells[0],3).unwrap();
    let mut x = vec![0;0x8800];
    let mut y = x.clone();
    for pos in [[0,0],[16,16],[32,48],[80,96],[-32,-16],[0,0],[0,144],[0,320],[80,512]] {
        a.draw(pos,|at,data| x[at as usize..at as usize+data.len()].copy_from_slice(data)).unwrap();
        let stats = b.draw_strided(pos,|at,step,data| {
            for (j,&v) in data.iter().enumerate() { y[at as usize + j * step as usize] = v }
        });
        assert_eq!(x,y);
        if pos == [16,16] { assert_eq!((stats.words,stats.runs),(112,5)) }
    }
    let mut sizes = vec![];
    Slots::new(1,65).unwrap().hide(|_,d|sizes.push(d.len()));
    assert_eq!(sizes,vec![32,32,1]);
}

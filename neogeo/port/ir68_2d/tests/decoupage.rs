//! Exécution réservée au SSD de SER5. Le modèle parcourt les pixels en i32.
use ir68_2d::{
    pool::Pool,
    sprite::{Actor, Slots, Sprite, Tile},
    volley::{Quad, Quads},
};
use std::collections::BTreeMap;

type Column = [u16; 7];

#[derive(Default)]
struct Vram(BTreeMap<u16, u16>);

impl Vram {
    fn send(&mut self, at: u16, step: u16, words: &[u16]) {
        for (i, &word) in words.iter().enumerate() {
            self.0.insert(at + i as u16 * step, word);
        }
    }

    fn columns(&self) -> Vec<Column> {
        (1..=2u16).filter_map(|s| {
            let at = s * 64;
            let y = self.0[&(0x8200+s)];
            if y == 0 { return None }
            Some([at, at+1, at+2, at+3, 0x8000+s, 0x8200+s, 0x8400+s]
                .map(|addr| self.0[&addr]))
        }).collect()
    }
}

fn model(x:i16, y:i16, tiles:&[Tile;4]) -> Vec<Column> {
    let (x,y) = (i32::from(x),i32::from(y));
    let mut result = Vec::new();
    if !(y..y+32).any(|p| (0..224).contains(&p)) { return result }
    for k in 0..2 {
        let start = x + k as i32 * 16;
        if !(start..start+16).any(|p| (0..320).contains(&p)) { continue }
        let [a,b] = tiles[2*k].words();
        let [c,d] = tiles[2*k+1].words();
        result.push([a,b,c,d,4095,((496-y).rem_euclid(512)*128+2) as u16,
                     (start.rem_euclid(512)*128) as u16]);
    }
    result
}

fn path(points: impl IntoIterator<Item=[i16;2]>, split:bool) {
    let tiles = core::array::from_fn(|i|
        Tile::new(0x70011+i as u32, 3+i as u8, i>=2, i%2==1).unwrap());
    let slots = Slots::new(1,2).unwrap();
    let sprite = Sprite::new(slots,2,&tiles).unwrap();
    let mut actor = Actor::new(slots);
    let mut group = Quads::<1>::new(1).unwrap();
    let mut pool = Pool::new();
    let (mut a,mut b) = (Vram::default(),Vram::default());
    for [x,y] in points {
        pool.clear();
        pool.spawn(Quad{xy:[x,y],tiles:&tiles}).unwrap();
        actor.show(sprite,x,y,|addr,data| a.send(addr,1,data)).unwrap();
        let send = |addr,step,data:&[u16]| b.send(addr,step,data);
        let count = if split { group.draw_split(&pool,0,send) }
                    else { group.draw(&pool,send) };
        let expected = model(x,y,&tiles);
        assert_eq!(count, (!expected.is_empty()) as u16, "nombre {x} {y}");
        assert_eq!(a.columns(),expected,"acteur {x} {y}");
        assert_eq!(b.columns(),expected,"groupe {x} {y}");
    }
}

#[test]
fn horizontal_both_directions() {
    path((-33..=321).chain((-33..=321).rev()).map(|x| [x,64]),false);
}

#[test]
fn vertical_and_extremes() {
    let xs = [i16::MIN,-32,-31,-17,-16,-15,-1,0,303,304,319,320,i16::MAX];
    let ys = [i16::MIN,-32,-31,-16,-1,0,192,223,224,i16::MAX];
    path(ys.into_iter().flat_map(|y| xs.into_iter().map(move |x| [x,y])),true);
}

#[test]
fn compact_change_and_reentry() {
    path([[-31,-31],[-16,223],[-15,0],[304,0],[-16,0],[-16,0],[-32,0],
          [-16,0],[0,0],[320,0],[319,0],[-31,0]],true);
}


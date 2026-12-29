//! Réservations des colonnes physiques de sprites sur SER5.
use ir68_2d::{
    frame::{BoundError, Error, Frame},
    sprite::{Actor, SlotMap, Slots, Sprite, Tile},
};

fn slots(first: u16, count: u16) -> Slots {
    Slots::new(first, count).unwrap()
}

#[test]
fn every_span_preserves_its_neighbours() {
    assert_eq!(core::mem::size_of::<SlotMap>(), 48);
    assert_eq!(Slots::new(0, 1), None);
    assert_eq!(Slots::new(380, 2), None);
    assert_eq!(Slots::new(1, u16::MAX), None);
    for first in 1..=380 {
        for end in first+1..=381 {
            let span = slots(first, end-first);
            let mut used = SlotMap::new();
            assert_eq!(used.reserve(span), Ok(()));
            assert_eq!(used.conflict(span), Some(first));
            assert_eq!(used.reserve(slots(end-1, 1)), Err(end-1));
            if first > 1 {
                assert_eq!(used.reserve(slots(1, first-1)), Ok(()));
            }
            if end < 381 {
                assert_eq!(used.reserve(slots(end, 381-end)), Ok(()));
            }
            assert_eq!(used.conflict(slots(1, 380)), Some(1));
            used.clear();
            assert_eq!(used, SlotMap::default());
        }
    }
}

#[test]
fn rejected_range_keeps_earlier_words_free() {
    let mut used = SlotMap::new();
    used.reserve(slots(379, 2)).unwrap();
    used.reserve(slots(64, 18)).unwrap();
    let before = used.clone();
    assert_eq!(used.reserve(slots(1, 380)), Err(64));
    assert_eq!(used, before);
    used.reserve(slots(1, 63)).unwrap();
    assert_eq!(used.conflict(slots(82, 298)), Some(379));
}

#[test]
fn frame_reports_the_first_shared_column_and_recovers() {
    let mut frame = Frame::<128, 12>::new();
    let mut pair = (Actor::new(slots(1, 32)), Actor::new(slots(16, 20)));
    let error = frame.prepare(&mut pair, |(a,b), canvas| {
        canvas.actor(a, None);
        canvas.actor(b, None);
    }).err();
    assert_eq!(error, Some(Error::Overlap(16)));
    let error = frame.prepare_bounded(&mut pair, |(a,b), canvas| {
        canvas.actor(b, None);
        canvas.actor(a, None);
    }).err();
    assert_eq!(error, Some(BoundError::Frame(Error::Overlap(16))));
    pair.1 = Actor::new(slots(33, 20));
    let ready = frame.prepare(&mut pair, |(a,b), canvas| {
        canvas.actor(a, None);
        canvas.actor(b, None);
    }).unwrap();
    assert_eq!(ready.usage().reserved, 52);
}

#[test]
fn each_sprite_column_uses_its_own_tiles() {
    for height in 1..=16 {
        let tiles: Vec<_> = (0..3*height as u32)
            .map(|i| Tile::new(65530+i, i as u8, i&1!=0, i&2!=0).unwrap()).collect();
        let sprite = Sprite::new(slots(15, 3), height, &tiles).unwrap();
        let mut copied = Vec::new();
        sprite.load(|addr, words| {
            assert_eq!(addr, (15+copied.len() as u16)<<6);
            copied.push(words.to_vec());
        }).unwrap();
        let expected: Vec<Vec<_>> = tiles.chunks(height as usize)
            .map(|chunk| chunk.iter().flat_map(|tile| tile.words()).collect()).collect();
        assert_eq!(copied, expected);
    }
}

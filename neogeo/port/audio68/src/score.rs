//! Outils hors ligne. Entrées PCM mono signées sur 16 bits, ou notes MIDI.
use std::{vec, vec::Vec};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codec {
    A,
    B,
}
const STEPS: [i32; 49] = [
    16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130,
    143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796,
    876, 963, 1060, 1166, 1282, 1411, 1552,
];
/// Encode les demi-octets dans l'ordre de lecture du YM2610. Fin ramenée au silence.
/// La recherche tient compte du bouclage de l'accumulateur 12 bits en ADPCM-A.
pub fn adpcm(samples: &[i16], codec: Codec) -> Vec<u8> {
    let mut out = vec![0; samples.len().div_ceil(512) * 256];
    let (mut value, mut ix, mut scale) = (0i32, 0i32, 127i32);
    for i in 0..out.len() * 2 {
        let target = samples.get(i).copied().unwrap_or(0) as i32;
        let target = if codec == Codec::A {
            target >> 4
        } else {
            target
        };
        let step = if codec == Codec::A {
            STEPS[ix as usize]
        } else {
            scale
        };
        let mut best = (i32::MAX, 0, 0usize);
        for code in 0..16 {
            let delta = (2 * (code as i32 & 7) + 1) * step / 8;
            let v = value + if code < 8 { delta } else { -delta };
            let v = if codec == Codec::A {
                ((v + 2048) & 4095) - 2048
            } else {
                v.clamp(-32768, 32767)
            };
            let error = (target - v).abs();
            if error < best.0 {
                best = (error, v, code)
            }
        }
        let (_, v, code) = best;
        value = v;
        if codec == Codec::A {
            ix = (ix + [-1, -1, -1, -1, 2, 5, 7, 9][code & 7]).clamp(0, 48)
        } else {
            scale = (scale * [57, 57, 57, 57, 77, 102, 128, 153][code & 7] / 64).clamp(127, 24576)
        }
        out[i / 2] |= (code as u8) << if i % 2 == 0 { 4 } else { 0 };
    }
    out
}
/// Une entrée de partition sur huit octets. 0 représente un silence.
#[derive(Clone, Copy)]
pub struct Step {
    pub lead: u8,
    pub bass: u8,
    pub fm: u8,
    pub drums: u8,
}
fn hz(note: u8) -> f64 {
    440.0 * 2.0f64.powf((note as f64 - 69.) / 12.)
}
fn period(note: u8) -> u16 {
    if note == 0 {
        return 0;
    }
    assert!((36..=108).contains(&note));
    (250000. / hz(note)).round() as u16
}
fn fm(note: u8) -> u16 {
    if note == 0 {
        return 0;
    }
    assert!((24..=107).contains(&note));
    let mut block = 0u16;
    let mut n = hz(note) * 144. * (1u32 << 21) as f64 / 8_000_000.;
    while n > 2047. && block < 7 {
        n *= 0.5;
        block += 1;
    }
    assert!(n <= 2047.);
    (block << 11) | (n.round() as u16)
}
pub fn page(score: &[Step; 32], next: u8) -> Vec<u8> {
    let mut b = Vec::with_capacity(256);
    for s in score {
        b.extend_from_slice(&period(s.lead).to_le_bytes());
        b.extend_from_slice(&period(s.bass).to_le_bytes());
        b.extend_from_slice(&fm(s.fm).to_le_bytes());
        assert!(s.drums < 64);
        b.extend_from_slice(&[s.drums, 0]);
    }
    assert!(next < 32);
    b[255] = next;
    b
}
#[repr(u8)]
#[derive(Clone, Copy)]
pub enum Pan {
    Left = 128,
    Right = 64,
    Center = 192,
}
pub struct Sample<'a> {
    pub pcm: &'a [i16],
    pub pan: Pan,
    pub level: u8,
}
/// Une page V de 1 Mio et les deux tables d'initialisation du pilote.
pub struct Bank {
    pub v: Vec<u8>,
    pub a: Vec<u8>,
    pub b: Vec<u8>,
}
pub fn bank(drums: [Sample<'_>; 6], effect: Sample<'_>, delta: u16) -> Bank {
    assert!(delta > 0);
    let mut v = Vec::new();
    let mut a = vec![1, 62];
    let mut b = Vec::new();
    for (i, s) in drums.into_iter().chain([effect]).enumerate() {
        assert!(!s.pcm.is_empty() && s.pcm.len() <= 2 * (1048576 - v.len()));
        let start = (v.len() / 256) as u16;
        v.extend(adpcm(s.pcm, if i == 6 { Codec::B } else { Codec::A }));
        let end = (v.len() / 256 - 1) as u16;
        let [lo, hi] = start.to_le_bytes();
        let [last, top] = end.to_le_bytes();
        let c = i as u8;
        if i < 6 {
            assert!(s.level < 32);
            a.extend_from_slice(&[
                8 + c,
                (s.pan as u8) | s.level,
                16 + c,
                lo,
                24 + c,
                hi,
                32 + c,
                last,
                40 + c,
                top,
            ]);
        } else {
            let [l, h] = delta.to_le_bytes();
            b.extend_from_slice(&[
                17,
                s.pan as u8,
                18,
                lo,
                19,
                hi,
                20,
                last,
                21,
                top,
                25,
                l,
                26,
                h,
                27,
                s.level,
            ]);
        }
    }
    a.push(255);
    b.push(255);
    v.resize(1048576, 0);
    Bank { v, a, b }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Sample<'static> {
        Sample {
            pcm: &[0; 513],
            pan: Pan::Center,
            level: 28,
        }
    }
    #[test]
    fn addresses() {
        let v = bank(core::array::from_fn(|_| sample()), sample(), 0x6000);
        assert_eq!(v.a[2..12], [8, 220, 16, 0, 24, 0, 32, 1, 40, 0]);
        assert_eq!(v.b[2..10], [18, 12, 19, 0, 20, 13, 21, 0]);
        assert_eq!(v.v.len(), 1048576);
    }
    #[test]
    #[should_panic]
    fn level() {
        let mut d = core::array::from_fn(|_| sample());
        d[1].level = 32;
        bank(d, sample(), 0x100);
    }
    #[test]
    #[should_panic]
    fn invalid_mask() {
        page(
            &[Step {
                lead: 0,
                bass: 0,
                fm: 0,
                drums: 64,
            }; 32],
            0,
        );
    }
    #[test]
    fn tuning() {
        assert_eq!(period(69), 568);
        assert_eq!(period(0), 0);
        assert_eq!(fm(0), 0);
    }
    #[test]
    fn length() {
        assert_eq!(adpcm(&[0; 513], Codec::B).len(), 512);
        assert_eq!(adpcm(&[0; 2], Codec::A).len(), 256);
    }
    #[test]
    fn peak() {
        for c in [Codec::A, Codec::B] {
            let b = adpcm(&[32767, -32768], c);
            assert!(b[0] >> 4 < 8);
            assert!(b[0] & 8 != 0);
        }
    }
    #[test]
    fn empty() {
        assert_eq!(adpcm(&[], Codec::A).len(), 0);
    }
    #[test]
    fn room() {
        let s = Step {
            lead: 0,
            bass: 0,
            fm: 0,
            drums: 0,
        };
        assert_eq!(page(&[s; 32], 0), vec![0; 256]);
    }
    #[test]
    #[should_panic]
    fn bad_note() {
        period(20);
    }
}
/// Six notes supplémentaires par pas. Zéro coupe la note.
/// La voie spéciale combine quatre opérateurs en parallèle (algorithme 7).
#[derive(Clone, Copy, Default)]
pub struct Layer {
    pub chord: [u8; 4],
    pub left: u8,
    pub right: u8,
    /// Décalage par rapport au tempo global. Le pilote borne la durée à 2…15.
    pub groove: i8,
    /// Profondeur du vibrato FM 1, puis SSG-EG du quatrième opérateur.
    pub vibrato: u8,
    pub envelope: u8,
}
/// Deux tables de 8 Kio, indexées par le même couple (page, pas) que la partition.
pub fn layers(pages: &[[Layer; 32]]) -> Vec<u8> {
    assert!(pages.len() <= 32);
    let mut b = vec![0; 16384];
    for (i, s) in pages.iter().flatten().enumerate() {
        let a = i * 8;
        let c = a + 8192;
        for (j, &note) in s.chord.iter().enumerate() {
            b[a + j * 2..a + j * 2 + 2].copy_from_slice(&fm(note).to_le_bytes());
            if note != 0 {
                b[c + 4] |= 16 << j;
            }
        }
        b[c..c + 2].copy_from_slice(&fm(s.left).to_le_bytes());
        b[c + 2..c + 4].copy_from_slice(&fm(s.right).to_le_bytes());
        assert!((-6..=6).contains(&s.groove));
        b[c + 5] = s.groove as u8;
        assert!(s.vibrato <= 7 && (s.envelope == 0 || (8..=15).contains(&s.envelope)));
        b[c + 6] = s.vibrato;
        b[c + 7] = s.envelope;
    }
    b
}
/// Réutilisation du même échantillon B par transposition hors ligne.
pub fn rates(root: u16) -> Vec<u8> {
    assert!(root > 0);
    let mut out = Vec::new();
    for semi in [-12, -9, -7, -5, -3, -2, 0, 2, 3, 5, 7, 12] {
        let d = (root as f64 * 2.0f64.powf(semi as f64 / 12.))
            .round()
            .clamp(1., 65535.) as u16;
        out.extend_from_slice(&d.to_le_bytes());
    }
    out
}
#[test]
fn couche() {
    let mut test = [Layer::default(); 32];
    test[31] = Layer {
        chord: [45, 0, 54, 59],
        left: 60,
        right: 0,
        groove: -1,
        ..Layer::default()
    };
    let x = layers(&[test]);
    assert_eq!(x[8192 + 252], 0xd0);
    assert_eq!(x[8192 + 253], 255);
    assert_eq!(x[248..250], fm(45).to_le_bytes());
    assert_eq!(&x[8192 + 248..8192 + 250], &fm(60).to_le_bytes());
}
#[test]
fn transpose() {
    let t = rates(0x6000);
    assert_eq!(&t[..2], &[0, 48]);
    assert_eq!(&t[12..14], &[0, 96]);
    assert_eq!(&t[22..], &[0, 192]);
}

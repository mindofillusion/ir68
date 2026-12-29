//! Générateur ADPCM-A reprenant le pilote prioritaire Ion Rift 08.
//! Commandes 65..95, PCM 18 519 Hz. La voie PSG reste indépendante.
use audio68::score::{adpcm, Codec};
use std::fs;
fn patch(m: &mut [u8], at: usize, old: [u8; 3], op: u8, target: usize) {
    assert_eq!(&m[at..at + 3], &old);
    m[at..at + 3].copy_from_slice(&[op, target as u8, (target >> 8) as u8]);
}
#[allow(dead_code)]
pub fn pack(cues: &[Vec<i16>]) {
    assert!(cues.len() <= 31);
    generate(cues, None)
}
/// (voie 0..5, niveau 0..31). Partage les pages des cues identiques.
pub fn pack_routed(cues: &[Vec<i16>], routes: &[(u8, u8)]) {
    assert_eq!(cues.len(), routes.len());
    assert!(cues.len() <= 31);
    generate(cues, Some(routes))
}
/// Variante à banque étendue. Un seul octet par commande, préfixe 64 inclus.
pub fn pack_bank(cues:&[Vec<i16>], routes:&[(u8,u8)]) {
    assert_eq!(cues.len(), routes.len());
    generate(cues, Some(routes))
}
fn generate(cues: &[Vec<i16>], routes: Option<&[(u8, u8)]>) {
    assert!(!cues.is_empty() && cues.len() <= 127);
    let mut m = include_bytes!("../../ionrift8/sfx.bin").to_vec();
    let mut v = Vec::new();
    let mut pool = audio68::samples::Samples::default();
    let mut pc = m.len();
    patch(&mut m, 0x73, [0x32, 0, 0xf8], 0xc3, pc);
    m.extend([
        0xfe, 0x40, 0x38, 6, 0x32, 1, 0xf8, 0xc3, 0x76, 0, 0x32, 0, 0xf8, 0xc3, 0x76, 0,
    ]);
    pc = m.len();
    patch(&mut m, 0x9e, [0x32, 0, 0xf8], 0xcd, pc);
    m.extend([0x32, 0, 0xf8, 0x32, 1, 0xf8, 0xc9]);
    let ym = m.len();
    m.extend([
        0xdb, 4, 7, 0x38, 0xfb, 0x78, 0xd3, 6, 0, 0, 0, 0, 0, 0, 0x79, 0xd3, 7, 0xc9,
    ]);
    pc = m.len();
    patch(&mut m, 0xb4, [0x3a, 0, 0xf8], 0xcd, pc);
    m.extend([
        0x3a, 1, 0xf8, 0xb7, 0x20, 4, 0x3a, 0, 0xf8, 0xc9, 0x5f, 0xaf, 0x32, 1, 0xf8, 0x7b,
    ]);
    let table = m.len();
    for i in 1..=cues.len() as u8 {
        m.extend([0xfe, 0x40 + i, 0, 0, 0]);
    }
    m.extend([0xaf, 0xc9]);
    for (i, pcm) in cues.iter().enumerate() {
        let data = adpcm(pcm, Codec::A);
        let (a, b, voice, level) = if let Some(routes) = routes {
            let (voice, level) = routes[i];
            assert!(voice < 6 && level <= 31);
            let (first, last) = pool.insert(data);
            (first as usize, last as usize, voice, level)
        } else {
            let a = v.len() / 256;
            v.extend(data);
            (a, v.len() / 256 - 1, 0, 31)
        };
        assert!(b < 4096 && v.len() % 256 == 0);
        pc = m.len();
        patch(&mut m, table + i * 5 + 2, [0; 3], 0xca, pc);
        for (reg, n) in [
            (0, 0x80 | (1 << voice)),
            (1, 63),
            (8 + voice, (0xc0 | level) as usize),
            (16 + voice, a),
            (24 + voice, a >> 8),
            (32 + voice, b),
            (40 + voice, b >> 8),
            (0, 1 << voice),
        ] {
            m.extend([1, n as u8, reg, 0xcd, ym as u8, (ym >> 8) as u8]);
        }
        m.extend([0xaf, 0xc9]);
    }
    assert!(m.len() <= 0x8000);
    fs::write("m1.bin", m).unwrap();
    fs::write("v1.bin", if routes.is_some() { pool.bytes() } else { &v }).unwrap();
}

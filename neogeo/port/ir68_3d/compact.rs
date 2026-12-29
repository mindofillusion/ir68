//! Compression hors ligne de cartes SCB1 et de trajectoires préquantifiées.
//! Toutes les sorties binaires sont en gros-boutiste, prêtes pour le 68000.
//! Les entrées invalides arrêtent la fabrication de la ROM.
extern crate std;
use crate::orbit::unpack_xy;
use std::vec::Vec;

fn word(b: &[u8]) -> u16 {
    u16::from_be_bytes([b[0], b[1]])
}
fn put(b: &mut Vec<u8>, n: u16) {
    b.extend_from_slice(&n.to_be_bytes())
}

/// Chaque ligne source comporte 256 points SCB3/SCB4. Retourne les numéros
/// de ligne à employer et le dictionnaire, sans perte de précision.
pub fn tracks(src: &[u8]) -> (Vec<u16>, Vec<u8>) {
    assert_eq!(src.len() % 1024, 0);
    let mut rows = Vec::new();
    let mut dict = Vec::new();
    for row in src.chunks_exact(1024) {
        let mut packed = Vec::new();
        for p in row.chunks_exact(4) {
            let (y, x) = (word(p), word(&p[2..]));
            let u = u8::try_from((x >> 7).checked_sub(24).unwrap()).unwrap();
            let v = ((y << 1) & 0xff00) | u16::from(u);
            assert_eq!(unpack_xy(v), (y, x), "position hors domaine SCB");
            put(&mut packed, v);
        }
        let index = dict
            .chunks_exact(512)
            .position(|r| r == packed)
            .unwrap_or_else(|| {
                let i = dict.len() / 512;
                dict.extend_from_slice(&packed);
                i
            });
        rows.push(u16::try_from(index).unwrap());
    }
    (rows, dict)
}
/// Le premier identifiant inédit est 'base'. Groupes de 1 à 16 tuiles
/// de même banque et palette, implicites ou explicites. Un index de longs
/// en tête permet la lecture indépendante de toute image en O(tuiles).
pub fn movie(src: &[u8], cells: usize, base: u32) -> Vec<u8> {
    assert!((1..=65535).contains(&cells));
    let size = 4 * cells;
    assert_eq!(src.len() % size, 0);
    let n = src.len() / size;
    let mut dst = std::vec![0;4*n];
    let mut next = base;
    for (i, frame) in src.chunks_exact(size).enumerate() {
        let at = dst.len();
        dst[4 * i..4 * i + 4].copy_from_slice(&u32::try_from(at).unwrap().to_be_bytes());
        put(&mut dst, next as u16);
        put(&mut dst, 0);
        let mut runs = 0u16;
        let mut pos = 0;
        let mut len = 0u16;
        let mut prev = 0u16;
        for cell in frame.chunks_exact(4) {
            let lo = word(cell);
            let attr = word(&cell[2..]);
            assert_eq!(attr & 0xcf, 0);
            let id = u32::from(lo) | (u32::from(attr & 0x30) << 12);
            let seq = id == next;
            let tag = attr | if seq { 128 } else { 0 };
            if len == 0 || len == 16 || prev != tag {
                pos = dst.len();
                put(&mut dst, tag);
                runs += 1;
                len = 0;
                prev = tag;
            }
            dst[pos + 1] = (tag | len) as u8;
            len += 1;
            if seq {
                next += 1
            } else {
                put(&mut dst, lo)
            }
        }
        dst[at + 2..at + 4].copy_from_slice(&(runs - 1).to_be_bytes());
    }
    dst
}
/// Décode une image du flux produit par 'movie' pour la vérification hôte.
/// Réservé aux flux de fabrication internes.
pub fn decode(src: &[u8], frame: usize) -> (Vec<u8>, usize) {
    let head = 4 * frame;
    let offset = u32::from_be_bytes(src[head..head + 4].try_into().unwrap()) as usize;
    let mut r = src[offset..].chunks_exact(2).map(word);
    let mut next = r.next().unwrap();
    let runs = usize::from(r.next().unwrap()) + 1;
    let mut dst = Vec::new();
    for _ in 0..runs {
        let tag = r.next().unwrap();
        for _ in 0..=(tag & 15) {
            let id = if tag & 128 != 0 {
                let t = next;
                next = next.wrapping_add(1);
                t
            } else {
                r.next().unwrap()
            };
            put(&mut dst, id);
            put(&mut dst, tag & 0xff30);
        }
    }
    (dst, runs)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn banque_et_acces_inverse() {
        let mut raw = Vec::new();
        for id in (65534u32..65574).chain(65534..65574) {
            put(&mut raw, id as u16);
            put(&mut raw, 0x1d00 | ((id >> 16) as u16) << 4);
        }
        let buf = movie(&raw, 40, 65534);
        for i in [1, 0] {
            let (d, n) = decode(&buf, i);
            assert_eq!(n, 4);
            assert_eq!(d, raw[160 * i..160 * i + 160]);
        }
    }
    #[test]
    fn mutualisation() {
        let mut raw = Vec::new();
        for i in 0..512 {
            let (y, x) = unpack_xy((i % 256) * 257);
            put(&mut raw, y);
            put(&mut raw, x);
        }
        let (r, t) = tracks(&raw);
        assert_eq!(r, [0, 0]);
        assert_eq!(t.len(), 512);
    }
    #[test]
    #[should_panic]
    fn refuse_flip() {
        movie(&[0, 0, 0, 1], 1, 0);
    }
    #[test]
    #[should_panic]
    fn refuse_perte() {
        tracks(&[0; 1024]);
    }
}

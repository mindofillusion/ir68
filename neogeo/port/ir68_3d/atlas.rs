//! Atlas C-ROM dédoublonné. Sélection de la palette minimisant l'erreur RGB par tuile.
use crate::tiles::sprite;
use std::{collections::HashMap, vec::Vec};
pub struct Atlas {
    base: u32,
    pub data: Vec<u8>,
    pub map: Vec<u8>,
    pub pal: Vec<u8>,
    ids: HashMap<[u8; 128], u32>,
    lut: Vec<Vec<(u32, u8)>>,
}
impl Atlas {
    pub fn new(base: u32, colors: &[u32], palettes: &[[usize; 16]]) -> Self {
        let mut pal = Vec::new();
        let mut lut = Vec::new();
        let rgb = |v: u32| [(v >> 16) & 255, (v >> 8) & 255, v & 255];
        for p in palettes {
            for &i in p {
                let [r, g, b] = rgb(colors[i]).map(|v| (v >> 3) as u16);
                let w = (r & 1) << 14
                    | (g & 1) << 13
                    | (b & 1) << 12
                    | (r >> 1) << 8
                    | (g >> 1) << 4
                    | (b >> 1);
                pal.extend(w.to_be_bytes());
            }
            let mut row = Vec::new();
            for (i, &v) in colors.iter().enumerate() {
                let mut best = if i == 0 { (0, 0) } else { (u32::MAX, 0) };
                for k in 1..16 {
                    let err = rgb(v)
                        .into_iter()
                        .zip(rgb(colors[p[k]]))
                        .map(|(a, b)| a.abs_diff(b).pow(2))
                        .sum::<u32>();
                    if err < best.0 {
                        best = (err, k as u8)
                    }
                }
                row.push(best);
            }
            lut.push(row);
        }
        Self {
            base,
            pal,
            lut,
            data: Vec::new(),
            map: Vec::new(),
            ids: HashMap::new(),
        }
    }
    /// Attribuer des numéros à un petit groupe de tuiles déjà encodées.
    /// La limite est un numéro absolu exclusif. L'échec ne consomme aucun
    /// emplacement. Le contenu complet des 128 octets détermine l'identité.
    pub fn intern<const N:usize>(&mut self, tiles:[&[u8;128];N], limit:u32)
        -> Option<[u32;N]>
    {
        let start = self.base.checked_add(u32::try_from(self.data.len()/128).ok()?)?;
        let mut next = start;
        let mut ids = [0;N];
        for (i,&tile) in tiles.iter().enumerate() {
            let id = if let Some(&known) = self.ids.get(tile) {
                known
            } else if let Some(j) = tiles[..i].iter().position(|&t|t==tile) {
                ids[j]
            } else {
                let fresh = next;
                next = next.checked_add(1)?;
                fresh
            };
            if id >= limit { return None }
            ids[i] = id;
        }
        let mut cursor = start;
        for (&tile,&id) in tiles.iter().zip(&ids) {
            if id == cursor {
                self.ids.insert(*tile,id);
                self.data.extend_from_slice(tile);
                cursor += 1;
            }
        }
        Some(ids)
    }

    pub fn plane(&mut self, buf: &[u8], w: usize, first: usize) {
        assert_eq!(w % 16, 0);
        assert_eq!(buf.len() % (w * 16), 0);
        for x in 0..w / 16 {
            for y in 0..buf.len() / (16 * w) {
                let mut a = [0u8; 256];
                for j in 0..16 {
                    let i = (16 * y + j) * w + 16 * x;
                    a[16 * j..16 * j + 16].copy_from_slice(&buf[i..i + 16])
                }
                let mut best = (u32::MAX, 0);
                for (l, p) in self.lut.iter().enumerate() {
                    let mut err = 0;
                    for &v in &a {
                        err += p[v as usize].0;
                        if err >= best.0 {
                            break;
                        }
                    }
                    if err < best.0 {
                        best = (err, l);
                        if err == 0 {
                            break;
                        }
                    }
                }
                let tile = sprite(&a.map(|v| self.lut[best.1][v as usize].1)).unwrap();
                let [id] = self.intern([&tile],1 << 20).expect("atlas plein");
                assert!(first + best.1 < 256);
                self.map.extend((id as u16).to_be_bytes());
                self.map
                    .extend([(first + best.1) as u8, ((id >> 16) << 4) as u8]);
            }
        }
    }
}
#[test]
fn repeat() {
    let mut a = Atlas::new(65536, &[0, 0xffffff], &[[1; 16]]);
    a.plane(&[1; 512], 32, 12);
    assert_eq!(a.data.len(), 128);
    assert_eq!(a.map, [0, 0, 12, 16, 0, 0, 12, 16]);
}

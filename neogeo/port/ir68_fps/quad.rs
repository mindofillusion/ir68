//! Codage sans perte des couleurs Neo Geo déjà choisies par le moteur.
//! Un index opaque adresse quatre couleurs, décalées de 32 texels sur X et Y.
use std::vec::Vec;

pub struct Quad {
    pub codes: Vec<u8>,
    pub palettes: [[u16; 16]; 4],
}

pub fn encode(colors: &[u16]) -> Option<Quad> {
    assert_eq!(colors.len(), 4096);
    let mut keys = Vec::new();
    let mut palettes = [[0; 16]; 4];
    let mut codes = Vec::with_capacity(4096);
    for i in 0..4096 {
        let key = [0, 32, 2048, 2080].map(|mask| colors[i ^ mask]);
        let id = match keys.iter().position(|v| *v == key) {
            Some(n) => n + 1,
            None => {
                if keys.len() == 15 {
                    return None;
                }
                keys.push(key);
                for q in 0..4 {
                    palettes[q][keys.len()] = key[q];
                }
                keys.len()
            }
        };
        codes.push(id as u8);
    }
    for (i, &id) in codes.iter().enumerate() {
        for (q, mask) in [0, 32, 2048, 2080].into_iter().enumerate() {
            assert_eq!(palettes[q][id as usize], colors[i ^ mask]);
        }
    }
    Some(Quad { codes, palettes })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_boundary() {
        let mut p: Vec<u16> = (0..4096).map(|i| ((i % 32) % 15) as u16).collect();
        assert!(encode(&p).is_some());
        // Un texel décalé crée quatre combinaisons supplémentaires.
        p[0] = 1;
        assert!(encode(&p).is_none());
    }
    #[test]
    fn quadrants() {
        let p: Vec<u16> = (0..4096).map(|i| ((i & 32) + (i & 2048)) as u16).collect();
        let q = encode(&p).unwrap();
        assert_eq!(q.palettes[3][q.codes[0] as usize], 2080);
        assert_eq!(q.palettes[1][q.codes[2080] as usize], 2048);
    }
}

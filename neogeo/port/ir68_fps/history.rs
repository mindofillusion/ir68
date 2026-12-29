//! Cache page par page. Utilisé uniquement pour une vue immobile. On compare
//! aussi les impacts, car une porte ou un script peut changer la géométrie.
use crate::Hit;
#[repr(C)]
pub struct History {
    pub hits: [Hit; 64],
    pub heights: [u16; 64],
}
impl History {
    /// L'appelant a vérifié la page, le premier emplacement, le thème,
    /// les seuils et la table de zoom. Aucun hachage avec collision.
    #[inline(always)]
    pub fn replay(&self, hits: &[Hit; 64], heights: &mut [u16; 64]) -> bool {
        self.changes(hits, heights, &mut []).is_some()
    }

    /// Liste bornée, en ordre vidéo. Si elle déborde, ne publier aucune
    /// hauteur et laisser le chemin complet traiter toute la page.
    #[inline(always)]
    pub fn changes(&self, hits: &[Hit; 64], heights: &mut [u16; 64],
                   changed: &mut [u8]) -> Option<usize> {
        let mut count = 0;
        for (i, (old, new)) in self.hits.iter().zip(hits).enumerate() {
            if old != new {
                *changed.get_mut(count)? = i as u8;
                count += 1;
            }
        }
        heights.copy_from_slice(&self.heights);
        Some(count)
    }
}
#[cfg(test)]
#[test]
fn invalidation() {
    let hit = Hit {
        depth: 512,
        u: 32,
        face: 2,
        edge: 16,
    };
    let history = History {
        hits: [hit; 64],
        heights: [42; 64],
    };
    let mut dst = [0; 64];
    let mut hits = [hit; 64];
    assert!(history.replay(&hits, &mut dst));
    assert_eq!(dst, [42; 64]);
    for value in [
        Hit { depth: 511, ..hit },
        Hit { u: 31, ..hit },
        Hit { face: 3, ..hit },
        Hit { edge: 17, ..hit },
    ] {
        hits[63] = value;
        assert!(!history.replay(&hits, &mut dst));
    }
}

#[cfg(test)]
#[test]
fn sparse_and_dense() {
    let h = Hit { depth: 200, u: 0, edge: 0, face: 2 };
    let page = History { hits: [h;64], heights: [42;64] };
    let mut dst = [99;64];
    let mut ids = [0;2];
    let mut hits = page.hits;
    for i in [0,31,63] { hits[i].u = 1 }
    assert_eq!(page.changes(&hits,&mut dst,&mut ids),None);
    assert_eq!(dst,[99;64]);
    hits[31] = h;
    assert_eq!(page.changes(&hits,&mut dst,&mut ids),Some(2));
    assert_eq!(ids,[0,63]);
    assert_eq!(dst,page.heights);
}

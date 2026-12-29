//! Source de poses IRSP pour compiler.py. Chaque tuile a une palette.
//! Les plans de bits sont ceux de tiles::sprite, par colonne puis par ligne.
extern crate std;
use std::vec::Vec;

pub struct SpriteBank {
    raw: Vec<u8>,
    count: usize,
}

impl SpriteBank {
    /// Premier numéro C-ROM libre après les plans à adressage direct.
    pub fn new(base:u32) -> Option<Self> {
        if base >= crate::sprite::Tile::LIMIT { return None }
        let mut raw = b"IRSP\x00\x01".to_vec();
        raw.extend(base.to_be_bytes());
        Some(Self { raw, count:0 })
    }

    /// Retourne le numéro de pose. Une erreur laisse la banque intacte.
    /// Les deux coordonnées de l'ancre sont relatives au coin supérieur gauche.
    pub fn push(&mut self, data:&[u8], rows:u8, anchor:[i16;2], inks:&[u8]) -> Option<usize> {
        let h=rows as usize;
        if !(1..=16).contains(&h) || data.len()%(128*h)!=0 ||
           data.len()/128!=inks.len() {return None}
        let w=inks.len()/h;
        if !(1..=381).contains(&w) {return None}
        0i16.checked_sub(anchor[0])?;
        0i16.checked_sub(anchor[1])?;
        ((w-1) as i16*16).checked_sub(anchor[0])?;
        (rows as i16*16-1).checked_sub(anchor[1])?;
        for a in [w as i16,h as i16,anchor[0],anchor[1]] {
            self.raw.extend(a.to_be_bytes());
        }
        self.raw.extend_from_slice(inks);
        self.raw.extend_from_slice(data);
        let id=self.count;
        self.count+=1;
        Some(id)
    }
    pub fn count(&self) -> usize { self.count }
    pub fn bytes(&self) -> &[u8] { &self.raw }
}

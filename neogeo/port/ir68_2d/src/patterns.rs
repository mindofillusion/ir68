//! Atlas exact pour les poses préparées sur l'hôte.
use crate::{amiga::Composite, sprite::Tile};
use super::{atlas::Atlas, motif, palette::Ink};

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Error {
    MissingColor,
    TooManyColors,
    Full,
}

/// Une couche physique. La palette matérielle est attribuée par le pilote.
#[derive(Clone,Copy,Debug,Default,Eq,PartialEq)]
pub struct Piece {
    id:u32,
    flip:u8,
    ink:Ink,
}

impl Piece {
    pub fn id(&self) -> u32 { self.id }
    pub fn ink(&self) -> Ink { self.ink }
    pub fn tile(&self, slot:u8) -> Tile {
        Tile::new(self.id,slot,self.flip&1!=0,self.flip&2!=0).unwrap()
    }
}

/// Zéro couche si la pose est vide. Deux couches disjointes au-delà de
/// quinze mots de couleur. Le jeu doit réserver les deux colonnes.
#[derive(Clone,Copy,Debug,Default,Eq,PartialEq)]
pub struct Pose {
    layers:[Piece;2],
    len:u8,
}

impl Pose {
    pub fn layers(&self) -> &[Piece] { &self.layers[..self.len as usize] }
}

/// Un seul propriétaire pour le dictionnaire et les données de C-ROM.
pub struct Bank {
    atlas:Atlas,
    limit:u32,
}

impl Bank {
    /// Plage réservée en tuiles de 128 octets, sans emplacement implicite.
    pub fn new(first:u32, slots:u32) -> Option<Self> {
        let limit=first.checked_add(slots)?;
        if slots==0 || limit>Tile::LIMIT { return None }
        Some(Self { atlas:Atlas::new(first,&[],&[]), limit })
    }

    pub fn data(&self) -> &[u8] { &self.atlas.data }

    /// Les mots de couleur sont fournis sans approximation par le projet.
    /// L'atlas ne change pas si l'une des deux couches ne tient pas.
    pub fn insert(&mut self, source:&Composite, colors:&[u16]) -> Result<Pose,Error> {
        let keys=source.keys(colors).ok_or(Error::MissingColor)?;
        let item=motif::Tile::canonical(&keys).ok_or(Error::TooManyColors)?;
        let [a,b]=&item.layers;
        let mut result=Pose::default();
        result.len=item.colors.div_ceil(15);
        let ids=match result.len {
            0 => return Ok(result),
            1 => {
                let [id]=self.atlas.intern([&a.planes],self.limit).ok_or(Error::Full)?;
                [id,0]
            }
            _ => self.atlas.intern([&a.planes,&b.planes],self.limit).ok_or(Error::Full)?,
        };
        for i in 0..result.len as usize {
            let n=(item.colors as usize-i*15).min(15);
            let mut words=[0;15];
            for (dst,&key) in words.iter_mut().zip(&item.layers[i].palette[1..=n]) {
                *dst=(key-1) as u16;
            }
            result.layers[i]=Piece {
                id:ids[i], flip:item.flip, ink:Ink::new(&words[..n]).unwrap(),
            };
        }
        Ok(result)
    }
}


//! Construction hôte de la ROM ADPCM-A. Les pages sont inclusives.
use std::{collections::BTreeMap, vec::Vec};
/// Réutilise les échantillons identiques bit pour bit, même si les notes diffèrent.
#[derive(Default)]
pub struct Samples {
    data: Vec<u8>,
    entries: BTreeMap<Vec<u8>, (u16, u16)>,
}
impl Samples {
    /// Affecte un flux complet à une seule banque de 1 Mio.
    /// Le flux doit être aligné sur 256 octets et tenir dans la banque.
    pub fn insert(&mut self, stream: Vec<u8>) -> (u16, u16) {
        const BANK: usize = 1 << 20;
        if let Some(&range) = self.entries.get(&stream) {
            return range;
        }
        assert!(!stream.is_empty() && stream.len() % 256 == 0 && stream.len() <= BANK);
        let pos = self.data.len();
        if pos % BANK + stream.len() > BANK {
            self.data.resize(pos.next_multiple_of(BANK), 0);
        }
        let first = u16::try_from(self.data.len() / 256).unwrap();
        let last = u16::try_from((self.data.len() + stream.len()) / 256 - 1).unwrap();
        self.data.extend_from_slice(&stream);
        self.entries.insert(stream, (first, last));
        (first, last)
    }
    /// Nombre de flux distincts.
    pub fn count(&self) -> usize {
        self.entries.len()
    }
    /// Contenu avec le remplissage interne aux frontières de banque.
    pub fn bytes(&self) -> &[u8] {
        &self.data
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reutilise_et_aligne() {
        let mut p = Samples::default();
        assert_eq!(p.insert(std::vec![3;256]), (0, 0));
        assert_eq!(p.insert(std::vec![4;1<<20]), (4096, 8191));
        assert_eq!(p.insert(std::vec![3;256]), (0, 0));
        assert_eq!(p.count(), 2);
        assert_eq!(p.bytes().len(), 2 << 20);
    }
    #[test]
    #[should_panic]
    fn refuse_page_incomplete() {
        Samples::default().insert(std::vec![1;255]);
    }
}

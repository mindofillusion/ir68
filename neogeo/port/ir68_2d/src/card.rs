//! Extraction en lecture seule sur image linéaire de carte Neo Geo 2 Kio.
//! L'appelant fournit une image stable, sans entrelacement de bus.
//! Aucun accès BIOS, aucune écriture sur carte, aucune allocation.

pub const BLOCK: usize = 64;
pub const SIZE: usize = 32 * BLOCK;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Format,
    Tables,
    Checksum,
    Chain,
    Duplicate,
    Missing,
    Length,
}

/// Lit un fichier de taille exacte en blocs entiers. La clé comporte
/// l'octet de sous-fichier puis l'identifiant du jeu en ordre big-endian.
/// Toutes les chaînes sont contrôlées avant le premier octet copié.
/// Le format du contenu (version, CRC, etc.) reste à vérifier par l'appelant.
pub fn extract(image: &[u8], key: [u8; 3], dest: &mut [u8]) -> Result<(), Error> {
    if image.len() != SIZE || image[32] != b'N' || image[34] != b'E' {
        return Err(Error::Format);
    }
    let table = &image[192..224];
    if table != &image[256..288] {
        return Err(Error::Tables);
    }
    let sum = table.iter().fold(0u8, |s, &x| s.wrapping_add(x));
    if image[13] != sum || image[14] != sum {
        return Err(Error::Checksum);
    }
    let mut used = 0u32;
    let mut found = None;
    for entry in image[64..192].chunks_exact(4) {
        if entry[0] == 255 { continue; }
        let mut block = entry[3];
        let mut length = 0;
        loop {
            if !(5..32).contains(&block) || used & (1u32 << block) != 0 {
                return Err(Error::Chain);
            }
            used |= 1u32 << block;
            length += BLOCK;
            block = table[block as usize];
            if block == 1 { break; }
        }
        if entry[..3] == key {
            if found.is_some() { return Err(Error::Duplicate); }
            found = Some((entry[3], length));
        }
    }
    let (mut block, length) = found.ok_or(Error::Missing)?;
    if dest.len() != length { return Err(Error::Length); }
    for chunk in dest.chunks_exact_mut(BLOCK) {
        let start = block as usize * BLOCK;
        chunk.copy_from_slice(&image[start..start + BLOCK]);
        block = table[block as usize];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const KEY: [u8;3] = [0, 0x12, 0x34];

    fn seal(x: &mut [u8]) {
        x.copy_within(192..224, 256);
        x[13] = x[192..224].iter().fold(0u8, |s, &v| s.wrapping_add(v));
        x[14] = x[13];
    }

    fn image() -> [u8; SIZE] {
        let mut x = [0; SIZE];
        x[32] = b'N';
        x[34] = b'E';
        x[64..192].fill(255);
        x[64..72].copy_from_slice(&[0,0x12,0x34,31, 1,0x12,0x34,6]);
        x[192+31] = 5;
        x[192+5] = 1;
        x[192+6] = 1;
        x[31*BLOCK] = 92;
        x[5*BLOCK] = 81;
        seal(&mut x);
        x
    }

    #[test]
    fn scattered() {
        let mut dest = [0; 128];
        assert_eq!(extract(&image(), KEY, &mut dest), Ok(()));
        assert_eq!((dest[0], dest[64]), (92, 81));
    }

    #[test]
    fn bad_foreign_chain_never_changes_output() {
        for end in [0, 2, 4, 5, 6, 31, 32, 255] {
            let mut x = image();
            x[192+6] = end;
            seal(&mut x);
            let mut dest = [42; 128];
            assert_eq!(extract(&x, KEY, &mut dest), Err(Error::Chain));
            assert_eq!(dest, [42; 128]);
        }
    }

    #[test]
    fn rejection() {
        let mut dest = [42; 128];
        let mut x = image();
        assert_eq!(extract(&x[..2047], KEY, &mut dest), Err(Error::Format));
        assert_eq!(extract(&x, [0;3], &mut dest), Err(Error::Missing));
        assert_eq!(extract(&x, KEY, &mut dest[..64]), Err(Error::Length));
        x[68] = 0;
        assert_eq!(extract(&x, KEY, &mut dest), Err(Error::Duplicate));
        x[13] ^= 1;
        assert_eq!(extract(&x, KEY, &mut dest), Err(Error::Checksum));
        x[256] ^= 1;
        assert_eq!(extract(&x, KEY, &mut dest), Err(Error::Tables));
        assert_eq!(dest, [42; 128]);
    }
}

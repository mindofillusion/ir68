//! Découpe hors ligne des silhouettes en colonnes Neo Geo indépendantes.
//! C-ROM entrelacée, tuiles rangées de haut en bas puis de gauche à droite.
//! Zoom natif, sans chaînage, retournement, animation matérielle ni changement
//! de palette dans une colonne. La couleur d'indice zéro est transparente.

/// Coordonnées en pixels relatives au coin de l'image initiale.
/// Les tuiles restent contiguës et gardent l'ordre des plans de la source.
#[derive(Debug)]
pub struct Strip<'a> {
    pub x: u16,
    pub y: u16,
    pub tiles: &'a [u8],
}

impl Strip<'_> {
    pub fn height(&self) -> u8 {
        (self.tiles.len() / 128) as u8
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    /// Conserver les références de tuiles de la planche existante.
    Aligned,
    /// Recaler les lignes uniquement si cela retire une tuile supplémentaire.
    Repack,
}

/// Préparer une pose de 1 à 16 tuiles de haut. Aucune émission sur erreur.
/// Un objet transparent est valide et ne produit aucune colonne. Les trous
/// intérieurs restent présents pour ne jamais consommer de sprite en plus.
/// Dans le mode Repack, copier les données pendant le rappel.
pub fn columns(
    crom: &[u8],
    rows: u8,
    mode: Mode,
    mut emit: impl FnMut(Strip<'_>),
) -> Option<()> {
    if !(1..=16).contains(&rows) { return None; }
    let bytes = rows as usize * 128;
    let width = crom.len() / bytes;
    if width == 0 || width > 4096 || crom.len() % bytes != 0 { return None; }
    let mut buffer = [0u8; 16 * 128];
    for (i, col) in crom.chunks_exact(bytes).enumerate() {
        let x = (i * 16) as u16;
        // Dans chaque tuile, 16 lignes de quatre octets par demi-tuile.
        let offset = |y: usize| (y / 16) * 128 + (y % 16) * 4;
        let opaque = |&y: &usize| {
            let a = offset(y);
            (0..4).any(|p| col[a+p] | col[a+64+p] != 0)
        };
        let range = 0..rows as usize * 16;
        let Some(top) = range.clone().find(opaque) else { continue };
        let end = range.rev().find(opaque).unwrap() + 1;
        let first = top / 16;
        let last = (end + 15) / 16;
        let n = (end - top + 15) / 16;
        if mode == Mode::Aligned || n == last - first {
            emit(Strip { x, y: (first * 16) as u16, tiles: &col[first*128..last*128] });
        } else {
            // Le bas de la colonne reste contenu dans le rectangle initial.
            let dst = &mut buffer[..n * 128];
            dst.fill(0);
            for y in top..end {
                for half in [0, 64] {
                    let a = offset(y) + half;
                    let b = offset(y - top) + half;
                    dst[b..b+4].copy_from_slice(&col[a..a+4]);
                }
            }
            emit(Strip { x, y: top as u16, tiles: dst });
        }
    }
    Some(())
}

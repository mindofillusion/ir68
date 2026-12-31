//! Occlusion conservatrice de bandes verticales sous zoom Neo Geo.
//! Origine Y commune, tuiles de 16 lignes, image source de 256 lignes.
//! Tous les calculs portent sur des tailles en pixels, x droit exclu.

/// Demi-hauteur garantie autour du centre. Le certificat est en lignes
/// source. Deux lignes écran sont laissées pour le choix du zoom et l'arrondi.
#[inline(always)]
pub fn safe_half(product: i32) -> i32 {
    (product >> 8) - 2
}

/// Rectangle actif centré. La fin de tuile doit être transparente.
/// Si elle ne l’est pas, inclure le remplissage dans la hauteur testée.
#[inline(always)]
pub fn fits_height(half: i32, height: i32) -> bool {
    ((height + 1) >> 1) <= half
}

/// Limites utilisées par la boucle de masquage des bandes sur 68000.
#[inline(always)]
pub fn covered(left: i32, right: i32, half: i32, x: i32, width: i32, height: i32) -> bool {
    x >= left && x + width <= right && fits_height(half, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges() {
        assert!(covered(10, 30, 15, 10, 20, 30));
        assert!(!covered(10, 30, 15, 9, 20, 30));
        assert!(!covered(10, 30, 15, 10, 21, 30));
        assert!(!covered(10, 30, 15, 10, 20, 31));
        assert!(!covered(0, 0, 0, 0, 1, 1));
    }
}

/// Échelle d'une bande à partir du bord gauche, pas Q8.
/// Le produit tient en 16 bits non signés pour huit bandes et un pas de 4096.
#[inline(always)]
pub fn edge(origin: i32, index: i32, step: i32) -> i32 {
    origin + ((index * step + 128) >> 8)
}

#[cfg(test)]
mod bounds {
    use super::*;

    #[test]
    fn zoom_matches_accumulator() {
        for step in 256..=4096 {
            let (mut cursor, mut acc) = (-17, 128);
            for i in 0..=8 {
                assert_eq!(cursor, edge(-17, i, step));
                acc += step;
                cursor += acc >> 8;
                acc &= 255;
            }
        }
    }
}

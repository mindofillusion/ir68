//! Interpolation exacte à profondeur constante dans le plan de la caméra.

/// Pentes signées Q12 des rayons, de gauche à droite.
/// `first` s'applique à la colonne zéro. Une pente non représentable
/// invalide la série entière. Une série vide reste valide.
pub const fn slopes<const N: usize>(first: i16, step: i16) -> Option<[i16; N]> {
    let mut result = [0; N];
    let mut i = 0;
    let mut current = first as i32;
    while i < N {
        if current < i16::MIN as i32 || current > i16::MAX as i32 {
            return None;
        }
        result[i] = current as i16;
        current += step as i32;
        i += 1;
    }
    Some(result)
}

/// Abscisse d'un texel sur une surface de profondeur constante.
/// Pour un mur perpendiculaire au regard, `origin` inclut l'ancrage et
/// `distance` la profondeur dans les mêmes unités que la texture.
/// Le produit reste signé sur 32 bits. L'arrondi vers le bas est appliqué
/// une seule fois, à la colonne choisie. Le bouclage final est sur 16 bits.
#[inline(always)]
pub const fn texel(origin: i16, distance: i16, slope: i16) -> i16 {
    origin.wrapping_add(((distance as i32 * slope as i32) >> 12) as i16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds() {
        assert_eq!(slopes::<0>(-32768, 32767), Some([]));
        assert_eq!(slopes::<1>(32767, 1), Some([32767]));
        assert_eq!(slopes::<2>(32767, 1), None);
        assert_eq!(slopes::<2>(-32768, -1), None);
        assert_eq!(slopes::<3>(4, -4), Some([4, 0, -4]));
    }

    #[test]
    fn signed_projection() {
        let series = slopes::<96>(-4085, 86).unwrap();
        for slope in series.into_iter().chain([-32768, -1, 0, 1, 32767]) {
            for depth in [-32768, -1, 0, 1, 19, 127, 2047, 32767] {
                for origin in [-32768, -55, 0, 32767] {
                    let exact = (origin as i64 * 4096 + depth as i64 * slope as i64)
                        .div_euclid(4096);
                    assert_eq!(texel(origin, depth, slope), exact as i16);
                }
            }
        }
    }
}

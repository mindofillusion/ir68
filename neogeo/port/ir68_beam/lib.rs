#![no_std]
//! Raccord de deux points projetés sur une tuile 16 × 16.
//! Les coordonnées sont en pixels écran, Y vers le bas. Les quatre
//! styles partagent les mêmes extrémités, y compris à longueur nulle.
pub const LIMIT: i16 = 11;
pub const SIDE: u16 = 23;
pub const BLOCK: u16 = SIDE * SIDE;
pub const TILES: u16 = 4 * BLOCK;

/// Origine de la tuile relative au premier point, sur un axe.
/// Les deux extrémités conservent une marge de deux pixels.
#[inline(always)]
pub fn anchor(delta: i16) -> i16 {
    2 - delta.min(0)
}

/// Calcul sans saturation. Contrat : |dx| et |dy| <= LIMIT, style dans 0..4.
/// Appeler après contrôle des amplitudes de projection ou après subdivision.
#[inline(always)]
pub fn index(dx: i16, dy: i16, style: u16) -> u16 {
    style * BLOCK + ((dy + LIMIT) as u16) * SIDE + (dx + LIMIT) as u16
}

/// Retourne None pour les segments qui doivent être subdivisés.
pub fn checked_index(dx: i16, dy: i16, style: u16) -> Option<u16> {
    if !(-LIMIT..=LIMIT).contains(&dx) || !(-LIMIT..=LIMIT).contains(&dy) || style >= 4 {
        None
    } else {
        Some(index(dx, dy, style))
    }
}

/// Variante hôte, pour construire le banc graphique. Ordre des couleurs :
/// bord, sillage, cœur, pointe. L'indice zéro est transparent.
pub fn tile(id: u16, colors: [u8; 4]) -> [u8; 256] {
    assert!(id < TILES);
    let style = id / BLOCK;
    let dx = (id % SIDE) as i16 - LIMIT;
    let dy = ((id % BLOCK) / SIDE) as i16 - LIMIT;
    let (x, y) = (anchor(dx), anchor(dy));
    let mut out = [0u8; 256];
    let mut put = |a: i16, b: i16, c: u8| {
        out[(b * 16 + a) as usize] = c;
    };
    let n = dx.abs().max(dy.abs()).max(1);
    let interp = |d: i16, i: i16| d.signum() * ((i * d.abs() + n / 2) / n);
    // Dessiner les bords avant le cœur afin de ne pas l'effacer aux raccords.
    if style == 1 || style == 2 {
        for i in 0..=n {
            let (a, b) = (x + interp(dx, i), y + interp(dy, i));
            for (u, v) in [(0, 1), (0, -1), (-1, 0), (1, 0)] {
                put(a + u, b + v, colors[0]);
            }
        }
    }
    for i in 0..=n {
        put(
            x + interp(dx, i),
            y + interp(dy, i),
            colors[if style == 0 { 1 } else { 2 }],
        );
    }
    if style >= 2 {
        let (a, b) = (x + dx, y + dy);
        for (u, v) in [(0, 1), (0, -1), (-1, 0), (1, 0)] {
            if style == 2 {
                put(a + 2 * u, b + 2 * v, colors[1]);
            }
            put(a + u, b + v, colors[2]);
        }
        put(a, b, colors[3]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds() {
        assert_eq!(checked_index(-11, -11, 0), Some(0));
        assert_eq!(checked_index(11, 11, 3), Some(TILES - 1));
        for v in [i16::MIN, -12, 12, i16::MAX] {
            assert_eq!(checked_index(v, 0, 1), None);
            assert_eq!(checked_index(0, v, 1), None);
        }
        assert_eq!(checked_index(0, 0, 4), None);
    }
    #[test]
    fn connectivity() {
        for id in 0..TILES {
            let dx = (id % SIDE) as i16 - LIMIT;
            let dy = (id % BLOCK / SIDE) as i16 - LIMIT;
            let a = anchor(dx);
            let b = anchor(dy);
            let im = tile(id, [1, 2, 3, 4]);
            let start = (b * 16 + a) as usize;
            let end = ((b + dy) * 16 + a + dx) as usize;
            assert_ne!(im[start], 0);
            let mut queue = [0usize; 256];
            let mut visited = [false; 256];
            queue[0] = start;
            visited[start] = true;
            let mut n = 1;
            let mut j = 0;
            while j < n {
                let k = queue[j];
                j += 1;
                for u in (k % 16).saturating_sub(1)..=(k % 16 + 1).min(15) {
                    for v in (k / 16).saturating_sub(1)..=(k / 16 + 1).min(15) {
                        let p = v * 16 + u;
                        if im[p] != 0 && !visited[p] {
                            queue[n] = p;
                            n += 1;
                            visited[p] = true;
                        }
                    }
                }
            }
            assert!(visited[end]);
            assert_eq!(n, im.iter().filter(|&&c| c != 0).count());
            assert_eq!(checked_index(dx, dy, id / BLOCK), Some(id));
        }
    }
}

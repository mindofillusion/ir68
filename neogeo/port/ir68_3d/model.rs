//! IR68 38. Lecture bornée des lots polygonaux Amiga et programme de présentation.
//! Le décodeur ne suppose aucun alignement. Les plages doivent avoir été isolées
//! du reste du modèle. La machine de présentation IR68 a son propre jeu de commandes.
//!
//! # Exemple
//! ```
//! use ir68_3d::model::{faces, run, SHIP};
//! let mut out = Vec::new();
//! let count = faces(&[0, 7, 0, 2, 4, 0], 3, |p| out.push(p.to_vec())).unwrap();
//! assert_eq!(count, 2);
//! assert_eq!(out[1], [5, 3, 1]);
//! let (cap, loin, effets) = run(&SHIP, 320, 130).unwrap();
//! assert_eq!((cap, loin, effets), (2, 1, 0));
//! ```
use crate::flight::{bound, mul};

#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    Truncated,
    Opcode(u8),
    Polygon,
    Vertex,
    Budget,
    NoEnd,
}
/// Décode une plage. Les indices impairs désignent les sommets réfléchis.
/// Le visiteur reçoit chaque face dans son ordre de parcours. Retourne le nombre
/// de faces émises, y compris les symétries. En cas d'erreur, jeter le lot partiel.
#[inline(never)]
pub fn faces(
    mut src: &[u8],
    vertices: usize,
    mut visit: impl FnMut(&[u8]),
) -> Result<usize, Fault> {
    let mut count = 0;
    while !src.is_empty() {
        let op = *src.get(1).ok_or(Fault::Truncated)? & 31;
        let mut ids = [0u8; 128];
        let (n, len) = match op {
            3 | 4 | 7 | 8 => {
                let n = if op == 3 || op == 7 { 3 } else { 4 };
                ids[..n].copy_from_slice(src.get(2..2 + n).ok_or(Fault::Truncated)?);
                (n, n * 2)
            }
            5 => {
                let bytes = *src.get(2).ok_or(Fault::Truncated)? as usize;
                if bytes < 8 || bytes & 1 != 0 {
                    return Err(Fault::Polygon);
                }
                let steps = src.get(4..4 + bytes).ok_or(Fault::Truncated)?;
                if steps[0] != 4 || steps[bytes - 2..] != [0, 0] {
                    return Err(Fault::Polygon);
                }
                let n = bytes / 2 - 1;
                for i in 0..n {
                    if i >= 2 && steps[i * 2] != 6 {
                        return Err(Fault::Polygon);
                    }
                    ids[i] = steps[i * 2 + 1];
                }
                (n, 4 + bytes)
            }
            _ => return Err(Fault::Opcode(op)),
        };
        if ids[..n].iter().any(|&v| v as usize / 2 >= vertices) {
            return Err(Fault::Vertex);
        }
        visit(&ids[..n]);
        count += 1;
        if op == 7 || op == 8 {
            ids[..n].reverse();
            for v in &mut ids[..n] {
                *v ^= 1;
            }
            visit(&ids[..n]);
            count += 1;
        }
        src = &src[len..];
    }
    Ok(count)
}
/// Une instruction tient dans un mot. Octet haut = opération, octet bas = opérande.
/// 0 termine, 1 saute la commande suivante si loin (seuil ×2), 2 arme un effet,
/// 3 le retire, 4 ajoute une rotation, 5 sélectionne la silhouette au-delà du seuil ×2.
/// Le budget est de 16 mots lus. Aucun saut en arrière.
#[inline(always)]
pub fn run(code: &[u16], distance: i32, angle: i32) -> Result<(i32, i32, i32), Fault> {
    let mut pc = 0;
    let mut fx = 0;
    let mut yaw = angle;
    let mut lod = 0;
    for _ in 0..16 {
        let w = *code.get(pc).ok_or(Fault::NoEnd)?;
        pc += 1;
        let arg = (w & 255) as i32;
        match w >> 8 {
            0 => return Ok((yaw & 127, lod, fx)),
            1 => {
                if distance > arg * 2 {
                    pc += 1
                }
            }
            2 => fx |= arg,
            3 => fx &= !arg,
            4 => yaw = yaw.wrapping_add(arg),
            5 => {
                if distance > arg * 2 {
                    lod = 1
                }
            }
            op => return Err(Fault::Opcode(op as u8)),
        }
    }
    Err(Fault::Budget)
}
/// Programme de la visionneuse. Proche, deux feux et échappement.
/// À plus de 300 unités, projection d'une silhouette simplifiée.
pub const SHIP: [u16; 6] = [0x0596, 0x0196, 0x0201, 0x0164, 0x0202, 0];
/// Index de la première tuile. En vue lointaine huit caps par modèle.
/// En vue proche, 128 caps normaux ou 32 pour l'assiette alternative.
#[inline(never)]
pub fn tile(id: i32, angle: i32, far: i32, bank: i32) -> i32 {
    let m = bound(id, 0, 4);
    let a = angle & 127;
    if far != 0 {
        return 58880 + mul((m << 3) + (a >> 4), 48);
    }
    if bank != 0 {
        return 51200 + mul((m << 5) + (a >> 2), 48);
    }
    crate::flight::bank_tile(2048, m, a)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mirror() {
        let mut f = std::vec::Vec::new();
        assert_eq!(
            faces(&[0, 7, 0, 2, 4, 0], 3, |p| f.extend_from_slice(p)),
            Ok(2)
        );
        assert_eq!(f, [0, 2, 4, 5, 3, 1])
    }
    #[test]
    fn bounds() {
        assert_eq!(faces(&[0, 5, 255], 10, |_| {}), Err(Fault::Polygon));
        assert_eq!(faces(&[0, 3, 0, 2, 4, 0], 2, |_| {}), Err(Fault::Vertex));
        assert_eq!(faces(&[0], 0, |_| {}), Err(Fault::Truncated));
        assert_eq!(faces(&[0, 23], 0, |_| {}), Err(Fault::Opcode(23)))
    }
    #[test]
    fn vm() {
        assert_eq!(run(&SHIP, 200, 129), Ok((1, 0, 3)));
        assert_eq!(run(&SHIP, 301, 127), Ok((127, 1, 0)));
        assert_eq!(run(&[0x0203, 0x0301, 0x0402, 0], 300, 127), Ok((1, 0, 2)));
        assert_eq!(run(&[0x0201; 16], 0, 0), Err(Fault::Budget));
        assert_eq!(run(&[], 0, 0), Err(Fault::NoEnd))
    }
    #[test]
    fn ranges() {
        assert_eq!(tile(4, 127, 0, 1) + 48, 58880);
        assert_eq!(tile(4, 127, 1, 0) + 48, 60800);
    }
}

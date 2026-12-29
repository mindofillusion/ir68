//! Primitives observées dans les lots de Frontier 1.00r1.
//!
//! Séparer les décisions de profondeur de celles qui utilisent une normale.
//! Les coordonnées sont les unités internes du modèle. La profondeur est Z
//! dans le repère caméra et n'est pas une distance euclidienne.
//!
//! ```
//! use ir68_3d::visibility::{Depth,Step};
//! let g=Depth::decode(0x000b,1170,0,[0,0]).unwrap();
//! assert_eq!(g.step(1170),Step::Next);
//! assert_eq!(g.step(1171),Step::End);
//! ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Next,
    /// Nombre signé d'octets depuis la fin de l'opérande.
    Skip(i16),
    /// Sortir du niveau courant de l'interpréteur.
    End,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Other,
    Normal,
    Shift,
    Overflow,
    Index,
    Source,
}

/// Condition de profondeur spécialisée pour des exposants fixes.
/// Recompiler si l'exposant du modèle ou le réglage de détail change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Depth {
    limit: i32,
    inverse: bool,
    delta: i16,
}
impl Depth {
    /// Le bit faible choisit le mot de réglage et reste dans la mantisse.
    /// Un opérande négatif est une référence de normale. Garder alors
    /// l'interpréteur général. Même précaution en cas de débordement ASL.
    #[inline(always)]
    pub fn decode(op: u16, arg: u16, scale: i16, detail: [i16; 2]) -> Result<Self, Error> {
        let kind = op & 31;
        if kind != 11 && kind != 12 {
            return Err(Error::Other);
        }
        if arg >= 0x8000 {
            return Err(Error::Normal);
        }
        let shift = scale as i32 + detail[(arg & 1) as usize] as i32;
        if !(0..=30).contains(&shift) {
            return Err(Error::Shift);
        }
        if (arg as i32) > (i32::MAX >> shift) {
            return Err(Error::Overflow);
        }
        Ok(Self {
            limit: (arg as i32) << shift,
            inverse: kind == 12,
            delta: ((op as i16) >> 4) & !1,
        })
    }
    #[inline(always)]
    pub fn step(&self, z: i32) -> Step {
        if (z > self.limit) == self.inverse {
            Step::Next
        } else if self.delta == 0 {
            Step::End
        } else {
            Step::Skip(self.delta)
        }
    }
    /// Bloc 68000 pour un site de commande connu à la compilation.
    /// A5 pointe sur l'opérande. A6 est la base de l'objet, Z à -8(A6).
    /// Deux retours longs sur pile. Le second permet la sortie du niveau.
    /// CCR et registres de travail D0/D1/D7 ne font pas partie du contrat.
    /// Le bloc possède son propre RTS. Le branchement vers le site et le
    /// choix de la spécialisation sont à la charge de l'appelant.
    pub fn emit(&self, out: &mut [u16; 9]) -> usize {
        let end = self.delta == 0;
        out[0] = 0x548d; // addq.l #2,a5
        out[1] = 0x0cae; // cmpi.l #limite,-8(a6)
        out[2] = (self.limit >> 16) as u16;
        out[3] = self.limit as u16;
        out[4] = 0xfff8;
        out[5] = (if self.inverse { 0x6e00 } else { 0x6f00 }) + if end { 2 } else { 4 };
        if end {
            out[6] = 0x588f;
            out[7] = 0x4e75;
            8
        } else {
            out[6] = 0xdafc;
            out[7] = self.delta as u16;
            out[8] = 0x4e75;
            9
        }
    }
}
/// Décrit le test de face avant éclairage. La normale est codée sur trois
/// octets signés. Le premier octet de la fiche désigne le sommet d'appui.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plane {
    pub anchor: [i16; 3],
    pub normal: [i16; 3],
}
impl Plane {
    /// Les deux premières entrées sont initialisées par le moteur.
    /// Les normales suivantes sont rangées par paires symétriques.
    #[inline(always)]
    pub fn read(id: u8, normals: &[[u8; 4]], vertices: &[[u8; 4]]) -> Result<Self, Error> {
        if id < 2 {
            return Err(Error::Index);
        }
        let n = normals.get((id as usize >> 1) - 1).ok_or(Error::Index)?;
        let v = vertices.get((n[0] >> 1) as usize).ok_or(Error::Index)?;
        if v[0] != 1 {
            return Err(Error::Source);
        }
        let mut a = [v[1] as i8, v[2] as i8, v[3] as i8];
        if (id ^ n[0]) & 1 != 0 {
            a[0] = a[0].wrapping_neg();
        }
        let mut q = [(n[1] as i16) << 8, (n[2] as i16) << 8, (n[3] as i16) << 8];
        if id & 1 != 0 {
            q[0] = q[0].wrapping_neg();
        }
        Ok(Self {
            anchor: [a[0] as i16, a[1] as i16, a[2] as i16],
            normal: q,
        })
    }
    /// Le 68000 écarte aussi le produit scalaire nul. Le décalage accepté
    /// couvre les positions courantes sur mots signés de 16 bits.
    #[inline(always)]
    pub fn visible(&self, eye: [i16; 3], shift: i16) -> Result<bool, Error> {
        if !(-15..=15).contains(&shift) {
            return Err(Error::Shift);
        }
        let mut sum = 0i32;
        for i in 0..3 {
            let v = self.anchor[i];
            let t = if shift >= 0 {
                v << shift
            } else {
                v >> (-shift)
            };
            sum = sum.wrapping_add(crate::p(t.wrapping_sub(eye[i]), self.normal[i]));
        }
        Ok(sum < 0)
    }
}
// Le contrat de ir68_mul16 porte sur les mots bas. L'extension par zéro
// évite que LLVM 19 demande une instruction EXT sur un registre d'adresse.
#[inline(always)]
pub(crate) fn product(a: i16, b: i16) -> i32 {
    #[cfg(target_arch = "m68k")]
    unsafe {
        extern "C" {
            fn ir68_mul16(a: i32, b: i32) -> i32;
        }
        ir68_mul16(a as u16 as i32, b as u16 as i32)
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        (a as i32) * (b as i32)
    }
}
/// Paire miroir en Q15, coordonnées de type 1, exposant nul. Une seule
/// rotation donne deux positions. La troncature précède la soustraction
/// du double de la contribution X, ce qui compte pour les valeurs négatives.
#[inline(always)]
pub fn pair(p: [i8; 3], matrix: [[i16; 3]; 3]) -> [[i16; 3]; 2] {
    let mut result = [[0; 3]; 2];
    let x = (p[0] as i16) << 8;
    let y = (p[1] as i16) << 8;
    // Cette barrière empêche aussi une instruction AND.L immédiate vers A2.
    let z = core::hint::black_box((p[2] as i16) << 8);
    // LLVM 19 m68k perd l'index d'une matrice locale adressée depuis SP.
    // Les trois axes explicites évitent aussi le compteur et la branche.
    macro_rules! axis {
        ($j:literal) => {{
            let dx = product(matrix[0][$j], x);
            let full = dx
                .wrapping_add(product(matrix[1][$j], y))
                .wrapping_add(product(matrix[2][$j], z));
            result[0][$j] = (full >> 23) as i16;
            result[1][$j] = result[0][$j].wrapping_sub(2 * ((dx >> 23) as i16));
        }};
    }
    axis!(0);
    axis!(1);
    axis!(2);
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounds() {
        assert_eq!(Depth::decode(11, 0x8002, 0, [0, 0]), Err(Error::Normal));
        assert_eq!(Depth::decode(11, 2, 30, [0, 0]), Err(Error::Overflow));
        assert_eq!(Depth::decode(11, 2, -1, [0, 0]), Err(Error::Shift));
        assert_eq!(
            Depth::decode(0xffec, 3, 1, [3, 0]).unwrap().step(6),
            Step::Skip(-2)
        );
        assert_eq!(Depth::decode(12, 1, 1, [0, 0]).unwrap().step(-1), Step::End);
    }
    #[test]
    fn exact() {
        let m = [[32767, 0, 0], [0, 32767, 0], [0, 0, 32767]];
        assert_eq!(pair([1, -1, 3], m), [[0, -1, 2], [0, -1, 2]]);
        assert_eq!(pair([-1, 1, 3], m), [[-1, 0, 2], [1, 0, 2]]);
        assert_eq!(
            Plane {
                normal: [1, 0, 0],
                anchor: [0; 3]
            }
            .visible([0; 3], 0),
            Ok(false)
        );
        assert_eq!(Plane::read(1, &[], &[]), Err(Error::Index));
    }
}

/// Six mots directement chargeables par MOVEM.W pour le test de face.
/// On conserve les composantes signées afin de garder la soustraction
/// modulo 2^16 avant les produits et de réutiliser la normale pour la lumière.
impl Plane {
    pub fn prepared(self) -> [i16; 6] {
        let [nx, ny, nz] = self.normal;
        let [x, y, z] = self.anchor;
        [nx, ny, nz, x, y, z]
    }
}


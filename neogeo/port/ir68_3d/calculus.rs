//! Interpréteur des expressions arithmétiques au début des modèles de séquence.
//! Champs de CALC_A et CALC_B de Frontier. Le code hôte vérifie toutes les valeurs
//! du compteur avant de spécialiser une expression pour le 68000.
#[derive(Debug, PartialEq, Eq)]
pub enum Problem {
    Short,
    Unknown(u16),
    Variable,
    Uninitialized,
    NonLinear,
}
/// Lit un préfixe de calcul de huit opérations au maximum. S'arrête avant
/// la première commande graphique. Seule la variable d'entité 0 est fournie.
pub fn calculate(block: &[u8], tick: u16) -> Result<(u16, usize), Problem> {
    calculate_for(block,tick,6)
}
/// Demander explicitement un registre de sortie du préfixe. Cette lecture
/// ne préjuge pas de la manière dont le dessin utilise la valeur obtenue.
pub fn calculate_for(mut block:&[u8],tick:u16,output:usize)->Result<(u16,usize),Problem>{
    if output>=8{return Err(Problem::Variable)}
    let mut regs = [None; 8];
    for n in 0..=8 {
        let head = block.get(..2).ok_or(Problem::Short)?;
        let op = u16::from_be_bytes([head[0], head[1]]);
        if !matches!(op & 31, 13 | 29) {
            return Ok((regs[output].ok_or(Problem::Uninitialized)?, n));
        }
        if n == 8 {
            return Err(Problem::Unknown(op));
        }
        let get = |v: u8| -> Result<u16, Problem> {
            let id = v & 63;
            match v >> 6 {
                0 => Ok(id as u16),
                1 => Ok((id as u16) << 10),
                2 if id == 0 => Ok(tick),
                3 if id < 8 => regs[id as usize].ok_or(Problem::Uninitialized),
                _ => Err(Problem::Variable),
            }
        };
        let args = block.get(2..4).ok_or(Problem::Short)?;
        let (a, b) = (get(args[1])?, get(args[0])?);
        regs[((op >> 8) & 7) as usize] = Some(match (op >> 4) & 15 {
            0 => a.wrapping_add(b),
            1 => a.wrapping_sub(b),
            2 | 8 => a.wrapping_mul(b),
            5 if b < 16 => a << b,
            15 => a & b,
            _ => return Err(Problem::Unknown(op)),
        });
        block = &block[4..];
    }
    Err(Problem::Short)
}
/// Déduit le coefficient d'une expression linéaire modulo 65536. Rejette
/// toute différence sur le domaine de jeu 0..=1023. Le résultat est une
/// avance de phase en tours/65536 par pas de scénario.
pub fn compile(block: &[u8], speed: u16) -> Result<(u16, usize), Problem> {
    compile_for(block,speed,6)
}
/// Vérifier le registre demandé sur les 1 024 phases avant spécialisation.
/// Un coefficient linéaire ne garantit pas la couverture du modèle entier.
///
/// ```
/// use ir68_3d::calculus::{compile_for,Problem};
/// let expr=[0xc2,13,0,128,0,0];
/// assert_eq!(compile_for(&expr,1,2),Ok((1,1)));
/// assert_eq!(compile_for(&expr,1,8),Err(Problem::Variable));
/// ```
pub fn compile_for(block:&[u8],speed:u16,output:usize)->Result<(u16,usize),Problem>{
    let (rate,count)=calculate_for(block,speed,output)?;
    for i in 0..=1023u16 {
        if calculate_for(block,i.wrapping_mul(speed),output)?.0 != i.wrapping_mul(rate) {
            return Err(Problem::NonLinear);
        }
    }
    Ok((rate, count))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects() {
        assert_eq!(calculate(&[0xc2, 0x5d], 1), Err(Problem::Short));
        assert_eq!(
            calculate(&[0xc6, 13, 0, 0xc3], 1),
            Err(Problem::Uninitialized)
        );
        assert_eq!(calculate(&[0xc6, 13, 0, 0x82], 1), Err(Problem::Variable));
        assert_eq!(
            compile(&[0xc6, 13, 1, 128, 0, 0], 1),
            Err(Problem::NonLinear)
        );
    }
    #[test]
    fn modular() {
        assert_eq!(
            compile(&[0xc2, 0x5d, 8, 128, 0xc6, 13, 0x40, 0xc2, 0x80, 25], 2),
            Ok((512, 2))
        );
    }
}

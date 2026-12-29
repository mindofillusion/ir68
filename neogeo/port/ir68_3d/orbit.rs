//! Circuits orbitaux précalculés et lecture à pas fixe pour le moteur 68000.
//! Une révolution correspond à 65536 unités. Les tables contiennent 256 points.
use crate::flight::mul;
#[inline(always)]
pub fn phase(epoch: i32, rate: i32, initial: i32) -> usize {
    (((mul(epoch, rate) + initial) >> 8) & 255) as usize
}
/// # Safety
/// Fournir une table de 256 couples de mots Y/X déjà encodés pour SCB3 et SCB4.
#[inline(always)]
pub unsafe fn fetch(table: *const u16, p: usize) -> (u16, u16) {
    let t = table.add((p & 255) << 1);
    (
        core::ptr::read_volatile(t),
        core::ptr::read_volatile(t.add(1)),
    )
}
/// Demi-grand axe écran, fraction d’excentricité, inclinaison en radians et angle moyen.
/// La mise à l'échelle et la projection de la caméra relèvent de l'appelant.
#[cfg(not(target_arch = "m68k"))]
pub fn ellipse(a: f64, e: f64, inc: f64, m: f64) -> (f64, f64, f64) {
    let mut u = m;
    for _ in 0..10 {
        u -= (u - e * u.sin() - m) / (1.0 - e * u.cos());
    }
    let y = a * (1.0 - e * e).sqrt() * u.sin();
    (a * (u.cos() - e), y * inc.cos(), y * inc.sin())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn period() {
        for t in -500..500 {
            assert_eq!(phase(t, 256, 300), phase(t + 256, 256, 300));
        }
    }
    #[test]
    fn retrograde() {
        assert_eq!(phase(1, -256, 0), 255);
        assert_eq!(phase(32768, 2, 0), 0);
    }
    #[test]
    fn apsides() {
        let p = ellipse(80., 0.25, 0., 0.);
        let q = ellipse(80., 0.25, 0., core::f64::consts::PI);
        assert_eq!((p.0, q.0), (60., -100.));
        assert!(q.1.abs() < 0.0001);
    }
    #[test]
    fn tilted() {
        let p = ellipse(
            70.,
            0.,
            core::f64::consts::FRAC_PI_2,
            core::f64::consts::FRAC_PI_2,
        );
        assert!(p.1.abs() < 1e-8 && (p.2 - 70.).abs() < 1e-8);
    }
}

/// Déplie une position écran compacte en registres SCB3 et SCB4.
/// Y est dans la moitié haute du compteur, hauteur 1. X vaut 24 à 279.
#[inline(always)]
pub fn unpack_xy(v: u16) -> (u16, u16) {
    (0x8001 | ((v >> 8) << 7), ((v & 255) + 24) << 7)
}

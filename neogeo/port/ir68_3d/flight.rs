//! Simulation à pas fixe pour le 68000. Coordonnées écran Q4 et distances Q5.
//! Configuration de la caméra et du mouvement indépendante des données du jeu.
include!("tables.rs");
#[inline(always)]
pub fn sn(i: i32) -> i32 {
    SIN[(i & 255) as usize] as i32
}
#[inline(always)]
pub fn mul(x: i32, y: i32) -> i32 {
    crate::p(x as i16, y as i16)
}
#[inline(always)]
pub fn bound(v: i32, a: i32, b: i32) -> i32 {
    #[cfg(target_arch = "m68k")]
    unsafe {
        extern "C" {
            fn ir68_bound3d(v: i32, a: i32, b: i32) -> i32;
        }
        ir68_bound3d(v, a, b)
    }
    #[cfg(not(target_arch = "m68k"))]
    {
        v.clamp(a, b)
    }
}
#[inline(always)]
pub fn reciprocal(z: i32) -> i32 {
    INV[(z & 511) as usize] as i32
}
#[inline(always)]
pub fn steer(speed: i32, axis: i32, limit: i32) -> i32 {
    let next = bound(speed + axis * 3, -limit, limit);
    if axis == 0 {
        mul(next, 7) / 8
    } else {
        next
    }
}
#[inline(always)]
pub fn track(origin: i32, offset: i32, slew: i32) -> i32 {
    origin + bound((-offset << 4) - origin, -slew, slew)
}
#[inline(always)]
pub fn advance(range: i32, velocity: i32, near: i32, far: i32) -> (i32, i32) {
    let r = bound(range - velocity, near, far);
    (r, if r == near || r == far { 0 } else { velocity })
}
#[inline(always)]
pub fn rotate_y(a: i32, point: crate::V) -> crate::V {
    let c = mul(sn(a + 64), 127) as i16;
    let s = mul(sn(a), 127) as i16;
    crate::high(crate::rows([[c, 0, s], [0, 32767, 0], [-s, 0, c]], point))
}
#[inline(always)]
pub fn projected_size(inv: i32, scale: i32, lo: i32, hi: i32) -> i32 {
    bound((mul(inv, scale) + 512) >> 10, lo, hi)
}
#[inline(always)]
pub fn project_axis(q: i32, inv: i32) -> i32 {
    mul(q, inv) >> 9
}
#[inline(always)]
pub fn bank_tile(first: i32, model: i32, angle: i32) -> i32 {
    first + mul((model << 7) + (angle & 127), 48)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn projection() {
        for z in 128..449 {
            assert_eq!(reciprocal(z), 65536 / z);
            assert!((4..=16).contains(&projected_size(reciprocal(z), 31, 4, 16)));
        }
    }
    #[test]
    fn damping() {
        assert_eq!(steer(-8, 0, 40), -7);
        assert_eq!(steer(39, 1, 40), 40);
        assert_eq!(steer(0, -1, 40), -3);
    }
    #[test]
    fn follow() {
        let mut x = 0;
        for _ in 0..50 {
            x = track(x, 54, 38);
        }
        assert_eq!(x, -864);
    }
    #[test]
    fn approach() {
        assert_eq!(advance(100, 4, 64, 200), (96, 4));
        assert_eq!(advance(66, 4, 64, 200), (64, 0));
        assert_eq!(advance(200, -1, 64, 200), (200, 0));
    }
    #[test]
    fn rotation() {
        let p = rotate_y(64, [100, 0, 0]);
        assert_eq!(p, [0, 0, -100]);
    }
    #[test]
    fn tiles() {
        assert_eq!(bank_tile(2048, 4, 127) + 48, 32768);
        assert_eq!(bank_tile(2048, 0, 128), 2048);
    }
}
/// Vitesse cible arrondie, amplitude normalisée entre 0 et 256.
#[inline(always)]
pub fn speed_limit(amplitude: i32, limit: i32) -> i32 {
    (mul(amplitude, limit) + 128) >> 8
}
/// L'axe donne le signe, l'amplitude fixe le plafond de vitesse.
/// Lors d'un retour partiel du manche, limiter aussi la décélération.
#[inline(always)]
pub fn variable_steer(speed: i32, axis: i32, limit: i32, amplitude: i32) -> i32 {
    if axis == 0 || amplitude >= 256 {
        return steer(speed, axis, limit);
    }
    let goal = speed_limit(amplitude, limit);
    let signed = if axis < 0 { -goal } else { goal };
    speed + bound(signed - speed, -3, 3)
}
#[cfg(test)]
mod analog_tests {
    use super::*;
    #[test]
    fn yaw() {
        for s in -48..=48 {
            for a in -1..=1 {
                assert_eq!(variable_steer(s, a, 48, 256), steer(s, a, 48));
            }
            for q in 0..=256 {
                let t = variable_steer(s, 1, 48, q);
                assert!((t - s).abs() <= 3);
                assert_eq!(-t, variable_steer(-s, -1, 48, q));
            }
        }
        assert_eq!(variable_steer(30, 1, 48, 128), 27);
        assert_eq!(variable_steer(24, 1, 48, 128), 24);
    }
}

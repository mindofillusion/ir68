//! Sélection de douze points en espace caméra, sans projection des autres.
use super::rank::{retain, Ranked};
use ir68_3d::fixed::mul_shift;

/// Entrées Q8 relatives à la caméra, cosinus et sinus Q12.
/// Produit le préfixe trié de `out`. Lire `xs` uniquement aux indices retenus.
/// Les égalités conservent l'ordre d'arrivée. Compte saturé à 134.
#[no_mangle]
#[inline(never)]
pub extern "C" fn ir68_fps_nearest(
    input: &[[i16; 2]; 134],
    out: &mut [Ranked; 12],
    xs: &mut [i32; 134],
    count: u16,
    cos: i16,
    sin: i16,
) -> u16 {
    let mut n = 0;
    for i in 0..(count as usize).min(input.len()) {
        let [dx, dy] = input[i];
        let depth = mul_shift::<12>(dx, cos).wrapping_add(mul_shift::<12>(dy, sin));
        if depth <= 40 || (n == 12 && depth as u16 >= out[11].depth()) {
            continue;
        }
        let side = mul_shift::<12>(dx, sin).wrapping_sub(mul_shift::<12>(dy, cos));
        let x = side as i32 * 208;
        if ((x >> 7) as i16).wrapping_abs() < depth.wrapping_add(96)
            && retain(out, &mut n, depth as u16, i as u16)
        {
            xs[i] = x;
        }
    }
    n as u16
}

#[cfg(test)]
mod tests {
    use super::super::basis;
    use super::*;
    #[test]
    fn same_as_scalar() {
        let mut points = [[0i16; 2]; 134];
        for (i, p) in points.iter_mut().enumerate() {
            *p = [
                (i * 197 % 16384) as i16 - 7000,
                (i * 977 % 16384) as i16 - 8000,
            ];
        }
        points[..16].fill([320, -1]);
        for (c, s) in [
            (4096, 0),
            (-2896, 2896),
            (0, -4096),
            (4095, -3),
            (-4052, 601),
        ] {
            for count in [0, 1, 11, 12, 13, 16, 128, 134, 65535] {
                let mut slots = [Ranked::default(); 12];
                let mut xs = [-1; 134];
                let n = ir68_fps_nearest(&points, &mut slots, &mut xs, count, c, s) as usize;
                let mut expected = [(i16::MAX, 0usize, 0i32); 134];
                let mut len = 0;
                for (i, &[dx, dy]) in points.iter().take(count as usize).enumerate() {
                    let v = basis::rotate(dx, dy, c, s);
                    let x = v.projection()[0];
                    if v.depth > 40 && ((x >> 7) as i16).wrapping_abs() < v.depth.wrapping_add(96) {
                        expected[len] = (v.depth, i, x);
                        len += 1;
                    }
                }
                expected[..len].sort_unstable();
                assert_eq!(n, len.min(12));
                for j in 0..n {
                    let i = slots[j].id() as usize;
                    assert_eq!((slots[j].depth() as i16, i, xs[i]), expected[j]);
                }
            }
        }
    }
}

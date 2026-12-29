#![cfg_attr(not(test), no_std)]

//! Progression par distance parcourue et pilotage sous-angulaire du tube.
//! Aucun rapport avec la fréquence de présentation. Un tour de piste
//! correspond à 2^18 unités de 1/64 m. Poses de -64 à 64 par quart de pas.

#[inline(always)]
const fn scaled(distance: u32, count: u16) -> u32 {
    (distance & 0x3ffff) * count as u32
}

/// Répartit N vues uniformément sur 4096 m, sans division sur 68000.
#[inline(always)]
pub const fn phase<const N: u16>(distance: u32) -> u16 {
    const {
        assert!(N > 0 && N <= 16384);
    }
    (scaled(distance, N) >> 18) as u16
}

/// Position en nombre de vues avec huit bits de fraction, sur le même
/// tour que [phase]. Les bits 8 et suivants donnent l'indice de la vue.
/// L'octet bas est directement utilisable comme poids dans [between].
///
/// ```
/// use ir68_motion::{phase, phase_q8};
/// let d = 32_768;
/// let pos = phase_q8::<13>(d);
/// assert_eq!((pos >> 8) as u16, phase::<13>(d));
/// assert_eq!(pos & 255, 160);
/// ```
#[inline(always)]
pub const fn phase_q8<const N: u16>(distance: u32) -> u32 {
    const { assert!(N > 0 && N <= 16384); }
    scaled(distance, N) >> 10
}

/// Interpole entre deux clés signées. Le poids est plafonné à 256.
/// Un poids de 0 donne `lo`, 256 donne `hi`. À égale distance de deux
/// entiers, l'arrondi choisit le plus grand, même pour les valeurs négatives.
/// La différence est calculée sur 32 bits pour accepter les deux extrêmes.
#[inline(always)]
pub const fn between(lo: i16, hi: i16, f: u16) -> i16 {
    let t = if f < 256 { f as i32 } else { 256 };
    (lo as i32 + (((hi as i32 - lo as i32) * t + 128) >> 8)) as i16
}

/// Échantillonne une piste de 1 à 16 384 clés espacées uniformément.
/// La dernière clé rejoint la première. Conserver une seule copie de la
/// première clé et passer la distance brute en unités de 1/64 mètre.
/// La fraction est tronquée à huit bits avant l'arrondi de [between].
///
/// ```
/// use ir68_motion::sample;
/// let height = [-80, 80];
/// assert_eq!(sample(&height, 0), -80);
/// assert_eq!(sample(&height, 65_536), 0);
/// assert_eq!(sample(&height, 131_072), 80);
/// assert_eq!(sample(&height, 196_608), 0);
/// assert_eq!(sample(&height, 262_144), -80);
/// ```
#[inline(always)]
pub const fn sample<const N: usize>(keys: &[i16; N], distance: u32) -> i16 {
    const { assert!(N > 0 && N <= 16384); }
    let pos = scaled(distance, N as u16) >> 10;
    let i = (pos >> 8) as usize;
    let next = if i + 1 == N { 0 } else { i + 1 };
    between(keys[i], keys[next], (pos & 255) as u16)
}

/// Pose de coque [X, Y, variation Y pour l'ouverture, roulis] et hauteur de piste.
/// Le résultat reprend les coordonnées Q9 du moteur 3D. Le second élément
/// est un numéro de dessin dans la série de 129 orientations.
#[inline(always)]
pub fn steer(data: &[[i16; 4]; 129], input: i16, opening: i16) -> ([i32; 3], u16) {
    let idx = (input.clamp(-64, 64) + 64) as usize;
    let [x, y, dy, roll] = data[idx];
    let f = opening.clamp(0, 16);
    let r = (roll * (16 - f) + 8) >> 4;
    (
        [x as i32, y as i32 + ((dy as i32 * f as i32) >> 4), 96 << 9],
        (r + 64) as u16,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn phase_cycle() {
        for d in 0..262144 {
            let s = phase::<832>(d);
            assert_eq!(s, phase::<832>(d + 262144));
            assert!(s < 832);
            if d > 0 {
                assert!((0..=1).contains(&(s - phase::<832>(d - 1))));
            }
        }
        assert_eq!(phase::<832>(u32::MAX), 831);
    }
    #[test]
    fn pipeline() {
        for v in [314, 321] {
            let mut num = 0;
            for i in 1..8193 {
                if phase::<832>(i * v) != phase::<832>((i - 1) * v) {
                    num += 1;
                }
            }
            assert!(num > 8150);
        }
    }
    #[test]
    fn lerp() {
        assert_eq!(between(-32768, 32767, 256), 32767);
        assert_eq!(between(-48, 16, 128), -16);
        assert_eq!(between(16, -48, 128), -16);
    }
    #[test]
    fn fractions_on_a_lap() {
        for d in 0..262144 {
            let p = phase_q8::<832>(d);
            assert_eq!(p >> 8, phase::<832>(d) as u32);
            assert_eq!(p, phase_q8::<832>(d + 262144));
            assert_eq!(p as u64, d as u64 * 832 * 256 / 262144);
        }
        assert_eq!(phase_q8::<16384>(u32::MAX), 4194288);
        assert_eq!(phase::<16384>(u32::MAX), 16383);
    }

    #[test]
    fn signed_endpoints_and_rounding() {
        for a in [i16::MIN, -1, 0, 1, i16::MAX] {
            for b in [i16::MIN, -1, 0, 1, i16::MAX] {
                for f in (0u16..=257).chain([u16::MAX]) {
                    let t = f.min(256) as i64;
                    let exact = a as i64 * (256-t) + b as i64 * t;
                    assert_eq!(between(a, b, f) as i64, (exact+128).div_euclid(256));
                }
            }
        }
        assert_eq!(between(-1, 0, 128), 0);
        assert_eq!(between(0, -1, 128), 0);
    }

    #[test]
    fn looping_profile() {
        const KEYS: [i16; 3] = [-32768, 0, 32767];
        const START: i16 = sample(&KEYS, 0);
        assert_eq!(START, i16::MIN);
        for d in 0..262144 {
            let p = d as usize * 3 * 256 / 262144;
            let (i, t) = (p/256, (p%256) as i32);
            let sum = KEYS[i] as i32 * (256-t) + KEYS[(i+1)%3] as i32 * t;
            assert_eq!(sample(&KEYS, d) as i32, (sum+128).div_euclid(256));
            assert_eq!(sample(&[-9], d), -9);
        }
        assert_eq!(sample(&KEYS, u32::MAX), sample(&KEYS, 262143));
    }

    #[test]
    fn steering() {
        let a = core::array::from_fn(|i| [i as i16, 120, -32, i as i16 - 64]);
        assert_eq!(steer(&a, -64, 0), ([0, 120, 49152], 0));
        assert_eq!(steer(&a, 64, 16), ([128, 88, 49152], 64));
    }
}

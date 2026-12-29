#![no_std]
//! Conduite, profils de courbe et classement. Indépendant du pilote vidéo.
#[derive(Clone, Copy, Debug)]
pub struct Driver {
    pub notice: u16,
    pub commit: u16,
    pub clearance: i16,
    pub dodge: i16,
    pub stride: i16,
    pub interval: u16,
}
#[repr(C)]
#[derive(Default, Debug, Clone, Copy)]
pub struct Rival {
    pub tag: u16,
    pub lane: i16,
    pub goal: i16,
    pub cooldown: u16,
}
impl Driver {
    pub const fn valid(self) -> bool {
        self.notice > self.commit
            && self.clearance > 0
            && self.clearance <= 64
            && self.dodge >= 0
            && self.dodge <= 64
            && self.stride >= 1
            && self.stride <= 8
            && self.interval > 0
    }
    /// Un appel par tick et par concurrent. Les identifiants sont non nuls.
    /// Le choix du côté n'est pris qu'une fois pour éviter les oscillations.
    #[inline(always)]
    pub fn step(&self, r: &mut Rival, tag: u16, path: i16, player: i16, z: u16) -> i16 {
        if r.tag != tag {
            r.tag = tag;
            r.lane = path;
            r.goal = path;
            r.cooldown = 0;
        }
        if z > self.commit && z <= self.notice {
            if r.goal == path && (path - player).abs() < self.clearance {
                let left = path < player || (path == player && tag & 1 == 0);
                let mut dir = if left { -self.dodge } else { self.dodge };
                if (path + dir).abs() > 60 {
                    dir = -dir;
                }
                r.goal = (path + dir).clamp(-64, 64);
            }
            if r.cooldown == 0 {
                let d = (r.goal - r.lane).max(-self.stride).min(self.stride);
                r.lane += d;
                r.cooldown = self.interval - 1;
            } else {
                r.cooldown -= 1;
            }
        }
        r.lane
    }
}
/// Poids cubique en Q10, borné à 1024 et arrondi au plus proche.
/// Un poids de 512 reste au milieu et la pente s'annule aux deux bouts.
///
/// ```
/// use ir68_race::ease_q10;
/// assert_eq!([0, 256, 512, 768, 1024].map(ease_q10), [0, 160, 512, 864, 1024]);
/// ```
#[inline(always)]
pub const fn ease_q10(fraction: u16) -> u16 {
    if fraction >= 1024 {
        return 1024;
    }
    cubic(fraction as u32)
}

#[inline(always)]
const fn cubic(t: u32) -> u16 {
    // Sur cet intervalle le produit croît jusqu'à 2^30 au plus.
    ((t * t * (3072 - 2 * t) + 524288) >> 20) as u16
}

/// Interpole les deux coordonnées de clés régulièrement espacées sur un
/// parcours ouvert. Les extrémités à 0 et à `length` sont incluses. Le
/// poids entre deux clés est calculé avec la courbe de [ease_q10].
///
/// # Panics
///
/// La longueur doit être positive, `at` ne doit pas dépasser `length`
/// et il faut au moins deux clés.
///
/// ```
/// use ir68_race::bend;
/// let keys = [[-32, 24], [32, -40], [16, 8]];
/// assert_eq!(bend(&keys, 25, 100), [0, -8]);
/// assert_eq!(bend(&keys, 100, 100), [16, 8]);
/// ```
pub fn bend(keys: &[[i16; 2]], at: u16, length: u16) -> [i16; 2] {
    assert!(length > 0 && at <= length && keys.len() >= 2);
    let count = keys.len() - 1;
    if at == length {
        return keys[count];
    }
    let len = length as usize;
    let at = at as usize;
    // Pour une grande table, diviser d'abord le nombre de tronçons.
    // at < len garantit que la partie entière reste inférieure à count.
    let (base, u) = if count <= u16::MAX as usize {
        (0, at * count)
    } else {
        (at * (count / len), at * (count % len))
    };
    let j = base + u / len;
    let t = ((u % len) * 1024 / len) as u16;
    let w = i32::from(cubic(t as u32));
    // Deux composantes explicites évitent la boucle de from_fn dont la
    // branche de retour lit des indicateurs écrasés par LLVM 19 sur 68000.
    let [x, y] = keys[j];
    let [nx, ny] = keys[j + 1];
    let mix = |a: i16, b: i16| {
        ((i32::from(a) * (1024 - w) + i32::from(b) * w + 512) >> 10) as i16
    };
    [mix(x, nx), mix(y, ny)]
}
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct ResultLine {
    pub points: u16,
    pub stage: u16,
    pub initials: [u16; 3],
}
/// Tri stable par score décroissant. Les lignes libres ont un secteur nul.
#[inline(never)]
pub fn insert<const N: usize>(table: &mut [ResultLine; N], points: u16, stage: u16) -> usize {
    let mut at = 0;
    while at < N && table[at].stage != 0 && table[at].points >= points {
        at += 1;
    }
    if at >= N {
        return N;
    }
    let mut i = N - 1;
    while i > at {
        let v = unsafe { *table.get_unchecked(i - 1) };
        table[i].points = v.points;
        table[i].stage = v.stage;
        table[i].initials[0] = v.initials[0];
        table[i].initials[1] = v.initials[1];
        table[i].initials[2] = v.initials[2];
        i -= 1;
    }
    table[at].points = points;
    table[at].stage = stage;
    table[at].initials[0] = 65;
    table[at].initials[1] = 65;
    table[at].initials[2] = 65;
    at
}
#[cfg(test)]
mod tests {
    use super::*;
    const D: Driver = Driver {
        notice: 360,
        commit: 116,
        clearance: 20,
        dodge: 24,
        stride: 2,
        interval: 3,
    };
    #[test]
    fn stable_and_bounded() {
        for x in -64i16..=64 {
            for a in -16i16..=16 {
                let mut r = Rival::default();
                let mut last = a * 4;
                for z in (36..=550).rev() {
                    let next = D.step(&mut r, 7, a * 4, x, z);
                    assert!(next.abs() <= 64 && (next - last).abs() <= 2);
                    if z <= D.commit || z > D.notice {
                        assert_eq!(next, last);
                    }
                    last = next;
                }
                assert_eq!(D.step(&mut r, 15, -8, x, 600), -8);
            }
        }
    }
    #[test]
    fn no_flip() {
        let mut r = Rival::default();
        D.step(&mut r, 2, 0, 1, 300);
        for i in 0..50 {
            D.step(&mut r, 2, 0, -1, 299 - i);
            assert_eq!(r.goal, -24);
        }
        assert_eq!(r.lane, -24);
    }
    #[test]
    fn ranking() {
        let mut t = [ResultLine::default(); 3];
        for (s, p) in [(25, 0), (50, 0), (25, 2), (24, 3), (100, 0)] {
            assert_eq!(insert(&mut t, s, 1), p);
        }
        assert_eq!(t.map(|x| x.points), [100, 50, 25]);
        let mut empty = [];
        assert_eq!(insert(&mut empty, 0, 1), 0);
    }
    #[test]
    fn all_weights() {
        for f in 0..=u16::MAX {
            let t = f.min(1024) as u64;
            let exact = (t*t*(3072-2*t) + 524288) >> 20;
            assert_eq!(u64::from(ease_q10(f)), exact);
        }
    }

    #[test]
    fn bend_extremes() {
        let keys = [[i16::MIN, i16::MAX], [i16::MAX, i16::MIN], [0, -1]];
        for at in 0..=u16::MAX {
            let u = i64::from(at)*2;
            let j = (u/65535).min(1);
            let t = (u-j*65535)*1024/65535;
            let w = (t*t*(3072-2*t)+524288) >> 20;
            let pair = bend(&keys, at, u16::MAX);
            for axis in 0..2 {
                let a = i64::from(keys[j as usize][axis]);
                let b = i64::from(keys[j as usize+1][axis]);
                assert_eq!(i64::from(pair[axis]), (a*(1024-w)+b*w+512) >> 10);
            }
        }
    }

    #[test]
    fn knots() {
        let k = [[0, 0], [64, -10], [-40, 50]];
        for i in 0..3 {
            assert_eq!(bend(&k, 10 * i, 20), k[i as usize]);
        }
    }
}

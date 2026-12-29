//! Pente Q8 d'une arête courte. Table ordonnée par dy puis dx signé.
const fn make() -> [i16; 8192] {
    let mut t = [0; 8192];
    let mut k = 0;
    while k < 8192 {
        let dx = ((k as i32 + 64) & 127) - 64;
        let dy = 32 + (k as i32 >> 7);
        t[k] = ((dx << 8) / dy) as i16;
        k += 1;
    }
    t
}
const EDGES: &[i16; 8192] = &make();
/// # Safety
/// Domaine exact de la spécialisation : -64 ≤ dx ≤ 63, 32 ≤ dy ≤ 95.
/// Utiliser edge pour les entrées non validées.
#[inline(always)]
pub unsafe fn edge_inner(dx: i32, dy: i32) -> i32 {
    let key = (((dy - 32) << 7) | (dx & 127)) as usize;
    *EDGES.get_unchecked(key) as i32
}
#[inline(always)]
pub fn edge(dx: i32, dy: i32) -> Option<i32> {
    if (-64..64).contains(&dx) && (32..96).contains(&dy) {
        Some(unsafe { edge_inner(dx, dy) })
    } else {
        None
    }
}
#[test]
fn slopes() {
    for x in -64..64 {
        for y in 32..96 {
            assert_eq!(edge(x, y), Some(x * 256 / y));
        }
    }
    for (x, y) in [(0, 0), (-65, 75), (0, 96), (64, 44)] {
        assert_eq!(edge(x, y), None);
    }
}

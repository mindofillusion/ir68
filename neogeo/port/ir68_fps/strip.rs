//! Point d'entrée Rust commun à toutes les vues en grille IR68.
//! Importer une seule fois dans le programme final pour exposer le symbole à IR68.
use ir68_fps::{cast_visit, Hit, Map, Ray, Sight};
#[no_mangle]
#[inline(never)]
pub extern "C" fn ir68_fps_strip32(
    map: &Map,
    rays: &[Ray; 32],
    hits: &mut [Hit; 32],
    seen: &mut Sight,
    pose: u32,
) {
    let x = (pose >> 16) as u16;
    let y = pose as u16;
    for i in 0..32 {
        hits[i] = cast_visit(map, x, y, &rays[i], |j, c| {
            if c[7] != 0 || c[5] != 0 || c[6] & 31 != 0 {
                seen.insert(j);
            }
        });
    }
}

#![cfg_attr(not(test), no_std)]
//! Petite scène sans données de jeu. Le moteur fournit les rayons du cap
//! courant dans le même repère que la caméra.
use ir68_fps::{
    cast_visit, intersections::RayCache, view::Pose, Hit, Map, Ray, Sight, WorldView,
};

pub type Cache = RayCache<4, 8, 2, 1>;

/// Retourne la caméra à utiliser pour les objets et indique si le DDA a été évité.
/// Les quatre rayons sont exprimés dans le monde, avec la même orientation que dir.
pub fn corridor(
    map: &Map, pose: Pose, dir: (i16, i16), rays: &[Ray; 4], revision: u32,
    cache: &mut Cache, sight: &mut Sight, hits: &mut [Hit; 4],
) -> Option<(WorldView, bool)> {
    let camera = pose.camera(map, dir, 64, |a, b| a * b)?;
    let eye = camera.optical();
    if let Some(saved) = cache.recall(revision, eye, sight) {
        *hits = *saved;
        return Some((camera.view, true));
    }
    sight.clear();
    for i in 0..4 {
        hits[i] = cast_visit(map, eye.x, eye.y, &rays[i], |cell, _| sight.insert(cell));
    }
    // Une vue trop coûteuse à conserver reste utilisable immédiatement.
    cache.store(revision, eye, hits, sight);
    Some((camera.view, false))
}

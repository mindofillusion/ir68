//! Génération des ressources sur l'hôte.
pub use ir68_3d::fixmap::offline::Bank as FixBank;
pub use ir68_3d::{atlas, motif, palette, planes, primitives, tiles};
pub use crate::amiga::sprite_from_planes;

#[path = "patterns.rs"]
pub mod patterns;

#[path = "silhouette.rs"]
pub mod silhouette;

#[path = "sprite_bank.rs"]
mod sprite_bank;
pub use sprite_bank::SpriteBank;

#[path = "tile_pages.rs"]
pub mod tile_pages;

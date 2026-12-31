#![no_std]
#![forbid(unsafe_code)]
//! IR68 2D. Écran 320 × 224, X vers la droite et Y vers le bas.
//! La simulation utilise des pixels Q8. Le dessin reçoit des pixels entiers.
//! Les sorties vidéo sont des commandes à transmettre au pilote du jeu.

/// Adresses et tables relatives de décors, sprites et animations sur bus 24 bits.
pub use ir68_3d::rom24;
pub use audio68 as audio;
pub use ir68_3d::{budget, fixed, interval, pacing, timeline, video_budget, word_table};
pub use ir68_portal::{parallax, smooth};
pub use pad68 as input;

pub mod video {
    #[cfg(target_arch = "m68k")]
    pub use ir68_3d::video as descriptors;
    pub use ir68_3d::{
        anchor, bands, clipping, compositor, dictionary, fixmap, fixpack, patterns, pressure,
        routing, stream, strips, transfer, upload,
    };
    pub use ir68_fps::Pages;
    pub use ir68_portal::peak;
}
/// Composants communs. Les fonctions de grille FPS conservent leurs unités d'origine.
pub mod gameplay {
    pub use ir68_3d::collision::{intercept, sweep};
    pub use ir68_fps::planes::shared_banks;
    pub use ir68_fps::{
        ballistic, burst, combat, dodge, gate, lookup, progress, rank, reticle, triggers,
    };
    pub use ir68_fps::{dial, links, resume, survey};
}
pub mod animation;
#[cfg(not(target_arch = "m68k"))]
pub mod assets;
#[cfg(not(target_arch = "m68k"))]
pub mod amiga;
pub mod map;
pub mod directions;
pub mod card;
pub mod platform;
/// Masques partagés pour les entrées, les réservations et les motifs.
pub use ir68_3d::mask16;
pub mod pool;
pub mod sprite;

pub const WIDTH: i32 = 320;
pub const HEIGHT: i32 = video::bands::HEIGHT as i32;
pub const TILE: i32 = 16;
pub const ONE: i32 = 256;
pub mod play;
pub mod volley;
pub mod frame;
pub mod view;
pub mod ahead;
pub mod native;
pub mod fx;

#[cfg(not(target_arch="m68k"))]
pub mod anim5;
pub mod scanlines;
pub mod demos;
pub mod impostor;

pub mod fix;

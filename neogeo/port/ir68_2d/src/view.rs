//! Caméra de plateforme et présentation entre deux pas de simulation.
//! Positions monde en Q8. Le dessin ne réinjecte rien dans la physique.
use crate::{fixed, map::Camera, platform::Body, timeline::Pal, WIDTH, HEIGHT, ONE};

/// Fraction du dernier intervalle PAL. Un seul calcul pour toute l'image.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Phase(i16);

impl Phase {
    /// Afficher sans interpolation et sans retard supplémentaire.
    pub const LIVE: Self = Self(-1);

    /// Construit une phase Q15 pour une horloge externe. Zéro sélectionne
    /// l'état précédent et 32768 l'état courant. Un poids supérieur est refusé.
    pub const fn from_q15(weight: u16) -> Option<Self> {
        match weight {
            0..=32767 => Some(Self(weight as i16)),
            32768 => Some(Self::LIVE),
            _ => None,
        }
    }

    /// Une période PAL vaut 1 875 unités de 128 cycles. Les interruptions
    /// de 202 752 cycles tombent elles aussi sur cette grille.
    #[inline]
    pub fn from_pal(clock: &Pal) -> Self {
        const _: () = assert!(Pal::SOURCE == 1875 * 128 && Pal::REFRESH % 128 == 0);
        let t = (clock.late_cycles() >> 7) as i16;
        // 17896 est l'entier le plus proche de 2^25 / 1875.
        Self(((fixed::ir68_wide(t,17896) + 256) >> 10) as i16)
    }

    /// Interpolation de deux positions Q8. En cas de saut dépassant un mot
    /// signé sur un axe, reprendre immédiatement la position entière.
    pub fn between(self, old: [i32;2], now: [i32;2]) -> [i32;2] {
        let mut out = [0; 2];
        self.write_between(&mut out, old, now);
        out
    }

    /// Écrit les deux coordonnées dans une destination existante.
    /// Les demi-unités sont arrondies vers le haut, y compris à vitesse négative.
    /// En cas de discontinuité les deux axes passent à la position courante.
    #[inline(never)]
    pub fn write_between(self, out: &mut [i32; 2], old: [i32; 2], now: [i32; 2]) {
        if self == Self::LIVE {
            *out = now;
            return;
        }
        let dx = now[0].saturating_sub(old[0]);
        let dy = now[1].saturating_sub(old[1]);
        if dx != dx as i16 as i32 || dy != dy as i16 as i32 {
            *out = now;
            return;
        }
        let mix = |x:i32,d:i32| {
            if d == 0 { x } else {
                x + ((fixed::ir68_wide(d as i16,self.0) + 16384) >> 15)
            }
        };
        *out = [mix(old[0], dx), mix(old[1], dy)];
    }
}

/// Réglage en pixels sauf la vitesse maximale exprimée en Q8 par pas PAL.
#[derive(Clone,Copy,Debug)]
pub struct Follow {
    anchor: [u16;2],
    slack: [u16;2],
    air: u16,
    speed: [u16;2],
}

// Hors du domaine accepté par Follow::new. Aucun champ de plus sur 68000.
const LOCKED: u16 = u16::MAX;

impl Follow {
    /// Ancrer les axes sélectionnés sans marge ni limite de vitesse.
    /// Les autres axes conservent leurs réglages. À configurer avant Tracker::new.
    pub fn lock(mut self, axes:[bool;2]) -> Self {
        for (i,locked) in axes.into_iter().enumerate() {
            if locked { self.speed[i] = LOCKED }
        }
        self
    }

    fn target(&self, body:&Body<'_>) -> [i32;2] {
        let mut foot = body.foot_center();
        if self.speed[0] == LOCKED {
            // Pour une largeur impaire, prendre le pixel central du sprite.
            // Garder intacte la fraction Q8 de sa position monde.
            foot[0] -= (foot[0] - body.position()[0]) & (ONE - 1);
        }
        foot
    }

    /// Zone de repos centrée sur anchor, étendue vers le haut pendant les sauts.
    /// La descente garde la même marge pour ne pas masquer la réception.
    pub fn new(anchor:[u16;2], slack:[u16;2], air:u16, speed:[u16;2]) -> Option<Self> {
        for (i,extent) in [WIDTH,HEIGHT].into_iter().enumerate() {
            if slack[i] > anchor[i] || anchor[i] as i32 + slack[i] as i32 >= extent
                || speed[i] > i16::MAX as u16 { return None }
        }
        if air > anchor[1] - slack[1] { return None }
        Some(Self { anchor,slack,air,speed })
    }
}

/// Deux états consécutifs uniquement. Conserver cette structure côté simulation.
#[derive(Clone)]
pub struct Tracker {
    follow: Follow,
    previous: Camera,
    current: Camera,
    old: [i32;2],
    hero: [i32;2],
}

impl Tracker {
    pub fn new(follow:Follow, body:&Body<'_>) -> Self {
        let origin = follow.target(body);
        let anchor = follow.anchor;
        let current = Camera::anchored(body.map_size(),origin,anchor);
        Self { follow,previous:current,current,old:body.position(),hero:body.position() }
    }

    /// Changement de carte, de personnage ou téléportation.
    pub fn snap(&mut self, body:&Body<'_>) {
        *self = Self::new(self.follow,body);
    }

    /// Un seul appel après la résolution des collisions et du transport.
    /// Utiliser ride.contacts.ground, qui comprend le support mobile.
    pub fn step(&mut self, body:&Body<'_>, grounded:bool) {
        self.step_limited(body,grounded,self.follow.speed);
    }

    /// Suivi au rythme de l'affichage, sans prédiction ni interpolation.
    pub fn refresh(&mut self, body:&Body<'_>, grounded:bool,
                   axes:&mut [crate::native::Axis;2]) -> View {
        let limits = core::array::from_fn(|i| match self.follow.speed[i] {
            LOCKED => LOCKED,
            speed => axes[i].take(speed as i16) as u16,
        });
        self.step_limited(body,grounded,limits);
        self.sample(Phase::LIVE)
    }

    fn step_limited(&mut self, body:&Body<'_>, grounded:bool, limits:[u16;2]) {
        self.old = self.hero;
        self.hero = body.position();
        self.previous = self.current;
        let cfg = self.follow;
        let size = body.map_size();
        let target = cfg.target(body);
        for (i,extent) in [WIDTH,HEIGHT].into_iter().enumerate() {
            let desired = target[i] - cfg.anchor[i] as i32 * ONE;
            let bound = (size[i]-extent).max(0)*ONE;
            if limits[i] == LOCKED {
                self.current.q8[i] = desired.clamp(0,bound);
                continue;
            }
            let at = self.current.q8[i];
            let offset = desired - at;
            let slack = cfg.slack[i] as i32 * ONE;
            let upper = if i == 1 && !grounded { cfg.air as i32 * ONE } else { 0 };
            let correction = offset - offset.clamp(-slack-upper,slack);
            let max = limits[i] as i32;
            self.current.q8[i] = (at + correction.clamp(-max,max))
                .clamp(0,bound);
        }
    }

    /// Appeler à chaque rafraîchissement, même si la simulation n'a pas avancé.
    pub fn sample(&self, phase:Phase) -> View {
        let mut camera = Camera::default();
        let mut hero = [0; 2];
        phase.write_between(&mut camera.q8, self.previous.q8, self.current.q8);
        phase.write_between(&mut hero, self.old, self.hero);
        View { camera, hero, phase }
    }
}

#[derive(Clone,Copy,Debug)]
pub struct View {
    pub camera: Camera,
    /// Coin supérieur gauche du personnage dans le monde, en Q8.
    pub hero: [i32;2],
    pub phase: Phase,
}

impl View {
    /// Partager exactement la même origine entière que Layer::draw_strided.
    /// Ne jamais rabattre un objet lointain sur la fenêtre vidéo.
    pub fn screen(&self, world:[i32;2]) -> Option<[i16;2]> {
        let origin = self.camera.pixels();
        Some([i16::try_from((world[0] >> 8) - origin[0]).ok()?,
              i16::try_from((world[1] >> 8) - origin[1]).ok()?])
    }
}

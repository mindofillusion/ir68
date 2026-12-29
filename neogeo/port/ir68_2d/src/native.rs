//! Mouvement au rythme de l'affichage, vitesses exprimées par pas PAL.
//! Le déplacement résolu devient la seule position de départ du pas suivant.
use crate::{fixed,platform::{Body,Moving,Ride},timeline::Pal};

const NUM:i16 = 528;
const DEN:i16 = 625;
const HALF:i16 = DEN/2;
const _: () = assert!(Pal::REFRESH * DEN as u32 == Pal::SOURCE * NUM as u32);

/// Un accumulateur indépendant par grandeur intégrée. Pas de division.
#[derive(Clone,Copy,Debug,Default)]
pub struct Axis {
    velocity: i16,
    base: i16,
    remainder: i16,
    carry: i16,
}

impl Axis {
    /// Oublier la fraction non consommée après une contrainte physique.
    pub fn reset(&mut self) {
        self.carry = 0;
    }

    /// Une fois par rafraîchissement matériel. Conserver le reste signé même
    /// au demi-tour. Une commande nulle n'entraîne jamais de pas résiduel.
    #[inline]
    pub fn take(&mut self, velocity:i16) -> i16 {
        if velocity == 0 { return 0 }
        if velocity != self.velocity {
            if velocity == self.velocity.wrapping_neg() {
                // La base et le reste forment un couple exact. Au demi-tour,
                // inverser les deux signes et garder la fraction accumulée.
                // MIN est son propre opposé modulo 65536, déjà traité par !=.
                self.base = -self.base;
                self.remainder = -self.remainder;
            } else {
                // 528 * 32768 / 625 = 27682,4064. L'erreur après arrondi
                // est inférieure à 0,907 unité, même pour -32768.
                self.base = ((fixed::ir68_wide(velocity,27682) + 16384) >> 15) as i16;
                // Le reste exact tient dans un mot. Une seule rectification suffit
                // après ajout de la fraction précédente, qui est dans [-312,312].
                self.remainder = fixed::ir68_dot2(velocity,NUM,self.base,-DEN) as i16;
            }
            self.velocity = velocity;
        }
        let sum = self.remainder + self.carry;
        let mut step = self.base;
        self.carry = if sum > HALF {
            step += 1;
            sum - DEN
        } else if sum < -HALF {
            step -= 1;
            sum + DEN
        } else {
            sum
        };
        step
    }
}

/// Deux axes de déplacement, une seule résolution des collisions par image.
#[derive(Clone,Copy,Debug,Default)]
pub struct Drive {
    x: Axis,
    y: Axis,
}

impl Drive {
    pub fn reset(&mut self) {
        self.x.reset();
        self.y.reset();
    }

    /// Lire et restituer Body::velocity en Q8 par pas PAL. Les plateformes
    /// doivent déjà avoir été avancées une fois à la fréquence vidéo.
    pub fn step(&mut self, body:&mut Body<'_>, drop:bool, platforms:&[Moving]) -> Ride {
        let [vx,vy] = body.velocity;
        let dx = self.x.take(vx);
        let dy = self.y.take(vy);
        body.velocity = [dx,dy];
        let ride = body.resolve(drop,platforms,vy < 0);
        if dx != 0 && body.velocity[0] == 0 {
            self.x.reset();
        } else {
            body.velocity[0] = vx;
        }
        if (vy >= 0 && ride.contacts.ground) || (vy < 0 && ride.contacts.ceiling) {
            self.y.reset();
            body.velocity[1] = 0;
        } else {
            body.velocity[1] = vy;
        }
        ride
    }
}

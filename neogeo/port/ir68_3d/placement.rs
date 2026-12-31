//! Visibilité commune à la route et à la vue subjective.
//! Les distances sont exprimées dans l'unité de l'appelant, sans rebouclage.
#[derive(Clone, Copy)]
pub struct DepthRange {
    near: u16,
    far: u16,
}
impl DepthRange {
    /// Bornes incluses. Une plage inversée est vide.
    pub const fn new(near: u16, far: u16) -> Self { Self { near, far } }

    #[inline(always)]
    pub fn contains(self, z: u16) -> bool {
        self.near <= self.far && z.wrapping_sub(self.near) <= self.far.wrapping_sub(self.near)
    }
}

/// Coordonnées Q8 sur la carte de 64 cases de côté.
#[derive(Clone, Copy)]
pub struct WorldPoint { pub x: u16, pub y: u16 }
impl WorldPoint {
    #[inline(always)]
    pub fn cell(index: u16) -> Self {
        Self { x: ((index & 63) << 8) + 128, y: ((index >> 6) << 8) + 128 }
    }
}

/// L'œil est celui des murs. Le plan de dépassement passe par le joueur.
/// Coordonnées 0..16383, vecteur avant unitaire en Q12.
#[derive(Clone, Copy)]
pub struct WorldView {
    pub eye: WorldPoint,
    pub player: WorldPoint,
    pub cos: i16,
    pub sin: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement { pub center: i32, pub depth: u16 }

impl WorldView {
    /// Projection absolue, sans vitesse écran, historique ou période.
    /// Les deux opérations arithmétiques permettent d'utiliser MULS et DIVU
    /// sur 68000. Le diviseur tient sur 16 bits pour les profondeurs < 4096.
    /// Focale en pixels (1..=512), profondeur proche >= 16, marge latérale
    /// de 64 unités de carte au-delà de la diagonale du champ.
    #[inline(always)]
    pub fn project(self, object: WorldPoint, range: DepthRange, focal: u16, origin: i32,
                   mul: impl Fn(i32,i32)->i32, div: impl Fn(i32,i32)->i32) -> Option<Placement> {
        self.project_inner::<true>(object, range, focal, origin, mul, div)
    }

    /// Pivot d'un objet étendu. Aucun rejet latéral par le seul centre.
    /// Appliquer ensuite le découpage sur la largeur effective du dessin.
    /// Même convention que project, avec quotient non signé sur 16 bits.
    #[inline(always)]
    pub fn project_sprite(self, object: WorldPoint, range: DepthRange, focal: u16, origin: i32,
                          mul: impl Fn(i32,i32)->i32, div: impl Fn(i32,i32)->i32) -> Option<Placement> {
        if focal == 0 || focal > 512 { return None; }
        self.project_inner::<false>(object, range, focal, origin, mul, div)
    }

    #[inline(always)]
    fn project_inner<const POINT: bool>(self, object: WorldPoint, range: DepthRange, focal: u16,
                         origin: i32, mul: impl Fn(i32,i32)->i32,
                         div: impl Fn(i32,i32)->i32) -> Option<Placement> {
        let c = self.cos as i32;
        let s = self.sin as i32;
        let x = object.x as i32;
        let y = object.y as i32;
        let dx = x - self.eye.x as i32;
        let dy = y - self.eye.y as i32;
        let forward = mul(dx,c) + mul(dy,s);
        let z = (forward + 2048) >> 12;
        if z < 16 || z >= 4096 || !range.contains(z as u16) { return None }
        if mul(x - self.player.x as i32,c) + mul(y - self.player.y as i32,s) <= 0 {
            return None
        }
        // Trois bits de fraction supplémentaires limitent les à-coups de près.
        let lateral = mul(dx,s) - mul(dy,c);
        let side = (lateral.abs() + 256) >> 9;
        if POINT && (side > ((z + 64) << 3) || side > 32767) { return None }
        let den = (forward + 256) >> 9;
        // Chaque opérande reste signé sur 16 bits, même à la diagonale de la grille.
        let product = if POINT || side <= 32767 {
            mul(side, focal as i32)
        } else {
            (mul(side >> 3, focal as i32) << 3) + mul(side & 7, focal as i32)
        };
        let numerator = product + (den >> 1);
        if !POINT && numerator >= den << 16 { return None; }
        let offset = div(numerator, den);
        let center = if lateral < 0 { origin - offset } else { origin + offset };
        Some(Placement { center, depth: z as u16 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn convoy_equivalence() {
        let limits = DepthRange::new(37,885);
        for z in 0u16..=65535 {
            assert_eq!(limits.contains(z), z.wrapping_sub(37) <= 885-37);
            assert!(!DepthRange::new(2,1).contains(z));
        }
    }
    fn see(cam: WorldView,p: WorldPoint) -> Option<Placement> {
        cam.project(p,DepthRange::new(16,2999),219,160,|x,y|x*y,|n,d|n/d)
    }
    #[test]
    fn player_crossing() {
        let obj=WorldPoint::cell(32*64+32);
        for reach in 0..=87 {
            for dx in -110..=110 {
                let px=(obj.x as i32-dx) as u16;
                let view=WorldView {eye: WorldPoint{x:px-reach,y:obj.y},
                    player:WorldPoint{x:px,y:obj.y},cos:4096,sin:0};
                let got=see(view,obj);
                assert_eq!(got.is_some(), dx>0 && dx+reach as i32>=16);
                if let Some(p)=got {assert_eq!(p.center,160);}
            }
        }
    }
    #[test]
    fn sweep() {
        let obj=WorldPoint::cell(32*64+32);
        for a in 0..256 {
            let t=a as f64*std::f64::consts::TAU/256.;
            let c=(4096.*t.cos()).round() as i16;
            let s=(4096.*t.sin()).round() as i16;
            for x in (-1024..=1024).step_by(33) {
                for y in (-1024..=1024).step_by(33) {
                    let eye=WorldPoint{x:(8320-x) as u16,y:(8320-y) as u16};
                    let player=WorldPoint{x:(8320-x+((87.*t.cos()).round() as i32)) as u16,
                                          y:(8320-y+((87.*t.sin()).round() as i32)) as u16};
                    let view=WorldView{eye,player,cos:c,sin:s};
                    let front=(8320-player.x as i32)*c as i32+(8320-player.y as i32)*s as i32;
                    let z=(x*c as i32+y*s as i32) as f64/4096.;
                    let u=(x*s as i32-y*c as i32) as f64/4096.;
                    let got=see(view,obj);
                    if front<=0 || z<15.5 {assert_eq!(got,None);}
                    if front>0 && z>=15.5 && u.abs()<=z {
                        let p=got.unwrap();
                        assert_eq!(p.depth,z.round() as u16);
                        let err=(p.center as f64-160.-219.*u/z).abs();
                        assert!(err<=0.501+28./(z-0.1));
                    }
                }
            }
        }
    }
}

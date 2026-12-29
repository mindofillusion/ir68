//! Solides convexes en perspective entière. Un sommet est projeté une fois,
//! puis toutes les faces incidentes utilisent le même point. Les arêtes
//! appartiennent à une seule face grâce aux intervalles semi-ouverts.
//!
//! Ordre des sommets de la face supérieure vue de dessus, en partant du coin
//! proche gauche, proche droit, éloigné droit, éloigné gauche. Les quatre
//! sommets du dessous suivent dans le même ordre. X vers la droite, Y vers le
//! haut, Z positif devant la caméra. Fournir des faces planes convexes.
//! Trier les solides disjoints du fond vers l'avant avant de les dessiner.
//!
//! ~~~
//! use ir68_3d::solid::{Solid,Style};
//! let cube = Solid::cuboid([-192,-192,1024],[64,64,1280]).unwrap();
//! let view = cube.project([0,0,0],[160,84]).unwrap();
//! let mut grid = [0;4000];
//! let style = Style([1,2,3,4,5,6]);
//! view.draw(style, &mut grid).unwrap();
//! assert_eq!(grid[21*80+40],1);
//! ~~~

pub type Vertex = [i32;3];
/// Une unité correspond à un quart de pixel.
pub type Quarter = [i16;2];

/// Avant, droite, arrière, gauche, dessus, dessous. Ordre horaire à l'écran
/// pour une face visible, avec Y orienté vers le bas après projection.
pub const FACES: [[usize;4];6] = [
    [0,1,5,4], [1,2,6,5], [2,3,7,6], [3,0,4,7], [3,2,1,0], [4,5,6,7],
];

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum Fault { Empty, Near, Overflow, Domain, Ink }

/// Coordonnées des huit coins en unités caméra avant translation.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Solid(pub [Vertex;8]);

/// Encre FIX dans l'octet bas (0 à 14), identifiant de face dans l'octet haut.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Style(pub [u16;6]);

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct View([Quarter;8]);

impl Solid {
    /// Pavé aligné sur les axes. Pour l'orienter, transformer ensuite les
    /// huit sommets avec la même matrice.
    pub fn cuboid(lo:Vertex, hi:Vertex) -> Result<Self,Fault> {
        if (0..3).any(|i|lo[i]>=hi[i]) {return Err(Fault::Empty)}
        let ([x,y,z],[r,t,b])=(lo,hi);
        Ok(Self([[x,t,z],[r,t,z],[r,t,b],[x,t,b],
                 [x,y,z],[r,y,z],[r,y,b],[x,y,b]]))
    }

    /// Focale de 256 pixels. Centre en pixels entiers, résultat en quarts
    /// de pixel. À mi-chemin, arrondir en s’éloignant de l’axe optique.
    /// Les trois coordonnées après soustraction tiennent dans un i16.
    /// Z vaut au moins 64. Domaine écran de −1024 à +1023,75 pixels.
    /// Une erreur impose un repli ou un découpage du solide avant le dessin.
    pub fn project(&self,eye:Vertex,center:[i16;2])->Result<View,Fault> {
        let mut points=[[0;2];8];
        for (i,p) in self.0.iter().enumerate() {
            let mut v=[0;3];
            for j in 0..3 {v[j]=p[j].checked_sub(eye[j]).ok_or(Fault::Overflow)?;}
            if v[2]<64 {return Err(Fault::Near)}
            if v.iter().any(|&a| i16::try_from(a).is_err()){return Err(Fault::Domain)}
            for k in 0..2 {
                let t=v[k]*2048/v[2];
                let q=(t+t.signum())/2;
                let screen=4*center[k] as i32+if k==0 {q} else {-q};
                if !(-4096..=4095).contains(&screen) {return Err(Fault::Domain)}
                points[i][k]=screen as i16;
            }
        }
        Ok(View(points))
    }
}

impl View {
    /// Coordonnées écran en quarts de pixel, Y vers le bas.
    pub fn points(&self)->&[Quarter;8] {&self.0}

    // Grilles de 80 × 42 et 160 × 84, dans un cadre de 1280 × 672 quarts.
    // Les deux densités ont exactement le même champ et les mêmes règles
    // d'inclusion. Une seule face en mémoire, sans enveloppe entre faces.
    pub(crate) fn spans<const H: usize>(&self, mut paint: impl FnMut(usize, core::ops::Range<usize>)) -> u8 {
        const { assert!(H == 42 || H == 84); }
        let step = 672 / H as i32;
        let width = 1280 / step;
        let row = |y: i32| ((y + step/2 - 1).div_euclid(step)).clamp(0, H as i32) as usize;
        let mut mask = 0;
        for (face, ids) in FACES.iter().enumerate() {
            let p = ids.map(|k| self.0[k].map(i32::from));
            if crate::span_step::area(p) <= 0 { continue; }
            let rows = p.map(|[_, y]| row(y));
            let (top, end) = rows.iter().fold((H, 0), |(l,r), &y| (l.min(y),r.max(y)));
            if top == end { continue; }
            let mut bounds = [(width as u8, 0u8); H];
            for k in 0..4 {
                let (mut a, mut b) = (k, (k+1)%4);
                if rows[a] > rows[b] { core::mem::swap(&mut a, &mut b); }
                let (start, stop) = (rows[a], rows[b]);
                if start == stop { continue; }
                let [x, y] = p[a];
                let dx = p[b][0] - x;
                let dy = p[b][1] - y;
                let offset = start as i32 * step + step/2 - y;
                let n = (x + step/2)*dy + offset*dx - 1;
                crate::span_step::walk(n, step*dx, step*dy, stop-start, |i, x| {
                    let x = x.clamp(0, width) as u8;
                    let (l,r) = &mut bounds[start+i];
                    *l = (*l).min(x);
                    *r = (*r).max(x);
                });
            }
            for (i, &(l,r)) in bounds[top..end].iter().enumerate() {
                if l >= r { continue; }
                let at = (top+i)*width as usize;
                paint(face, at+l as usize..at+r as usize);
                mask |= 1 << face;
            }
        }
        mask
    }

    /// Dessiner la partie visible sur 80 × 42 échantillons de 4 × 4 pixels.
    /// Les huit dernières lignes du tampon sont réservées aux instruments.
    /// Renvoie un masque des faces ayant écrit au moins une case.
    pub fn draw(&self,style:Style,grid:&mut [u16;4000])->Result<u8,Fault>{
        if style.0.iter().any(|w|w&255>14) {return Err(Fault::Ink)}
        Ok(self.spans::<42>(|face, span| grid[span].fill(style.0[face])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PAINT:Style=Style([1,2,3,4,5,6]);
    #[test] fn rejects() {
        assert_eq!(Solid::cuboid([0;3],[0,2,3]),Err(Fault::Empty));
        let b=Solid::cuboid([0,0,64],[64,64,128]).unwrap();
        assert_eq!(b.project([0,0,1],[0,0]),Err(Fault::Near));
        assert_eq!(b.project([i32::MIN,0,0],[0,0]),Err(Fault::Overflow));
        let mut grid=[33;4000];
        assert_eq!(b.project([0;3],[160,84]).unwrap().draw(Style([0xff;6]),&mut grid),Err(Fault::Ink));
        assert_eq!(grid,[33;4000]);
    }
    #[test] fn silhouette() {
        let b=Solid::cuboid([-128,-128,1024],[128,128,1280]).unwrap();
        for x in (-720..720).step_by(9) {
            let mut g=[0;4000];
            let v=b.project([x,275,0],[160,84]).unwrap();
            let mask=v.draw(PAINT,&mut g).unwrap();
            assert!(mask&17==17 && mask.count_ones()<=3);
            for row in g.chunks_exact(80) {
                if let Some(i)=row.iter().position(|v|*v!=0){
                    let j=row.iter().rposition(|v|*v!=0).unwrap();
                    assert!(!row[i..=j].contains(&0));
                }
            }
            assert!(g[3360..].iter().all(|v|*v==0));
        }
    }
    #[test] fn shared() {
        // Deux faces parcourent leur arête commune dans des sens opposés.
        // Chaque échantillon de la zone commune doit être couvert une fois.
        for a in -16..20 {for b in 0..31 {
            let mut visits = [0; 3360];
            for (l,r,u,v) in [(0,64+a,0,64+b),(64+a,128,64+b,128)] {
                let view = View([[l,2],[r,2],[r,2],[l,2],[u,94],[v,94],[v,94],[u,94]]);
                view.spans::<42>(|_, span| {
                    for i in span { visits[i] += 1; }
                });
            }
            for row in visits.chunks_exact(80).take(6) {
                assert_eq!(&row[..8], &[1;8]);
                assert!(row[8..].iter().all(|&n| n == 0));
            }
        }}
    }
    #[test] fn precision() {
        let c=Solid::cuboid([-1,-1,2048],[1,1,2050]).unwrap();
        let v=c.project([0;3],[160,88]).unwrap();
        assert_eq!(v.points()[0],[639,351]);
        assert_eq!(v.points()[5],[641,353]);
        assert_eq!(v.points()[2],[640,352]);
        assert_eq!(c.project([0;3],[1024,88]),Err(Fault::Domain));
        assert_eq!(c.project([32767,0,0],[0;2]),Err(Fault::Domain));
    }
    #[test] fn hidden() {
        let mut grid=[0;4000];
        for (z,ink) in [(2048,2),(1024,1)] {
            let b=Solid::cuboid([-128,-128,z],[128,128,z+256]).unwrap();
            b.project([0;3],[160,84]).unwrap().draw(Style([ink;6]),&mut grid).unwrap();
        }
        assert!(!grid.contains(&2));
        assert_eq!(grid[21*80+40],1);
    }
}

/// Rotation plane en virgule fixe Q14. La paire [cosinus, sinus] est
/// validée à la construction. Un quart de tour vaut `[0,16384]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Turn([i16; 2]);

impl Turn {
    pub const IDENTITY: Self = Self([16384, 0]);

    pub fn new(c: i16, s: i16) -> Result<Self, Fault> {
        let norm = c as i64 * c as i64 + s as i64 * s as i64;
        if (norm - (1 << 28)).abs() > 32768 { return Err(Fault::Domain); }
        Ok(Self([c,s]))
    }

    fn pair(self, a: i32, b: i32) -> Result<[i32; 2], Fault> {
        if i16::try_from(a).is_err() || i16::try_from(b).is_err() {
            return Err(Fault::Domain);
        }
        let [c,s] = self.0.map(i32::from);
        Ok([(a*c-b*s)>>14, (a*s+b*c)>>14])
    }
}

impl Solid {
    /// Tourner d'abord dans le plan XZ puis dans YZ, autour de l'origine
    /// locale, puis translater. Les entrées de chaque paire tiennent sur
    /// 16 bits signés. Les positions caméra restent sur 32 bits.
    ///
    /// ~~~
    /// use ir68_3d::solid::{Solid,Turn};
    /// let local = Solid::cuboid([-128;3],[128;3]).unwrap();
    /// let yaw = Turn::new(0,16384).unwrap();
    /// let world = local.placed(yaw, Turn::IDENTITY, [0,0,1536]).unwrap();
    /// assert_eq!(world.0[0],[128,128,1408]);
    /// ~~~
    pub fn placed(&self, yaw: Turn, pitch: Turn, at: Vertex) -> Result<Self, Fault> {
        let mut out = *self;
        for v in &mut out.0 {
            let [x,z] = yaw.pair(v[0],v[2])?;
            let [y,z] = pitch.pair(v[1],z)?;
            for (i,p) in [x,y,z].iter().enumerate() {
                v[i] = p.checked_add(at[i]).ok_or(Fault::Overflow)?;
            }
        }
        Ok(out)
    }
}

/// Calcule un ordre arrière-avant sûr pour des intervalles de profondeur
/// disjoints. Un chevauchement demande un tri plus précis ou un découpage.
/// Aucun milieu de boîte n'est utilisé pour départager un cas ambigu.
pub fn depth_order<const N: usize>(objects: &[Solid; N]) -> Option<[usize; N]> {
    let limits = objects.each_ref().map(|s| {
        let mut lo=i32::MAX;
        let mut hi=i32::MIN;
        for p in &s.0 { lo=lo.min(p[2]); hi=hi.max(p[2]); }
        (lo,hi)
    });
    let mut ids=core::array::from_fn(|i|i);
    for i in 1..N {
        let mut j=i;
        while j>0 && limits[ids[j-1]].0 < limits[ids[j]].0 {
            ids.swap(j-1,j);
            j-=1;
        }
    }
    for pair in ids.windows(2) {
        if limits[pair[0]].0 <= limits[pair[1]].1 {return None}
    }
    Some(ids)
}

#[cfg(test)]
mod placement {
    use super::*;
    #[test] fn transforms() {
        let b=Solid::cuboid([-512;3],[512;3]).unwrap();
        assert_eq!(Turn::new(0,0),Err(Fault::Domain));
        assert_eq!(Turn::new(-32768,-32768),Err(Fault::Domain));
        let turn=Turn::new(0,16384).unwrap();
        let mut rotated=b;
        for _ in 0..4 {rotated=rotated.placed(turn,Turn::IDENTITY,[0;3]).unwrap();}
        assert_eq!(rotated,b);
        assert_eq!(b.placed(turn,turn,[i32::MAX,0,0]),Err(Fault::Overflow));
    }
    #[test] fn sorting() {
        let b=Solid::cuboid([-8;3],[8;3]).unwrap();
        let make=|z|b.placed(Turn::IDENTITY,Turn::IDENTITY,[0,0,z]).unwrap();
        assert_eq!(depth_order(&[make(80),make(192),make(110)]),Some([1,2,0]));
        assert_eq!(depth_order(&[make(80),make(90)]),None);
        assert_eq!(depth_order(&[make(80),make(96)]),None);
        assert_eq!(depth_order(&[]),Some([]));
    }
}

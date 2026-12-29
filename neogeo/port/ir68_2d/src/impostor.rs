//! Atlas d'imposteurs octaédriques. Les coordonnées sont signées et
//! normalisées par la somme des valeurs absolues des trois composantes.
//! Les jeux routiers peuvent se limiter au secteur frontal de la sphère.

/// Trois élévations avec hystérésis, pour un angle mesuré en unités du jeu.
/// Conserver un état distinct par caméra. L'entrée précédente vaut -1, 0 ou 1.
#[inline(always)]
pub fn elevation(pitch: i32, previous: i32) -> i32 {
    if pitch >= 6 { 1 }
    else if pitch <= -6 { -1 }
    else if pitch >= 3 && previous == 1 { 1 }
    else if pitch <= -3 && previous == -1 { -1 }
    else { 0 }
}

#[cfg(not(target_arch="m68k"))]
pub mod atlas {
    /// Projection octaédrique dans le carré [-1,1]². +Z regarde la face.
    pub fn encode([x,y,z]: [f64;3]) -> Option<[f64;2]> {
        let n=x.abs()+y.abs()+z.abs();
        if n==0.0 || !n.is_finite() { return None }
        let (u,v)=(x/n,y/n);
        Some(if z<0.0 { [(1.0-v.abs()).copysign(x),(1.0-u.abs()).copysign(y)] }
             else { [u,v] })
    }

    /// Direction unitaire au centre d'une case de la planche.
    pub fn decode([u,v]:[f64;2])->Option<[f64;3]> {
        if !(u.abs()<=1.0 && v.abs()<=1.0) {return None}
        let z=1.0-u.abs()-v.abs();
        let (x,y)=if z<0.0 { ((1.0-v.abs()).copysign(u),(1.0-u.abs()).copysign(v)) }
                  else { (u,v) };
        let n=(x*x+y*y+z*z).sqrt();
        Some([x/n,y/n,z/n])
    }

    /// Secteur avant. Coordonnées entières horizontales de -4 à +4.
    /// Trois rangées verticales. Les vues de détail intermédiaire utilisent
    /// les cinq directions paires de la rangée centrale.
    pub fn direction(column:i8, row:i8)->Option<[f64;3]> {
        if !(-4..=4).contains(&column) || !(-1..=1).contains(&row) { return None }
        decode([column as f64/8.0,row as f64/16.0])
    }

    /// Génération hors ligne des tables de sélection par rayon de caméra.
    /// La résolution latérale reste constante sur les trois rangées.
    pub fn column(ray:i16, focal:u16, coarse:bool)->Option<i8> {
        if focal==0 { return None }
        let [u,_]=encode([ray as f64,0.0,focal as f64])?;
        let steps=if coarse {4.0} else {8.0};
        Some(((u*steps).round() as i8 * if coarse {2} else {1}).clamp(-4,4))
    }
}

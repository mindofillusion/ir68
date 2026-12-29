//! Réserve bornée commune aux ennemis, projectiles et particules.
//! Ordre stable par emplacement, refus explicite à saturation.
pub struct Pool<T, const N: usize> {
    slots: [Option<T>; N],
    used: usize,
    // Première case libre et borne exclusive de la zone à parcourir.
    free: usize,
    end: usize,
}
impl<T, const N: usize> Pool<T, N> {
    pub const fn new() -> Self {
        Self {
            slots: [const { None }; N],
            used: 0,
            free: 0,
            end: 0,
        }
    }
    pub fn len(&self) -> usize {
        self.used
    }
    pub fn is_empty(&self) -> bool {
        self.used == 0
    }
    /// Retirer tous les éléments en conservant la réserve.
    /// Les types sans destructeur ne nécessitent aucune écriture des cases.
    #[inline]
    pub fn clear(&mut self) {
        if core::mem::needs_drop::<T>() {
            self.update(|_|false);
        } else {
            // Les anciennes valeurs restent inaccessibles au-delà de end.
            // Seul spawn étend ce préfixe, une case écrasée à la fois.
            self.used=0;
            self.free=0;
            self.end=0;
        }
    }

    pub fn spawn(&mut self, v: T) -> Result<(), T> {
        if self.free == N { return Err(v) }
        let i = self.free;
        self.slots[i] = Some(v);
        self.used += 1;
        self.end = self.end.max(i + 1);
        self.free = i + 1;
        while self.free < self.end && self.slots[self.free].is_some() {
            self.free += 1;
        }
        Ok(())
    }
    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.slots[..self.end].iter().flatten()
    }
    /// La fonction avance l'objet et indique s'il reste actif.
    pub fn update(&mut self, mut keep: impl FnMut(&mut T) -> bool) {
        let mut end = 0;
        for (i,s) in self.slots[..self.end].iter_mut().enumerate() {
            if let Some(obj) = s {
                if !keep(obj) {
                    *s = None;
                    self.used -= 1;
                    self.free = self.free.min(i);
                } else {
                    end = i + 1;
                }
            }
        }
        self.end = end;
    }
}
impl<T, const N: usize> Default for Pool<T, N> {
    fn default() -> Self {
        Self::new()
    }
}

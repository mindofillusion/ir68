//! Indexation des vues de sol et de plafond. Une bande verticale alignée
//! tient dans une banque de 65536 tuiles, même si la vue en recouvre deux.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    base: usize,
    themes: usize,
    views: usize,
    phases: usize,
    columns: usize,
    pitch: usize,
}

impl Layout {
    /// Les angles font un tour sur 256 pas. La progression a son propre
    /// compteur sur 256 pas. Les arguments sont contrôlés à la compilation
    /// pour un descripteur const.
    pub const fn new(
        base: usize,
        themes: usize,
        views: usize,
        phases: usize,
        columns: usize,
        height: usize,
    ) -> Self {
        assert!(themes > 0 && themes <= 256 && columns > 0 && columns <= 96);
        assert!(views.is_power_of_two() && views <= 256);
        assert!(phases.is_power_of_two() && phases <= 256 && views * phases <= 65535);
        assert!(height > 0 && height <= 32);
        let pitch = height.next_power_of_two();
        assert!(base < 524288 && base % pitch == 0);
        assert!(themes * views * phases <= (524288 - base) / (columns * pitch));
        Self {
            base,
            themes,
            views,
            phases,
            columns,
            pitch,
        }
    }
    /// Première tuile libre après la dernière vue.
    pub const fn end(self) -> usize {
        self.base + self.themes * self.views * self.phases * self.columns * self.pitch
    }
    /// Première tuile d'une bande pour le générateur. Le générateur et
    /// la cartouche doivent utiliser exactement la même disposition.
    pub const fn column(self, theme: usize, view: usize, phase: usize, x: usize) -> usize {
        assert!(
            theme < self.themes && view < self.views && phase < self.phases && x < self.columns
        );
        self.base
            + (((theme * self.views + view) * self.phases + phase) * self.columns + x) * self.pitch
    }
    /// Arrondi circulaire à l'azimut le plus proche. La phase commence
    /// au début de son intervalle, sans avancer le mouvement d'un demi-pas.
    #[inline(always)]
    pub const fn key(self, angle: u16, travel: u16) -> u16 {
        let unit = (256 / self.views) as u16;
        let v = (angle.wrapping_add(unit / 2) & 255) / unit;
        v * self.phases as u16 + (travel & 255) / (256 / self.phases) as u16
    }
    #[inline(always)]
    pub const fn pitch(self) -> usize {
        self.pitch
    }
    /// Adressage de la première colonne. L'appelant a validé le thème
    /// et utilise une clef renvoyée par `key` pour cette disposition.
    #[inline(always)]
    pub const fn start(self, theme: u16, key: u16) -> usize {
        self.base
            + (theme as usize * self.views * self.phases + key as usize) * self.columns * self.pitch
    }
}

/// Index compact d'une collection avec une plage commune à tous les thèmes.
/// Partager uniquement les pixels identiques après conversion. Les palettes
/// de chaque thème peuvent rester distinctes.
pub const fn shared_banks<const THEMES: usize, const ITEMS: usize>(
    first: usize,
    after: usize,
) -> [[u16; ITEMS]; THEMES] {
    assert!(THEMES > 0 && ITEMS > 0 && THEMES <= 256 && ITEMS <= 256);
    assert!(first <= after && after <= ITEMS);
    let common = after - first;
    let unique = ITEMS - common;
    let mut ids = [[0; ITEMS]; THEMES];
    let mut t = 0;
    while t < THEMES {
        let mut i = 0;
        while i < ITEMS {
            ids[t][i] = if i < first {
                t * unique + i
            } else if i < after {
                THEMES * unique + i - first
            } else {
                t * unique + i - common
            } as u16;
            i += 1;
        }
        t += 1;
    }
    ids
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn coverage() {
        let a = Layout::new(360448, 8, 16, 4, 20, 14);
        assert_eq!(a.end(), 524288);
        for t in 0..8 {
            for j in 0..256 {
                for k in 0..256 {
                    let key = a.key(j, k);
                    let view = (((j as usize) + 8) / 16) % 16;
                    let shift = k as usize / 64;
                    assert_eq!(a.start(t, key), a.column(t as usize, view, shift, 0));
                }
            }
        }
        for j in 0..8 * 64 * 20 {
            let start = a.base + j * a.pitch();
            assert_eq!(start >> 16, (start + 13) >> 16);
        }
    }
    #[test]
    fn wrap() {
        let a = Layout::new(0, 1, 16, 4, 20, 14);
        assert_eq!(a.key(247, 0), 60);
        assert_eq!(a.key(248, 0), 0);
        assert_eq!(a.key(65535, 65535), 3);
        assert_eq!(a.key(8, 64), 5);
        assert_eq!(Layout::new(0, 1, 1, 1, 1, 1).key(255, 255), 0);
    }
    #[test]
    #[should_panic]
    fn bank_overrun() {
        let _ = Layout::new(360464, 8, 16, 4, 20, 14);
    }
    #[test]
    #[should_panic]
    fn band_unaligned() {
        let _ = Layout::new(65535, 1, 1, 1, 1, 14);
    }
    #[test]
    fn only_common_ids_overlap() {
        let rows = shared_banks::<8, 64>(24, 44);
        let mut use_count = [0; 372];
        for row in rows {
            for id in row {
                use_count[id as usize] += 1;
            }
        }
        assert_eq!(use_count[..352], [1; 352]);
        assert_eq!(use_count[352..], [8; 20]);
        assert_eq!(shared_banks::<2, 2>(0, 2), [[0, 1], [0, 1]]);
        assert_eq!(shared_banks::<2, 2>(1, 1), [[0, 1], [2, 3]]);
    }
}

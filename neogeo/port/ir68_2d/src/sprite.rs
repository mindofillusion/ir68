//! Commandes SCB à zoom natif. Adresses VRAM en mots, pas 1.
//! Le pilote du jeu applique les commandes pendant sa fenêtre de transfert.
use crate::video::{
    bands::{Band, COLUMNS},
    clipping::{Object, Role},
    transfer,
};
use crate::{HEIGHT, TILE, WIDTH};

/// Même type et mêmes mots SCB1 pour les producteurs 2D et 3D.
pub use ir68_3d::scb1::Tile;

/// Réservation contiguë. Les numéros 0 et suivants non réservés restent au pilote.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Slots {
    first: u16,
    len: u16,
}
impl Slots {
    pub fn new(first: u16, len: u16) -> Option<Self> {
        if first == 0 || len == 0 || first.checked_add(len)? > COLUMNS {
            return None;
        }
        Some(Self { first, len })
    }
    pub fn first(self) -> u16 {
        self.first
    }
    pub fn count(self) -> u16 {
        self.len
    }
    pub fn hide(self, mut send: impl FnMut(u16, &[u16])) {
        static ZERO: [u16; 32] = [0; 32];
        let mut i = 0;
        while i < self.len {
            let n = (self.len - i).min(32);
            send(CONTROL[1] + self.first + i, &ZERO[..n as usize]);
            i += n;
        }
    }
}

/// Occupation des colonnes de sprites sur une page, sans allocation.
/// Une réservation refusée laisse tous les mots intacts. Le bit de la
/// colonne 0 reste libre pour le pilote. Voir [Slots::new] pour les bornes.
///
/// ```
/// use ir68_2d::sprite::{SlotMap, Slots};
/// let mut page = SlotMap::new();
/// page.reserve(Slots::new(16, 3).unwrap()).unwrap();
/// assert_eq!(page.reserve(Slots::new(14, 4).unwrap()), Err(16));
/// assert_eq!(page.reserve(Slots::new(14, 2).unwrap()), Ok(()));
/// page.clear();
/// assert_eq!(page.reserve(Slots::new(14, 4).unwrap()), Ok(()));
/// ```
#[repr(transparent)]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SlotMap {
    words: [u16; (COLUMNS as usize).div_ceil(16)],
}

impl SlotMap {
    /// Carte vide de 24 mots pour les 381 colonnes du moteur.
    pub const fn new() -> Self {
        Self { words: [0; (COLUMNS as usize).div_ceil(16)] }
    }

    /// Libère toutes les réservations de la page, sans accès aux ports.
    pub fn clear(&mut self) {
        self.words.fill(0);
    }

    /// Renvoie la première colonne déjà prise dans la plage demandée.
    #[inline(never)]
    pub fn conflict(&self, slots: Slots) -> Option<u16> {
        let last = slots.first + slots.len - 1;
        let first = (slots.first >> 4) as usize;
        let end = (last >> 4) as usize;
        let left = self.words[first] & (u16::MAX << (slots.first & 15));
        let right = u16::MAX >> (15 - (last & 15));
        if first == end {
            return first_column(first, left & right);
        }
        if left != 0 {
            return first_column(first, left);
        }
        self.following(first + 1, end, right)
    }

    // Isoler la boucle pour que LLVM 19 ne réutilise pas les indicateurs
    // d'une copie d'adresse à la place du test du mot courant.
    #[inline(never)]
    fn following(&self, mut i: usize, end: usize, right: u16) -> Option<u16> {
        while i < end {
            let bits = self.words[i];
            if bits != 0 {
                return first_column(i, bits);
            }
            i += 1;
        }
        first_column(end, self.words[end] & right)
    }

    /// Réserve la plage entière ou renvoie la première colonne en conflit.
    /// La vérification précède toute écriture, même à cheval sur deux mots.
    pub fn reserve(&mut self, slots: Slots) -> Result<(), u16> {
        if let Some(column) = self.conflict(slots) {
            return Err(column);
        }
        let last = slots.first + slots.len - 1;
        let first = (slots.first >> 4) as usize;
        let end = (last >> 4) as usize;
        let left = u16::MAX << (slots.first & 15);
        let right = u16::MAX >> (15 - (last & 15));
        if first == end {
            self.words[first] |= left & right;
        } else {
            self.words[first] |= left;
            let mut i = first + 1;
            while i < end {
                self.words[i] = u16::MAX;
                i += 1;
            }
            self.words[end] |= right;
        }
        Ok(())
    }
}

// Décaler le bit isolé évite le couple BTST dynamique et branche
// mal émis par LLVM 19 sur MC68000.
#[inline(never)]
fn first_column(word: usize, bits: u16) -> Option<u16> {
    if bits == 0 { return None; }
    let mut isolated = bits & bits.wrapping_neg();
    let mut column = (word as u16) << 4;
    while isolated > 1 {
        isolated >>= 1;
        column += 1;
    }
    Some(column)
}

/// Une colonne SCB1 de 1 à 16 tuiles.
pub struct Column {
    words: [u16; 32],
    len: u16,
}
impl Column {
    pub fn new(height: u8, mut at: impl FnMut(u8) -> Tile) -> Option<Self> {
        if !(1..=16).contains(&height) {
            return None;
        }
        let mut words = [0; 32];
        for i in 0..height {
            let start = i as usize * 2;
            words[start..start + 2].copy_from_slice(at(i).as_words());
        }
        Some(Self {
            words,
            len: height as u16 * 2,
        })
    }
    /// L'ancienne colonne doit correspondre au même emplacement et à la même page.
    pub fn changes(
        &self,
        slot: u16,
        old: Option<&Self>,
        gap: u16,
        mut send: impl FnMut(u16, &[u16]),
    ) -> Result<(), transfer::Error> {
        if Slots::new(slot, 1).is_none() {
            return Err(transfer::Error::Address);
        }
        let n = self.len as usize;
        let old = old.filter(|p| p.len >= self.len).map(|p| &p.words[..n]);
        transfer::changes(old, &self.words[..n], gap, |r| {
            let i = r.start as usize;
            send((slot << 6) + r.start, &self.words[i..i + r.len as usize]);
        })
    }
}

const ZOOM: u16 = 0x0fff;
/// Une seule table pour le décor, les acteurs, les salves et les effets.
#[inline]
pub(crate) fn native_zoom(count:usize) -> &'static [u16] {
    const CAP:usize = crate::video::bands::PER_LINE as usize;
    static WORDS:[u16;CAP] = [ZOOM;CAP];
    &WORDS[..count]
}

/// Colonnes autonomes, sans chaînage matériel. La carte et les sprites partagent
/// la même convention de coordonnées, y compris au bord supérieur.
#[inline]
pub(crate) fn x_word(x:i16) -> u16 { (x as u16) << 7 }
#[inline]
pub(crate) fn y_word(y:i16, rows:u8) -> u16 {
    (496u16.wrapping_sub(y as u16) << 7) | rows as u16
}

/// Bornes demi-ouvertes des colonnes qui recouvrent au moins un pixel.
/// Étendre avant de soustraire pour traiter également i16::MIN.
/// Garder la division en commun pour éviter la conversion booléen → index
/// de la version spécialisée à deux colonnes sur le 68000.
#[inline(never)]
pub(crate) fn horizontal(x:i16, columns:u16) -> (u16,u16) {
    let first = ((-(x as i32)).max(0) / TILE).min(columns as i32);
    let end = ((WIDTH - x as i32 + TILE - 1).max(0) / TILE).min(columns as i32);
    (first as u16, end as u16)
}

/// Sur m68k, ne pas intégrer la boucle à une fonction qui possède le
/// tableau sur la pile. L'adresse doit progresser à chaque écriture.
#[inline(never)]
fn control_words(mut value:u16, step:u16, words:&mut [u16]) -> u16 {
    for word in words {
        *word = value;
        value = value.wrapping_add(step);
    }
    value
}

/// X de colonnes voisines, avec retour naturel au bout de 512 pixels.
#[inline]
pub(crate) fn positions(x:u16, words:&mut [u16]) -> u16 {
    control_words(x,(TILE as u16)<<7,words)
}

#[inline]
pub(crate) fn repeat_word(value:u16, words:&mut [u16]) {
    control_words(value,0,words);
}

pub(crate) const CONTROL: [u16; 3] = [0x8000, 0x8200, 0x8400];

/// Le constructeur de Sprite borne chaque colonne à 16 tuiles.
/// Limiter la destination avant zip. Avec le tampon entier, LLVM 19
/// copiait 16 tuiles même pour une colonne d'une seule tuile.
#[inline(never)]
fn flatten<'b>(tiles: &[Tile], dst: &'b mut [u16;32]) -> &'b [u16] {
    let dst = &mut dst[..tiles.len()*2];
    for (pair,tile) in dst.chunks_exact_mut(2).zip(tiles) {
        pair.copy_from_slice(tile.as_words());
    }
    dst
}

/// Sprite multicolonne. Les tuiles sont stockées par colonne, du haut vers le bas.
#[derive(Clone, Copy)]
pub struct Sprite<'a> {
    tiles: &'a [Tile],
    slots: Slots,
    rows: u8,
}
impl<'a> Sprite<'a> {
    pub fn new(slots: Slots, rows: u8, tiles: &'a [Tile]) -> Option<Self> {
        if !(1..=16).contains(&rows) || tiles.len() != slots.len as usize * rows as usize {
            return None;
        }
        Some(Self { tiles, slots, rows })
    }
    pub fn band(&self, x: i16, y: i16, role: Role) -> Option<Band> {
        if x as i32 >= WIDTH || x as i32 + self.slots.len as i32 * TILE <= 0 {
            return None;
        }
        Band::new(Object::new(role, 1, 0, true), y, self.rows, self.slots.len)
    }
    /// Charger une pose dans ses emplacements avant de l'afficher.
    pub fn load(&self, send: impl FnMut(u16, &[u16])) -> Result<(), transfer::Error> {
        self.load_delta(None, 0, send)
    }
    fn load_delta(&self, old: Option<&Self>, gap:u16, mut send: impl FnMut(u16, &[u16]))
        -> Result<(), transfer::Error>
    {
        let old = old.filter(|s| s.rows == self.rows && s.slots == self.slots);
        let size = self.rows as usize;
        let mut current = [0; 32];
        let mut prev = old.map(|s| s.tiles.chunks(size));
        let mut at = self.slots.first << 6;
        for col in self.tiles.chunks(size) {
            let before = prev.as_mut().and_then(|it| it.next());
            if before != Some(col) {
                let words = flatten(col, &mut current);
                if let Some(prior) = before {
                    // Lire l'ancienne pose dans l'atlas sans l'aplatir sur la pile.
                    transfer::changes_by(words.len(),gap,
                        |i| prior[i>>1].as_words()[i&1]!=words[i], |run| {
                        let j = run.start as usize;
                        send(at + run.start, &words[j..j + run.len as usize]);
                    })?;
                } else {
                    send(at,words);
                }
            }
            at += 64;
        }
        Ok(())
    }
    /// Masquer les colonnes hors champ pour empêcher leur retour par rebouclage.
    pub fn place(&self, x: i16, y: i16, send: impl FnMut(u16, &[u16])) {
        self.position(x, y).publish(self.slots, None, send);
    }
    pub(crate) fn coverage(&self, x: i16, y: i16) -> (u16,u16) {
        let p = self.position(x,y);
        (p.end - p.first, self.rows as u16 * TILE as u16)
    }
    fn position(&self, x: i16, y: i16) -> Position {
        let (first,end) = horizontal(x,self.slots.len);
        if first >= end || y as i32 >= HEIGHT || y as i32 <= -(self.rows as i32 * TILE) {
            return Position::HIDDEN
        }
        Position { x, vertical: y_word(y,self.rows), first, end }
    }
}

#[derive(Clone,Copy,PartialEq,Eq)]
struct Position {
    x: i16,
    vertical: u16,
    first: u16,
    end: u16,
}
impl Position {
    const HIDDEN: Self = Self { x: 0, vertical: 0, first: 0, end: 0 };
    fn publish(self, slots: Slots, old: Option<Self>, mut send: impl FnMut(u16,&[u16])) {
        if old == Some(self) { return }
        // Retirer seulement les colonnes désormais cachées. Au premier appel
        // toute la réservation est inconnue, y compris les deux marges.
        let (lo,hi) = old.map_or((0,slots.len), |p| (p.first,p.end));
        let mut hide = |a:u16,b:u16| {
            if a < b { Slots {first:slots.first+a,len:b-a}.hide(&mut send) }
        };
        hide(lo,hi.min(self.first));
        hide(lo.max(self.end),hi);
        if self.first == self.end { return }
        // Au plus vingt tuiles entières et une tuile de bord.
        let mut words = [0u16; crate::map::COLS as usize];
        let n = (self.end - self.first) as usize;
        let addr = slots.first + self.first;
        let entering = self.first < lo || self.end > hi;
        if old.is_none() || entering {
            send(CONTROL[0]+addr,native_zoom(n));
        }
        if entering || old.is_none_or(|p| p.x != self.x) {
            let x = self.x as i32 + self.first as i32 * TILE;
            positions(x_word(x as i16), &mut words[..n]);
            send(CONTROL[2]+addr,&words[..n]);
        }
        if entering || old.is_none_or(|p| p.vertical != self.vertical) {
            repeat_word(self.vertical,&mut words[..n]);
            send(CONTROL[1]+addr,&words[..n]);
        }
    }
}

/// Réservation exclusive sur une page physique. Les poses sont empruntées
/// à l'atlas. Invalider après toute écriture extérieure ou transfert interrompu.
#[derive(Clone)]
pub struct Actor<'a> {
    pub(crate) slots: Slots,
    loaded: Option<Sprite<'a>>,
    position: Option<Position>,
}
impl<'a> Actor<'a> {
    pub fn new(slots: Slots) -> Self {
        Self { slots, loaded: None, position: None }
    }
    pub fn invalidate(&mut self) {
        self.loaded = None;
        self.position = None;
    }
    pub fn hide(&mut self, send: impl FnMut(u16,&[u16])) {
        Position::HIDDEN.publish(self.slots,self.position,send);
        self.position = Some(Position::HIDDEN);
    }
    /// Les tuiles d'une pose entièrement hors champ ne sont pas chargées.
    pub fn show(&mut self, sprite: Sprite<'a>, x: i16, y: i16,
                send: impl FnMut(u16,&[u16])) -> Result<(),transfer::Error> {
        self.show_gap(sprite,x,y,0,send)
    }
    /// Renvoyer au plus gap mots inchangés entre deux modifications d'une
    /// colonne. L'historique appartient à une seule page physique.
    pub fn show_gap(&mut self, sprite: Sprite<'a>, x:i16, y:i16, gap:u16,
                    mut send:impl FnMut(u16,&[u16])) -> Result<(),transfer::Error> {
        if sprite.slots != self.slots { return Err(transfer::Error::Address) }
        let next = sprite.position(x,y);
        if next != Position::HIDDEN &&
           self.loaded.as_ref().is_none_or(|s| !core::ptr::eq(s.tiles,sprite.tiles)) {
            sprite.load_delta(self.loaded.as_ref(),gap,&mut send)?;
            self.loaded = Some(sprite);
        }
        next.publish(self.slots,self.position,send);
        self.position = Some(next);
        Ok(())
    }
}

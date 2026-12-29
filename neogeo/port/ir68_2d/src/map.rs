//! Cartes immuables empruntées, caméra Q8 et défilement par colonnes tournantes.
use crate::{
    sprite::{x_word, y_word, positions, repeat_word, Slots, Tile, CONTROL, native_zoom},
    video::{
        bands::Band,
        clipping::{Object, Role},
        transfer,
    },
    HEIGHT, ONE, TILE, WIDTH,
};
#[derive(Clone, Copy)]
pub struct Grid<'a, T> {
    width: u16,
    height: u16,
    data: &'a [T],
}
impl<'a, T> Grid<'a, T> {
    pub fn new(width: u16, height: u16, data: &'a [T]) -> Option<Self> {
        if width == 0
            || height == 0
            || data.len() != (width as usize).checked_mul(height as usize)?
        {
            return None;
        }
        Some(Self {
            width,
            height,
            data,
        })
    }
    pub fn get(&self, x: i32, y: i32) -> Option<&'a T> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return None;
        }
        self.data.get(y as usize * self.width as usize + x as usize)
    }
    /// Une seule multiplication pour toute une ligne, y compris au bord.
    pub fn row(&self, y: i32) -> Option<&'a [T]> {
        if y < 0 || y >= self.height as i32 { return None }
        let width = self.width as usize;
        let start = y as usize * width;
        self.data.get(start..start + width)
    }
    /// Début de la première ligne lisible, ou fin de carte sous la grille.
    #[inline(never)]
    fn row_start(&self, y:i32) -> usize {
        if y <= 0 { return 0 }
        if y >= self.height as i32 { return self.data.len() }
        y as usize * self.width as usize
    }

    pub fn pixels(&self) -> [i32; 2] {
        [self.width as i32 * TILE, self.height as i32 * TILE]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Camera {
    pub(crate) q8: [i32; 2],
}
impl Camera {
    /// Centre la vue sur la cible Q8, dans les limites de la carte.
    pub fn focus<T>(&mut self, world: &Grid<'_, T>, target: [i32; 2]) {
        self.focus_at(world, target, [(WIDTH / 2) as u16, (HEIGHT / 2) as u16]);
    }

    /// Positionne une cible en Q8 à une ancre exprimée en pixels écran.
    /// Chaque axe reste dans la grille. Un axe plus petit que la fenêtre
    /// reste à zéro, indépendamment de la cible.
    pub fn focus_at<T>(&mut self, world: &Grid<'_, T>, target: [i32; 2], anchor: [u16; 2]) {
        *self = Self::anchored(world.pixels(), target, anchor);
    }
    pub(crate) fn anchored(size:[i32;2], target:[i32;2], anchor:[u16;2]) -> Self {
        #[inline(never)]
        fn axis(extent: i32, screen: i32, target: i32, anchor: u16) -> i32 {
            let origin = anchor as i32 * ONE;
            if extent <= screen || target <= origin { return 0; }
            let maximum = (extent - screen) * ONE;
            (target - origin).min(maximum)
        }
        Self { q8: [
            axis(size[0], WIDTH, target[0], anchor[0]),
            axis(size[1], HEIGHT, target[1], anchor[1]),
        ] }
    }
    /// Origine de la fenêtre en pixels entiers, arrondie vers le bas.
    pub fn pixels(self) -> [i32; 2] {
        [self.q8[0] >> 8, self.q8[1] >> 8]
    }
    /// 0 fixe, 128 demi-vitesse, 256 vitesse normale. Produit décomposé
    /// pour préserver le signe et la fraction sans multiplication 64 bits.
    /// Le résultat en pixels est arrondi vers le bas, même à vitesse négative.
    pub fn layer(self, ratio: [i16; 2]) -> [i32; 2] {
        #[inline(never)]
        fn axis(v: i32, r: i16) -> i32 {
            match r {
                0 => 0,
                64 => v >> 10,
                128 => v >> 9,
                256 => v >> 8,
                _ => {
                    // Décomposition avec reste signé. La grille borne v à 28 bits.
                    let high = ((v + 32768) >> 16) as i16;
                    crate::fixed::ir68_wide(high,r) +
                        (crate::fixed::ir68_wide(v as i16,r) >> 16)
                }
            }
        }
        [axis(self.q8[0], ratio[0]), axis(self.q8[1], ratio[1])]
    }
}

pub const COLS: u16 = (WIDTH / TILE + 1) as u16;
pub const ROWS: u8 = (HEIGHT / TILE + 1) as u8;

/// Mots des deux transferts au pas 64. Les deux parties d'une ligne
/// traversant la fin de l'anneau sont préparées avant l'envoi.
#[derive(Default)]
struct RowWords {
    ids: [u16; COLS as usize],
    attrs: [u16; COLS as usize],
}

impl RowWords {
    /// L'adresse source dépend du début du morceau, tout comme l'adresse VRAM.
    #[inline(never)]
    fn publish(&self, base:u16, lo:usize, hi:usize, send:&mut impl FnMut(u16,u16,&[u16])) {
        let at = base + ((lo as u16) << 6);
        send(at,64,&self.ids[lo..hi]);
        send(at+1,64,&self.attrs[lo..hi]);
    }

    /// La plage de destination ne traverse jamais la fin de l'anneau.
    #[inline(never)]
    fn span(&mut self, row:&[Tile], edge:Tile, x:i32, dest:usize, count:usize) {
        let ids = &mut self.ids[dest..dest+count];
        let attrs = &mut self.attrs[dest..dest+count];
        // Les deux tranches sont bornées avant la boucle de copie.
        if let Some(src) = row.get(x as usize..).and_then(|tail| tail.get(..count)) {
            for i in 0..count {
                [ids[i], attrs[i]] = src[i].words();
            }
            return;
        }
        // Au bord, isoler la sélection. Sur LLVM 19 m68k, le rabattement
        // dans la boucle peut écraser la retenue avant le branchement.
        #[inline(never)]
        fn select(row: &[Tile], edge: Tile, at: i32) -> Tile {
            if let Some(tile) = row.get(at as usize) { *tile } else { edge }
        }
        // La grille contient au plus 65535 colonnes. Après i32::MAX,
        // les positions repliées restent hors de la ligne.
        for i in 0..count {
            [ids[i], attrs[i]] = select(row, edge, x.wrapping_add(i as i32)).words();
        }
    }
}

/// Le backend m68k doit conserver le décalage de la partie après la tête.
#[inline(never)]
fn ring_positions(xs:&mut [u16; COLS as usize], head:u16, start:u16) {
    let (before,after) = xs.split_at_mut(head as usize);
    let next = positions(start,after);
    positions(next,before);
}

/// Une instance par plan et par page. La tuile de bord est fournie par le jeu.
#[derive(Clone)]
pub struct Layer<'a> {
    grid: Grid<'a, Tile>,
    edge: Tile,
    pub(crate) slots: Slots,
    last: Option<[i32; 2]>,
    head: u16,
}
impl<'a> Layer<'a> {
    pub fn new(grid: Grid<'a, Tile>, edge: Tile, first: u16) -> Option<Self> {
        Some(Self {
            grid,
            edge,
            slots: Slots::new(first, COLS)?,
            last: None,
            head: 0,
        })
    }
    pub fn invalidate(&mut self) {
        self.last = None;
        self.head = 0;
    }
    pub fn hide(&mut self, send: impl FnMut(u16, &[u16])) {
        self.slots.hide(send);
        self.invalidate();
    }
    pub fn band(&self) -> Band {
        Band::new(Object::new(Role::Important, 1, 0, true), 0, ROWS, COLS).unwrap()
    }
    /// Nombre de colonnes SCB1 touchées, y compris les mises à jour partielles.
    /// Pas VRAM 1. Une instance et une réservation distinctes par page.
    pub fn draw(
        &mut self,
        origin: [i32; 2],
        mut send: impl FnMut(u16, &[u16]),
    ) -> Result<u16, transfer::Error> {
        Ok(self
            .render(origin, false, |addr, _, words| send(addr, words))
            .columns)
    }

    /// Variante avec pas VRAM explicite. Le pilote écrit (adresse, pas, mots)
    /// et doit remettre le pas à 1 en fin de transfert.
    pub fn draw_strided(
        &mut self,
        origin: [i32; 2],
        send: impl FnMut(u16, u16, &[u16]),
    ) -> Traffic {
        self.render(origin, true, send)
    }

    /// Copie la partie verticale déjà découpée aux limites de la carte.
    /// Une colonne de bord réinitialise aussi la partie utile du tampon.
    #[inline(never)]
    fn column_words(&self, base:usize, x:i32, dst:&mut [[u16;2]]) {
        let width = self.grid.width as usize;
        if x as usize >= width {
            dst.fill(self.edge.words());
            return;
        }
        let mut at = base + x as usize;
        let mut i = 0u16;
        while (i as usize) < dst.len() {
            dst[i as usize] = self.grid.data[at].words();
            at += width;
            i += 1;
        }
    }

    /// Réserver un plan distinct qui restera masqué pendant le chargement.
    pub fn preload(mut self,origin:[i32;2]) -> Preload<'a> {
        self.invalidate();
        Preload { layer:self,origin,next:0,visible:false }
    }

    /// Colonnes consécutives du monde couvrant les mêmes lignes.
    /// offset est relatif au premier emplacement de cette page.
    #[inline]
    fn columns(&self, offset:u16, x:i32, from:i32, lines:u8, count:u16,
               send:&mut impl FnMut(u16,u16,&[u16])) {
        let mut pairs = [[0;2]; ROWS as usize];
        self.write_columns(offset,x,from,count,&mut pairs[..lines as usize],send);
    }

    /// Garder le tampon emprunté à la frontière de cette fonction.
    /// Le backend m68k peut perdre les décalages dynamiques sur la pile.
    #[inline(never)]
    fn write_columns(&self, mut offset:u16, x:i32, from:i32, count:u16,
                     window:&mut [[u16;2]], send:&mut impl FnMut(u16,u16,&[u16])) {
        let lines = window.len() as u8;
        let n = lines as i32;
        let lo = (-from).clamp(0,n) as usize;
        let hi = (self.grid.height as i32-from).clamp(0,n) as usize;
        let base = self.grid.row_start(from);
        let row = from as u16 & 31;
        let split = (32-row).min(lines as u16) as usize * 2;
        let first = self.slots.first();
        // Les bords haut et bas sont identiques dans toute la bande.
        if lo != 0 { window[..lo].fill(self.edge.words()); }
        if hi != window.len() { window[hi..].fill(self.edge.words()); }
        for i in 0..count {
            if lo < hi {
                self.column_words(base,x+i as i32,&mut window[lo..hi]);
            }
            let address = (first+offset)<<6;
            let (top,bottom) = window.as_flattened().split_at(split);
            send(address+row*2,1,top);
            if !bottom.is_empty() { send(address,1,bottom); }
            offset += 1;
            if offset == COLS { offset = 0; }
        }
    }

    fn render(
        &mut self,
        origin: [i32; 2],
        strided: bool,
        mut output: impl FnMut(u16, u16, &[u16]),
    ) -> Traffic {
        let mut stats = Traffic::default();
        if self.last == Some(origin) {
            return stats;
        }
        let mut send = |addr, step, words: &[u16]| {
            stats.words += words.len() as u16;
            stats.runs += 1;
            output(addr, step, words);
        };
        let [x, y] = origin;
        let left = x >> 4;
        let top = y >> 4;
        let first = self.slots.first();
        let init = self.last.is_none();
        let [prev_x, prev_y] = self.last.unwrap_or(origin);
        let dx = left - (prev_x >> 4);
        let dy = top - (prev_y >> 4);
        let full = init || dx.abs() >= COLS as i32 || dy.abs() >= ROWS as i32;
        let head = if full { 0 } else { wrap(self.head as i32 + dx) };
        // À zoom natif, les 32 positions SCB1 forment un anneau de 512 pixels.
        // Seule la fenêtre de 15 lignes est alimentée. Une translation fine
        // ne parcourt aucune cellule de la carte.
        // Les colonnes entrantes sont chargées en entier, une seule fois.
        // Dans la partie commune, choisir le sens qui ouvre le moins de séries.
        let overlap = COLS as i32 - dx.abs();
        let start = (-dx).max(0);
        let ring = if full { 0 } else { wrap(head as i32 + start) as i32 };
        let split = ring + overlap > COLS as i32;
        let cost = if dx != 0 && split { 4 } else { 2 };
        let by_row = !full && strided && dy != 0 && dy.abs() * cost < overlap;
        if by_row {
            let from = if dy > 0 { top + ROWS as i32 - dy } else { top };
            let mut words = RowWords::default();
            let x0 = left + start;
            let first_span = overlap.min(COLS as i32 - ring);
            let width = self.grid.width as usize;
            // Une adresse de départ pour le groupe entier. Les lignes
            // négatives ne consomment aucune cellule de la carte.
            let begin = self.grid.row_start(from);
            let mut rows = &self.grid.data[begin..];
            for r in from..from + dy.abs() {
                let row = if r < 0 || rows.is_empty() {
                    &[][..]
                } else {
                    let (current,tail) = rows.split_at(width);
                    rows = tail;
                    current
                };
                words.span(row,self.edge,x0,ring as usize,first_span as usize);
                if split {
                    words.span(row,self.edge,x0+first_span,0,(overlap-first_span) as usize);
                }
                let base = (first << 6) + 2 * (r as u16 & 31);
                let mut stripe = |lo,hi| words.publish(base,lo,hi,&mut send);
                if dx == 0 {
                    stripe(0, COLS as usize);
                } else {
                    let end = ring + overlap;
                    stripe(ring as usize, end.min(COLS as i32) as usize);
                    if split { stripe(0, (end - COLS as i32) as usize) }
                }
            }
            stats.columns = overlap as u16;
        }
        if full {
            self.columns(0,left,top,ROWS,COLS,&mut send);
            stats.columns = COLS;
        } else {
            // Parcours logique gauche-droite, même pour une diagonale.
            // Le coin est compris une seule fois dans les colonnes neuves.
            let added = dx.abs() as u16;
            if dx < 0 {
                self.columns(head,left,top,ROWS,added,&mut send);
            }
            if !by_row && dy != 0 {
                let from = if dy > 0 { top + ROWS as i32 - dy } else { top };
                self.columns(ring as u16,left+start,from,dy.abs() as u8,
                             overlap as u16,&mut send);
                stats.columns = overlap as u16;
            }
            if dx > 0 {
                self.columns(wrap(head as i32+overlap),left+overlap,top,ROWS,added,&mut send);
            }
            stats.columns += added;
        }
        if init {
            send(CONTROL[0] + first, 1, native_zoom(COLS as usize));
        }
        let change_x = init || self.head != head || (prev_x & 15) != (x & 15);
        let change_y = init || (prev_y & 511) != (y & 511);
        if change_x || change_y {
            let mut words = [0; COLS as usize];
            if change_x {
                ring_positions(&mut words,head,x_word(-((x & 15) as i16)));
                send(CONTROL[2] + first, 1, &words);
            }
            if change_y {
                repeat_word(y_word(-((y & 511) as i16),32),&mut words);
                send(CONTROL[1] + first, 1, &words);
            }
        }
        self.head = head;
        self.last = Some(origin);
        stats
    }
}
/// Charge réelle des commandes émises, hors adresses et registres de pas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Traffic {
    pub columns: u16,
    pub words: u16,
    pub runs: u16,
}

#[inline(always)]
fn wrap(i: i32) -> u16 {
    (if i < 0 {
        i + COLS as i32
    } else if i >= COLS as i32 {
        i - COLS as i32
    } else {
        i
    }) as u16
}

/// Chargement progressif d'un plan dans des emplacements distincts.
/// Les méthodes d'émission passent par Canvas pour profiter du brouillon.
#[derive(Clone)]
pub struct Preload<'a> {
    layer: Layer<'a>,
    origin: [i32;2],
    next: u16,
    visible: bool,
}

// Une différence de deux u16 tient dans [-65535,65535]. Dans le résultat
// modulo 2^32, le mot haut vaut donc 0 ou 0xffff selon l'emprunt. Utiliser
// directement ce masque dans la rlib évite les sélections erronées du
// backend m68k de LLVM 19, hors du pilote d'assemblage des scènes.
#[inline(always)]
fn deduct(a: u16, b: u16) -> u16 {
    let diff = (a as u32).wrapping_sub(b as u32);
    (diff as u16) & !((diff >> 16) as u16)
}

#[inline(always)]
fn lesser(a: u16, b: u16) -> u16 {
    let borrow = ((a as u32).wrapping_sub(b as u32) >> 16) as u16;
    b ^ ((a ^ b) & borrow)
}

impl<'a> Preload<'a> {
    pub(crate) fn slots(&self) -> Slots { self.layer.slots }

    pub fn remaining(&self) -> u16 { COLS - self.next }
    pub fn visible(&self) -> bool { self.visible }

    /// Seule une activation déjà publiée permet de reprendre le défilement.
    pub fn finish(self) -> Result<Layer<'a>,Self> {
        if self.visible { Ok(self.layer) } else { Err(self) }
    }

    /// Une reprise par draw_strided reconstruira le plan intégralement.
    /// Ne modifie pas les ports. Les emplacements ne sont pas libérés.
    pub fn cancel(mut self) -> Layer<'a> {
        self.layer.invalidate();
        self.layer
    }

    // next parcourt 0..=21. Seule la tranche initiale inclut le masquage.
    #[inline(always)]
    fn first_cost(&self) -> u16 {
        (32 - self.next) >> 5
    }

    // Le dernier rang inclus appartient à la page suivante dès le rang 32.
    // Les quinze lignes de la fenêtre imposent donc un décalage de 0 ou 1.
    #[inline(always)]
    fn split_cost(&self) -> u16 {
        (((self.origin[1] >> 4) as u16 & 31) + ROWS as u16 - 1) >> 5
    }

    /// Décompte exact des opérations du prochain Canvas::preload.
    /// Une première colonne demande 53 mots et quatre séries au minimum.
    /// Le franchissement de la ligne 31 ajoute une série par colonne.
    /// Une tranche non vide utilise le pas 1 pour toutes ses commandes.
    pub fn traffic(&self,columns:u16) -> Traffic {
        let n = lesser(columns, self.remaining());
        if n == 0 { return Traffic::default() }
        let mask = self.first_cost();
        Traffic {
            columns:n,
            words:n*(2*ROWS as u16+2) + mask*COLS,
            runs:(n << self.split_cost()) + 2 + mask,
        }
    }

    /// Nombre maximal de colonnes entières admissibles dans les deux budgets.
    /// Une capacité insuffisante ou un plan terminé donne zéro. Pour connaître
    /// les coûts de la tranche retenue, passer son nombre de colonnes à
    /// [Self::traffic].
    /// Les temps CPU et vidéo de la scène restent à contrôler par schedule.
    pub fn batch(&self,words:u16,runs:u16) -> u16 {
        const _: () = assert!(2*ROWS as u16+2 == 32 && COLS <= 32);
        let mask = self.first_cost();
        let room = deduct(words, mask*COLS) >> 5;
        let series = deduct(runs, 2+mask) >> self.split_cost();
        lesser(lesser(room, series), self.remaining())
    }

    pub(crate) fn stage(&mut self,columns:u16,mut send:impl FnMut(u16,u16,&[u16])) {
        let n = columns.min(self.remaining());
        if n == 0 { return }
        let [x,y] = self.origin;
        let first = self.layer.slots.first();
        if self.next==0 { self.layer.slots.hide(|a,d|send(a,1,d)) }
        let begin = first + self.next;
        let mut xs = [0u16; COLS as usize];
        let h = x_word(self.next as i16*TILE as i16 - (x&15) as i16);
        self.layer.columns(self.next,(x>>4)+self.next as i32,y>>4,ROWS,n,&mut send);
        positions(h,&mut xs[..n as usize]);
        send(CONTROL[0]+begin,1,native_zoom(n as usize));
        send(CONTROL[2]+begin,1,&xs[..n as usize]);
        self.next += n;
    }

    pub(crate) fn activate(&mut self,mut send:impl FnMut(u16,u16,&[u16])) {
        let y = self.origin[1];
        let vertical = y_word(-((y&511) as i16),32);
        let mut words = [0; COLS as usize];
        repeat_word(vertical,&mut words);
        send(CONTROL[1]+self.layer.slots.first(),1,&words);
        self.layer.last = Some(self.origin);
        self.layer.head = 0;
        self.visible = true;
    }
}

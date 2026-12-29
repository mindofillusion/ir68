//! Tirs 16 × 16 de même apparence et groupes animés de sprites 32 × 32.
//! Une instance par réservation physique. Pas VRAM en mots.
use crate::{
    pool::Pool,
    sprite::{horizontal, x_word, y_word, native_zoom, repeat_word, Slots, Tile, CONTROL},
    video::bands::PER_LINE,
    HEIGHT, TILE, WIDTH,
};

#[inline(always)]
fn on_screen<const EDGE:i32>([x,y]: [i16;2]) -> bool {
    x as i32 > -EDGE && (x as i32) < WIDTH &&
    y as i32 > -EDGE && (y as i32) < HEIGHT
}

/// Un registre contient au plus 96 mots. Les écritures arrivent dans
/// l'ordre croissant. Le mode fractionné mémorise le plus grand trou.
#[derive(Clone,Copy,Default)]
struct Span<const SPLIT:bool> {
    start:u16,
    end:u16,
    cut:u16,
    gap:u16,
}
impl<const SPLIT:bool> Span<SPLIT> {
    #[inline(always)]
    fn put(&mut self, data:&mut [u16], i:usize, word:u16, force:bool) {
        if force || data[i]!=word {
            data[i]=word;
            let at=i as u16;
            if self.end==0 {
                self.start=at;
            } else if SPLIT && at-self.end>self.gap {
                self.cut=self.end;
                self.gap=at-self.end;
            }
            self.end=at+1;
        }
    }

    fn publish<const STEP:u16>(&self, port:u16, data:&[u16], keep:u16,
                               send:&mut impl FnMut(u16,u16,&[u16])) {
        if self.end==0 { return }
        let mut start=self.start;
        if SPLIT && self.gap>keep {
            send(port+start*STEP,STEP,&data[start as usize..self.cut as usize]);
            start=self.cut+self.gap;
        }
        send(port+start*STEP,STEP,&data[start as usize..self.end as usize]);
    }
}

/// Le demi-mot haut compare les numéros, le bas compare les attributs.
/// Garder les différences brutes sans transformer deux booléens en masque.
#[inline(never)]
fn pattern_delta(previous:Option<Tile>, tile:Tile) -> u32 {
    let Some(old)=previous else { return u32::MAX };
    let [a,b]=old.words();
    let [c,d]=tile.words();
    ((a^c) as u32)<<16 | (b^d) as u32
}

#[derive(Clone)]
pub struct Volley<const N: usize> {
    pub(crate) slots: Slots,
    tile: Option<Tile>,
    active: usize,
    x: [u16;N],
    y: [u16;N],
}

impl<const N: usize> Volley<N> {
    /// Le plafond global par ligne doit aussi tenir compte des autres groupes.
    pub fn new(first: u16) -> Option<Self> {
        if N == 0 || N > PER_LINE as usize { return None }
        Some(Self {
            slots: Slots::new(first, N as u16)?,
            tile: None,
            active: 0,
            x: [0;N],
            y: [0;N],
        })
    }

    /// Après réutilisation des emplacements ou interruption d'un transfert.
    pub fn invalidate(&mut self) {
        self.tile = None;
        self.active = 0;
    }

    /// Réserver le motif et le zoom sur toute la page. Deux séries au pas 64
    /// suffisent pour écrire les deux mots de chaque tuile, même si N > 32.
    fn pattern(&mut self, tile: Tile, send: &mut impl FnMut(u16,u16,&[u16])) {
        let first = self.slots.first();
        let base = first << 6;
        let init = self.tile.is_none();
        let delta = pattern_delta(self.tile,tile);
        let [id,attr] = tile.words();
        let mut words = [0;N];
        // Deux registres distincts. Aucune boucle sur une paire locale.
        if delta >> 16 != 0 {
            repeat_word(id,&mut words);
            send(base,64,&words);
        }
        if delta as u16 != 0 {
            repeat_word(attr,&mut words);
            send(base+1,64,&words);
        }
        if init {
            send(CONTROL[0]+first,1,native_zoom(N));
        }
        self.tile = Some(tile);
    }

    /// Position du coin haut gauche en pixels. Renvoie le nombre de tirs
    /// visibles. Le pilote rétablit le pas 1 après le dernier rappel.
    pub fn draw<T>(&mut self, shots: &Pool<T,N>, tile: Tile,
                   screen: impl FnMut(&T) -> [i16;2],
                   send: impl FnMut(u16,u16,&[u16])) -> u16 {
        self.render::<T,false>(shots,tile,screen,0,|_|{},send)
    }

    /// Deux plages au plus par axe. Sauter le plus grand trou s'il
    /// contient strictement plus de keep mots inchangés.
    pub fn draw_split<T>(&mut self, shots:&Pool<T,N>, tile:Tile,
        screen:impl FnMut(&T)->[i16;2], keep:u16,
        send:impl FnMut(u16,u16,&[u16])) -> u16 {
        self.render::<T,true>(shots,tile,screen,keep,|_|{},send)
    }

    pub(crate) fn render<T,const SPLIT:bool>(&mut self, shots: &Pool<T,N>, tile: Tile,
                   mut screen: impl FnMut(&T) -> [i16;2], keep:u16,
                   mut line: impl FnMut(i16),
                   mut send: impl FnMut(u16,u16,&[u16])) -> u16 {
        let first = self.slots.first();
        let init = self.tile.is_none();
        let mut xs = Span::<SPLIT>::default();
        let mut ys = Span::<SPLIT>::default();
        let mut visible = 0;
        for shot in shots.iter() {
            let [x,y] = screen(shot);
            if !on_screen::<TILE>([x,y]) { continue }
            line(y);
            let v = y_word(y,1);
            let h = x_word(x);
            xs.put(&mut self.x, visible, h, init || visible >= self.active);
            ys.put(&mut self.y, visible, v, init);
            visible += 1;
        }
        // Un emplacement caché garde son X. Seule la hauteur doit être nulle.
        for i in visible..if init { N } else { self.active } {
            ys.put(&mut self.y,i,0,init);
        }
        if self.tile != Some(tile) { self.pattern(tile,&mut send) }
        xs.publish::<1>(CONTROL[2]+first, &self.x, keep, &mut send);
        ys.publish::<1>(CONTROL[1]+first, &self.y, keep, &mut send);
        self.active = visible;
        visible as u16
    }
}

/// Quatre tuiles dans l'ordre de Sprite, colonne gauche puis droite,
/// du haut vers le bas. Une pose et une palette libres pour chaque effet.
#[derive(Clone,Copy,Debug)]
pub struct Quad<'a> {
    pub xy: [i16;2],
    pub tiles: &'a [Tile;4],
}

/// Six intervalles indépendants. L'état vide est intégralement nul.
#[derive(Default)]
struct QuadChanges<const SPLIT:bool> {
    used:usize,
    upper_id:Span<SPLIT>,
    upper_attr:Span<SPLIT>,
    lower_id:Span<SPLIT>,
    lower_attr:Span<SPLIT>,
    xs:Span<SPLIT>,
    ys:Span<SPLIT>,
}

/// Historique de N effets sur une page physique. Chaque série SCB1
/// traverse les colonnes au pas 64. Aucun pointeur de pose à conserver.
#[derive(Clone)]
pub struct Quads<const N:usize> {
    pub(crate) slots: Slots,
    initialized: bool,
    active: usize,
    words: [[[u16;2];N];4],
    x: [[u16;2];N],
    y: [[u16;2];N],
}

impl<const N:usize> Quads<N> {
    /// N est la capacité réservée, même pour les objets hors champ.
    pub fn new(first:u16) -> Option<Self> {
        if N == 0 || N > PER_LINE as usize / 2 { return None }
        Some(Self {
            slots:Slots::new(first,(2*N) as u16)?,
            initialized:false, active:0,
            words:[[[0;2];N];4], x:[[0;2];N], y:[[0;2];N],
        })
    }

    pub fn invalidate(&mut self) {
        self.initialized = false;
        self.active = 0;
    }

    /// Renvoie le nombre d'effets visibles. Le pilote termine au pas 1.
    pub fn draw(&mut self, items:&Pool<Quad<'_>,N>,
                send:impl FnMut(u16,u16,&[u16])) -> u16 {
        self.render::<false>(items,0,|_,_|{},send)
    }

    /// Deux plages au plus par registre SCB, y compris au pas 64.
    pub fn draw_split(&mut self, items:&Pool<Quad<'_>,N>, keep:u16,
                      send:impl FnMut(u16,u16,&[u16])) -> u16 {
        self.render::<true>(items,keep,|_,_|{},send)
    }

    pub(crate) fn render<const SPLIT:bool>(&mut self, items:&Pool<Quad<'_>,N>, keep:u16,
                         line:impl FnMut(i16,u16),
                         mut send:impl FnMut(u16,u16,&[u16])) -> u16 {
        let first = self.slots.first();
        let init = !self.initialized;
        let mut changes = QuadChanges::<SPLIT>::default();
        let visible = self.collect(items,&mut changes,line);
        let mut upload = |part:usize, span:&Span<SPLIT>| {
            span.publish::<64>((first<<6)+part as u16,
                                self.words[part].as_flattened(),keep,&mut send);
        };
        upload(0,&changes.upper_id);
        upload(1,&changes.upper_attr);
        upload(2,&changes.lower_id);
        upload(3,&changes.lower_attr);
        if init {
            send(CONTROL[0]+first,1,native_zoom(2*N));
        }
        changes.xs.publish::<1>(CONTROL[2]+first,self.x.as_flattened(),keep,&mut send);
        changes.ys.publish::<1>(CONTROL[1]+first,self.y.as_flattened(),keep,&mut send);
        self.active = changes.used;
        self.initialized = true;
        visible
    }

    /// Les descripteurs sont empruntés au lieu d'indexer un tableau local.
    /// Leur collecte est indépendante du pilote de sortie.
    #[inline(never)]
    fn collect<const SPLIT:bool>(&mut self, items:&Pool<Quad<'_>,N>,
                                 changes:&mut QuadChanges<SPLIT>,
                                 mut line:impl FnMut(i16,u16)) -> u16 {
        let init = !self.initialized;
        let QuadChanges { upper_id,upper_attr,lower_id,lower_attr,xs,ys,.. } = changes;
        let mut used = 0;
        let mut visible = 0;
        for q in items.iter() {
            if !on_screen::<{2*TILE}>(q.xy) { continue }
            let [x,y] = q.xy;
            let (left,end) = horizontal(x,2);
            line(y,end-left);
            visible += 1;
            // Une colonne entièrement hors champ ne prend aucune place dans
            // le préfixe visible. Les deux colonnes conservent leur ordre.
            let v = y_word(y,2);
            let mut h = x_word(x + (left as i16)*TILE as i16);
            for col in left as usize..end as usize {
                let fresh = used >= self.active;
                let [a,b] = q.tiles[col*2].words();
                let [c,d] = q.tiles[col*2+1].words();
                upper_id.put(self.words[0].as_flattened_mut(),used,a,fresh);
                upper_attr.put(self.words[1].as_flattened_mut(),used,b,fresh);
                lower_id.put(self.words[2].as_flattened_mut(),used,c,fresh);
                lower_attr.put(self.words[3].as_flattened_mut(),used,d,fresh);
                xs.put(self.x.as_flattened_mut(),used,h,fresh);
                ys.put(self.y.as_flattened_mut(),used,v,init);
                used += 1;
                h = h.wrapping_add((TILE as u16)<<7);
            }
        }
        for i in used..if init { 2*N } else { self.active } {
            ys.put(self.y.as_flattened_mut(),i,0,init);
        }
        changes.used = used;
        visible
    }
}

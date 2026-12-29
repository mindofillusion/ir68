//! Préparer toutes les écritures loin des ports, puis publier une seule page.
//! Aucun transfert si les réservations se croisent ou si une limite est dépassée.
use crate::{
    map::{Layer,Preload},
    pool::Pool,
    sprite::{Actor, SlotMap, Slots, Sprite, Tile},
    video::{anchor::{Slot,Window}, bands::{HEIGHT, PER_LINE}, transfer},
    volley::{Quad,Quads,Volley},
    TILE,
};

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum Error {
    Overlap(u16),
    Line { y: u16, required: u16 },
    Words,
    Runs,
    Transfer(transfer::Error),
}

#[derive(Default,Clone,Copy,Debug,Eq,PartialEq)]
pub struct Usage {
    pub words: usize,
    pub runs: usize,
    pub reserved: u16,
    pub peak: u16,
    /// Changements de pas, départ et retour au pas 1 compris.
    pub switches: usize,
}

/// Le dépassement du plafond des réservations ne prouve pas une surcharge
/// de ligne. Reprendre avec prepare si la répartition verticale est utile.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub enum BoundError {
    Frame(Error),
    Reservations { required:u16 },
}

/// Le nombre réservé borne la charge de chaque ligne, y compris si certains
/// objets sont masqués. Le pic exact reste disponible via Frame::prepare.
#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct BoundedUsage(Usage);

impl BoundedUsage {
    pub fn words(self) -> usize { self.0.words }
    pub fn runs(self) -> usize { self.0.runs }
    pub fn switches(self) -> usize { self.0.switches }
    pub fn reserved(self) -> u16 { self.0.reserved }

    pub fn cycles(self,t:Timing) -> Option<u32> { self.0.cycles(t) }

    pub fn schedule(self,window:Window,offset:u32,work:u32,t:Timing) -> Option<Slot> {
        self.0.schedule(window,offset,work,t)
    }
}

/// Durées pessimistes à fournir par le pilote, une fois étalonné sur cible.
#[derive(Clone,Copy)]
pub struct Timing {
    pub fixed: u32,
    pub word: u32,
    pub run: u32,
    pub switch: u32,
}

impl Timing {
    /// À calculer une fois par profil. En cas d'égalité, garder une série.
    pub const fn gap(self) -> u16 {
        transfer::gap(self.word,self.run)
    }
}

impl Usage {
    /// Même tarification à la compilation et à la préparation de page.
    pub const fn cycles(self, t: Timing) -> Option<u32> {
        let terms = [(self.words,t.word),(self.runs,t.run),(self.switches,t.switch)];
        let mut cost = t.fixed;
        let mut i = 0;
        while i < terms.len() {
            let (n,price) = terms[i];
            if n > u32::MAX as usize { return None }
            let Some(delta) = (n as u32).checked_mul(price) else { return None };
            let Some(sum) = cost.checked_add(delta) else { return None };
            cost = sum;
            i += 1;
        }
        Some(cost)
    }

    /// Une publication par période. None si l'envoi ne tient pas ou arrive trop tard.
    pub fn schedule(self, window: Window, offset: u32, work: u32, t: Timing) -> Option<Slot> {
        window.schedule(offset,work,self.cycles(t)?,1).filter(|s| s.periods == 1)
    }
}

#[derive(Clone,Copy)]
struct Command {
    addr: u16,
    step: u16,
    len: u16,
}

struct Stream<const W:usize,const R:usize> {
    data: [u16;W],
    commands: [Command;R],
    usage: Usage,
    last_step: u16,
    next_addr: u16,
    join_limit: u16,
    error: Option<Error>,
}
impl<const W:usize,const R:usize> Stream<W,R> {
    fn emit(&self,mut send:impl FnMut(u16,u16,&[u16])) {
        let mut start = 0;
        for c in &self.commands[..self.usage.runs] {
            let end = start + c.len as usize;
            send(c.addr,c.step,&self.data[start..end]);
            start = end;
        }
    }

    fn push(&mut self, addr:u16, step:u16, data:&[u16]) {
        if self.error.is_some() || data.is_empty() { return }
        let start = self.usage.words;
        if data.len() > W-start || data.len() > u16::MAX as usize {
            self.error = Some(Error::Words);
            return
        }
        let runs = self.usage.runs;
        if runs == R && self.join_limit == 0 {
            self.error = Some(Error::Runs);
            return
        }
        let len = data.len() as u16;
        let last = match transfer::last_address(addr,step,transfer::Run{start:0,len}) {
            Ok(last) => last,
            Err(e) => {
                self.error = Some(Error::Transfer(e));
                return
            }
        };
        let mut joined = false;
        if self.join_limit != 0 {
            if runs != 0 && step == self.last_step && addr == self.next_addr {
                let previous = &mut self.commands[runs - 1];
                // Deux séries admises dans la même banque, adjacentes et
                // de même pas, totalisent au plus 32768 mots.
                if (previous.addr ^ addr) & 0x8000 == 0 &&
                   previous.len + len <= self.join_limit {
                    previous.len += len;
                    joined = true;
                }
            }
            // Une adresse saturée tombe toujours hors des deux banques.
            self.next_addr = last.saturating_add(step);
        }
        if !joined {
            if runs == R {
                self.error = Some(Error::Runs);
                return
            }
            if self.last_step != step {
                self.usage.switches += 1;
                self.last_step = step;
            }
            self.commands[runs] = Command {addr,step,len};
            self.usage.runs += 1;
        }
        self.data[start..start+data.len()].copy_from_slice(data);
        self.usage.words += data.len();
    }
}

/// Stocker durablement dans la RAM du jeu. W mots de données et R commandes.
pub struct Frame<const W:usize,const R:usize> {
    stream: Stream<W,R>,
    slots: SlotMap,
    edges: [i16;HEIGHT+1],
}

impl<const W:usize,const R:usize> Default for Frame<W,R> {
    fn default() -> Self { Self::new() }
}

impl<const W:usize,const R:usize> Frame<W,R> {
    pub const fn new() -> Self { Self::coalesced(0) }

    /// Autoriser la fusion de séries voisines jusqu'à join_limit mots inclus.
    /// Zéro maintient leurs frontières. Une série déjà plus longue reste entière.
    pub const fn coalesced(join_limit:u16) -> Self {
        Self {
            stream: Stream {
                data: [0;W],
                commands: [Command {addr:0,step:1,len:0};R],
                usage: Usage {words:0,runs:0,reserved:0,peak:0,switches:0},
                last_step: 1,
                next_addr: 0,
                join_limit,
                error: None,
            },
            slots: SlotMap::new(),
            edges: [0;HEIGHT+1],
        }
    }

    /// S regroupe les historiques d'une page physique. Son clone doit être
    /// indépendant. Garder la simulation et les ressources hors de S.
    pub fn prepare<'f,S:Clone>(&'f mut self, state:&'f mut S,
        build: impl FnOnce(&mut S,&mut Canvas<'_,W,R>))
        -> Result<Ready<'f,S,W,R>,Error>
    {
        let mut next = state.clone();
        self.build::<S,true>(&mut next,build)?;
        Ok(Ready { stream:&self.stream, state, next })
    }

    /// Chemin pour une scène dont les réservations disjointes totalisent
    /// au plus PER_LINE colonnes, indépendamment de la visibilité des objets.
    pub fn prepare_bounded<'f,S:Clone>(&'f mut self, state:&'f mut S,
        build: impl FnOnce(&mut S,&mut Canvas<'_,W,R,false>))
        -> Result<BoundedReady<'f,S,W,R>,BoundError>
    {
        let mut next = state.clone();
        self.build_bounded(&mut next,build)?;
        Ok(BoundedReady(Ready { stream:&self.stream, state, next }))
    }

    fn build_bounded<S>(&mut self,next:&mut S,
        build:impl FnOnce(&mut S,&mut Canvas<'_,W,R,false>)) -> Result<(),BoundError>
    {
        self.build::<S,false>(next,build).map_err(BoundError::Frame)?;
        let required = self.stream.usage.reserved;
        if required > PER_LINE { return Err(BoundError::Reservations { required }) }
        Ok(())
    }

    /// Brouillon permanent. Le clone reste indépendant de la version publiée.
    pub fn prepare_into<'f,S:Clone>(&'f mut self, history:&'f mut History<S>,
        build:impl FnOnce(&mut S,&mut Canvas<'_,W,R>))
        -> Result<Pending<'f,W,R,true>,Error>
    {
        self.build::<S,true>(history.draft(),build)?;
        Ok(Pending { stream:&self.stream, active:&mut history.second })
    }

    /// Même contrôle de réservation que prepare_bounded.
    pub fn prepare_bounded_into<'f,S:Clone>(&'f mut self, history:&'f mut History<S>,
        build:impl FnOnce(&mut S,&mut Canvas<'_,W,R,false>))
        -> Result<Pending<'f,W,R,false>,BoundError>
    {
        self.build_bounded(history.draft(),build)?;
        Ok(Pending { stream:&self.stream, active:&mut history.second })
    }

    fn build<S,const EXACT:bool>(&mut self, next:&mut S,
        build: impl FnOnce(&mut S,&mut Canvas<'_,W,R,EXACT>))
        -> Result<(),Error>
    {
        self.stream.usage = Usage::default();
        self.stream.last_step = 1;
        self.stream.error = None;
        self.slots.clear();
        if EXACT { self.edges.fill(0) }
        build(next,&mut Canvas { frame:self });
        if let Some(e) = self.stream.error { return Err(e) }
        if EXACT {
            let mut load = 0i16;
            for (y,&delta) in self.edges[..HEIGHT].iter().enumerate() {
                load += delta;
                if load > PER_LINE as i16 {
                    return Err(Error::Line { y:y as u16, required:load as u16 })
                }
                self.stream.usage.peak = self.stream.usage.peak.max(load as u16);
            }
        }
        if self.stream.last_step != 1 { self.stream.usage.switches += 1 }
        Ok(())
    }
}

/// Un seul appel par réservation, y compris pour les objets à masquer.
pub struct Canvas<'f,const W:usize,const R:usize,const EXACT:bool=true> {
    frame: &'f mut Frame<W,R>,
}

fn cover(edges:&mut [i16;HEIGHT+1], y:i16, height:u16, width:u16) {
    if width == 0 { return }
    let top = (y as i32).clamp(0,HEIGHT as i32) as usize;
    let end = (y as i32+height as i32).clamp(0,HEIGHT as i32) as usize;
    edges[top] += width as i16;
    edges[end] -= width as i16;
}

impl<const W:usize,const R:usize,const EXACT:bool> Canvas<'_,W,R,EXACT> {
    fn claim(&mut self, slots:Slots) -> bool {
        if self.frame.stream.error.is_some() { return false }
        if let Err(column) = self.frame.slots.reserve(slots) {
            self.frame.stream.error = Some(Error::Overlap(column));
            return false
        }
        self.frame.stream.usage.reserved += slots.count();
        true
    }

    /// None masque le plan et invalide son historique d'anneau.
    pub fn layer(&mut self, page:&mut Layer<'_>, origin:Option<[i32;2]>) {
        if !self.claim(page.slots) { return }
        let stream = &mut self.frame.stream;
        if let Some(xy) = origin {
            if EXACT { cover(&mut self.frame.edges,0,HEIGHT as u16,page.slots.count()) }
            page.draw_strided(xy,|a,s,d|stream.push(a,s,d));
        } else {
            page.hide(|a,d|stream.push(a,1,d));
        }
    }

    /// Préparer une partie du plan réservé sans rendre ses tuiles visibles.
    /// Garder Preload dans le brouillon de la même page que le plan affiché.
    pub fn preload(&mut self,page:&mut Preload<'_>,columns:u16) {
        let slots = page.slots();
        if !self.claim(slots) { return }
        if EXACT && page.visible() {
            cover(&mut self.frame.edges,0,HEIGHT as u16,slots.count());
        }
        let stream = &mut self.frame.stream;
        page.stage(columns,|a,s,d|stream.push(a,s,d));
    }

    /// Une fois le chargement publié en entier, masquer l'ancien plan
    /// éventuel et révéler le nouveau dans la même fenêtre. Un retour faux
    /// pour un plan incomplet laisse l'ancien disponible pour Canvas::layer.
    pub fn activate(&mut self,page:&mut Preload<'_>,old:Option<&mut Layer<'_>>) -> bool {
        if page.remaining()!=0 || page.visible() { return false }
        let slots = page.slots();
        if !self.claim(slots) { return false }
        if let Some(previous) = old { self.layer(previous,None) }
        if self.frame.stream.error.is_some() { return false }
        if EXACT { cover(&mut self.frame.edges,0,HEIGHT as u16,slots.count()) }
        let stream = &mut self.frame.stream;
        page.activate(|a,s,d|stream.push(a,s,d));
        stream.error.is_none()
    }

    /// None masque le personnage en conservant ses tuiles.
    pub fn actor<'a>(&mut self, page:&mut Actor<'a>, pose:Option<(Sprite<'a>,[i16;2])>) {
        self.actor_gap(page,pose,0)
    }

    /// Relier les changements voisins à l'intérieur de chaque colonne SCB1.
    /// Les mots de position, de hauteur et de zoom conservent leurs règles.
    pub fn actor_gap<'a>(&mut self, page:&mut Actor<'a>,
                         pose:Option<(Sprite<'a>,[i16;2])>, gap:u16) {
        if !self.claim(page.slots) { return }
        let stream = &mut self.frame.stream;
        if let Some((sprite,[x,y])) = pose {
            if EXACT {
                let (width,height) = sprite.coverage(x,y);
                cover(&mut self.frame.edges,y,height,width);
            }
            if let Err(e) = page.show_gap(sprite,x,y,gap,|a,d|stream.push(a,1,d)) {
                stream.error = Some(Error::Transfer(e));
            }
        } else {
            page.hide(|a,d|stream.push(a,1,d));
        }
    }

    /// Effets de 32 × 32 pixels, deux colonnes réservées par élément.
    pub fn quads<const N:usize>(&mut self, page:&mut Quads<N>, items:&Pool<Quad<'_>,N>) {
        self.quads_mode::<N,false>(page,items,0)
    }

    /// Compter jusqu'à douze séries pour les changements dispersés.
    pub fn quads_split<const N:usize>(&mut self,page:&mut Quads<N>,items:&Pool<Quad<'_>,N>,keep:u16) {
        self.quads_mode::<N,true>(page,items,keep)
    }

    fn quads_mode<const N:usize,const SPLIT:bool>(&mut self,page:&mut Quads<N>,
        items:&Pool<Quad<'_>,N>,keep:u16) {
        if !self.claim(page.slots) { return }
        let stream = &mut self.frame.stream;
        let edges = &mut self.frame.edges;
        page.render::<SPLIT>(items,keep,
                    |y,w| if EXACT { cover(edges,y,(2*TILE) as u16,w) },
                    |a,s,d|stream.push(a,s,d));
    }

    /// Une réserve vide masque tous les tirs du groupe.
    pub fn volley<T,const N:usize>(&mut self, page:&mut Volley<N>, shots:&Pool<T,N>,
        tile:Tile, screen:impl FnMut(&T)->[i16;2]) {
        self.volley_mode::<T,N,false>(page,shots,tile,screen,0)
    }

    /// Le motif et le zoom restent groupés. Deux séries au plus par axe.
    pub fn volley_split<T,const N:usize>(&mut self,page:&mut Volley<N>,shots:&Pool<T,N>,
        tile:Tile,screen:impl FnMut(&T)->[i16;2],keep:u16) {
        self.volley_mode::<T,N,true>(page,shots,tile,screen,keep)
    }

    fn volley_mode<T,const N:usize,const SPLIT:bool>(&mut self,page:&mut Volley<N>,shots:&Pool<T,N>,
        tile:Tile,screen:impl FnMut(&T)->[i16;2],keep:u16) {
        if !self.claim(page.slots) { return }
        let stream = &mut self.frame.stream;
        let edges = &mut self.frame.edges;
        page.render::<T,SPLIT>(shots,tile,screen,keep,
                    |y| if EXACT { cover(edges,y,TILE as u16,1) },
                    |a,s,d|stream.push(a,s,d));
    }
}

/// Abandonner cette valeur ne change ni l'historique ni les ports vidéo.
#[must_use]
pub struct Ready<'f,S,const W:usize,const R:usize> {
    stream: &'f Stream<W,R>,
    state: &'f mut S,
    next: S,
}
impl<S,const W:usize,const R:usize> Ready<'_,S,W,R> {
    pub fn usage(&self) -> Usage { self.stream.usage }

    /// À appeler uniquement dans la fenêtre réservée. Chaque série doit être
    /// entièrement consommée. Le pilote gère le pas et son retour à 1.
    pub fn publish(self, send:impl FnMut(u16,u16,&[u16])) -> Usage {
        self.stream.emit(send);
        *self.state = self.next;
        self.stream.usage
    }
}

/// Page dont la charge de ligne est garantie par les réservations.
#[must_use]
pub struct BoundedReady<'f,S,const W:usize,const R:usize>(Ready<'f,S,W,R>);

impl<S,const W:usize,const R:usize> BoundedReady<'_,S,W,R> {
    pub fn usage(&self) -> BoundedUsage { BoundedUsage(self.0.usage()) }

    pub fn publish(self,send:impl FnMut(u16,u16,&[u16])) -> BoundedUsage {
        BoundedUsage(self.0.publish(send))
    }
}


/// Deux versions logicielles de l'historique d'une seule page physique.
/// Les deux versions doivent rester indépendantes après clone_from.
pub struct History<S> {
    versions: [S;2],
    second: bool,
}

impl<S> History<S> {
    /// Le premier élément est publié. Le second sera écrasé avant son emploi.
    pub const fn from_pair(versions:[S;2]) -> Self {
        Self { versions, second:false }
    }

    pub fn current(&self) -> &S { &self.versions[self.second as usize] }

    /// Pour invalider les caches après une réaffectation des emplacements.
    pub fn current_mut(&mut self) -> &mut S { &mut self.versions[self.second as usize] }
}

impl<S:Clone> History<S> {
    pub fn new(state:S) -> Self {
        let other=state.clone();
        Self::from_pair([state,other])
    }

    fn draft(&mut self) -> &mut S {
        let [a,b]=&mut self.versions;
        let (src,dst)=if self.second { (b,a) } else { (a,b) };
        dst.clone_from(src);
        dst
    }
}

/// Aucune version de S dans cette valeur. Le sélecteur n'est inversé
/// qu'après le retour du dernier appel au pilote, même pour un flux vide.
#[must_use]
pub struct Pending<'f,const W:usize,const R:usize,const EXACT:bool> {
    stream:&'f Stream<W,R>,
    active:&'f mut bool,
}

impl<const W:usize,const R:usize,const EXACT:bool> Pending<'_,W,R,EXACT> {
    fn commit(self,send:impl FnMut(u16,u16,&[u16])) -> Usage {
        self.stream.emit(send);
        *self.active = !*self.active;
        self.stream.usage
    }
}

impl<const W:usize,const R:usize> Pending<'_,W,R,true> {
    pub fn usage(&self) -> Usage { self.stream.usage }
    pub fn publish(self,send:impl FnMut(u16,u16,&[u16])) -> Usage {
        self.commit(send)
    }
}

impl<const W:usize,const R:usize> Pending<'_,W,R,false> {
    pub fn usage(&self) -> BoundedUsage { BoundedUsage(self.stream.usage) }
    pub fn publish(self,send:impl FnMut(u16,u16,&[u16])) -> BoundedUsage {
        BoundedUsage(self.commit(send))
    }
}

// Cas internes du flux, à exécuter exclusivement sur SER5.
#[cfg(test)]
mod contiguous {
    use super::*;

    #[test]
    fn step64_and_step128_keep_payload() {
        for step in [64u16,128] {
            let mut f=Frame::<4,1>::coalesced(4);
            let s=&mut f.stream;
            s.push(64,step,&[11,22]);
            s.push(64+2*step,step,&[33]);
            s.push(64+3*step,step,&[44]);
            assert_eq!(s.error,None);
            assert_eq!((s.usage.words,s.usage.runs,s.usage.switches),(4,1,1));
            s.emit(|a,t,w| {
                assert_eq!((a,t),(64,step));
                assert_eq!(w,&[11,22,33,44]);
            });
        }
    }

    #[test]
    fn distinct_banks_and_no_wrap() {
        let mut f=Frame::<6,6>::coalesced(6);
        let s=&mut f.stream;
        s.push(0x7fff,1,&[1]);
        s.push(0x8000,1,&[2]);
        s.push(0x87ff,0x7fff,&[3]);
        s.push(0x07fe,0x7fff,&[4]);
        assert_eq!(s.error,None);
        assert_eq!(s.usage.runs,4);
        s.push(0x7fff,1,&[5,6]);
        assert_eq!(s.error,Some(Error::Transfer(transfer::Error::Address)));
    }

    #[test]
    fn holes_equal_addresses_and_step_changes() {
        let mut f=Frame::<6,6>::coalesced(6);
        let s=&mut f.stream;
        s.push(64,64,&[1]);
        s.push(128,1,&[2]);
        s.push(130,1,&[3]);
        s.push(130,1,&[4]);
        s.push(0,0,&[]);
        s.push(131,1,&[5]);
        assert_eq!(s.error,None);
        assert_eq!((s.usage.words,s.usage.runs,s.usage.switches),(5,4,2));
        assert_eq!(s.commands[3].len,2);
    }
}


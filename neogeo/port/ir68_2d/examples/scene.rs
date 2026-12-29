//! Exemples de raccordement, compilables en bibliothèque sans boucle de jeu.
#![no_std]
use ir68_2d::{
    input::Buttons,
    map::{Camera, Layer},
    platform::{Disk, Body, Contacts},
    pool::Pool,
    video::{bands, clipping::Clip, transfer},
    ONE,
};

/// Le jeu normalise la touche de saut sur le bit 0 et la descente sur le bit 1.
pub fn platformer(body: &mut Body<'_>, keys: Buttons, horizontal: i16) -> Contacts {
    with_platforms(body, keys, horizontal, &[]).contacts
}

use ir68_2d::{
    map::Traffic,
    platform::{Moving, Ride},
};

/// Appeler tick une fois par plateforme et partager la tranche entre passagers.
pub fn with_platforms(
    body: &mut Body<'_>,
    keys: Buttons,
    horizontal: i16,
    platforms: &[Moving],
) -> Ride {
    body.velocity[0] = horizontal;
    if keys.pressed & 1 != 0 && body.can_jump(platforms) {
        body.velocity[1] = -5 * ONE as i16;
    }
    body.velocity[1] = body.velocity[1].saturating_add(64).min(8 * ONE as i16);
    body.step_with(keys.held & 2 != 0, platforms)
}

pub fn scenery(
    cam: Camera,
    sky: &mut Layer<'_>,
    land: &mut Layer<'_>,
    mut send: impl FnMut(u16, &[u16]),
) -> Result<u16, transfer::Error> {
    let a = sky.draw(cam.layer([64, 128]), &mut send)?;
    let b = land.draw(cam.pixels(), send)?;
    Ok(a + b)
}
pub fn reserve(
    sky: &Layer<'_>,
    land: &Layer<'_>,
    actor: bands::Band,
) -> Result<bands::Usage, bands::Capacity> {
    bands::plan(
        &Clip::off(),
        &[sky.band(), land.band(), actor],
        &mut [false; 3],
    )
}

/// Tirs en coordonnées écran entières. Pas de 64 pixels au plus par axe.
pub struct Bolt {
    pub xy: [i16; 2],
    pub speed: [i8; 2],
}
pub fn shooter(bolts: &mut Pool<Bolt, 64>, target: [i16; 2]) -> u16 {
    salvo(bolts,&Disk::fixed(target,6))
}

/// Construire Disk::moving une fois par cible mobile et par pas.
pub fn salvo(bolts:&mut Pool<Bolt,64>, target:&Disk) -> u16 {
    let mut hits = 0;
    bolts.update(|bolt| {
        let old = bolt.xy;
        let next = core::array::from_fn(|i| old[i].saturating_add(bolt.speed[i] as i16));
        if target.hits(old,next) {
            hits += 1;
            return false;
        }
        bolt.xy = next;
        (0..320).contains(&next[0]) && (0..224).contains(&next[1])
    });
    hits
}

/// Exemple pour un pilote qui sait régler le pas de la VRAM.
pub fn scrolling(
    cam: Camera,
    sky: &mut Layer<'_>,
    land: &mut Layer<'_>,
    mut send: impl FnMut(u16, u16, &[u16]),
) -> [Traffic; 2] {
    [
        sky.draw_strided(cam.layer([64, 128]), &mut send),
        land.draw_strided(cam.pixels(), send),
    ]
}

use ir68_2d::play::{Wave, PalInput};
/// Lancer la simulation uniquement au pas PAL. Dessiner à chaque interruption.
pub fn formation(input: &mut PalInput, held: i32, wave: &mut Wave<'_,[i16;2]>,
                 units: &mut Pool<[i16;2],32>) -> Option<Buttons> {
    let buttons = input.refresh(held)?;
    wave.dispatch(input.clock().frame(), 4, |xy| units.spawn(*xy).is_ok());
    Some(buttons)
}

/// Conserver un Actor par page physique et par personnage.
pub fn character<'a>(page: &mut ir68_2d::sprite::Actor<'a>,
                     pose: ir68_2d::sprite::Sprite<'a>, pos: [i16;2],
                     send: fn(u16,&[u16])) -> Result<(),transfer::Error> {
    page.show(pose,pos[0],pos[1],send)
}

/// Exemple concret de transfert groupé de projectiles de même motif.
pub fn projectiles(
    page: &mut ir68_2d::volley::Volley<64>,
    bolts: &Pool<Bolt,64>,
    tile: ir68_2d::sprite::Tile,
    send: fn(u16,u16,&[u16]),
) -> u16 {
    page.draw(bolts, tile, |b| b.xy, send)
}

use ir68_2d::{frame::{BoundedUsage,BoundError,Canvas,Frame,Timing,Usage,Error}, video::anchor::Window,
              sprite::{Actor,Sprite,Tile},volley::Volley};

#[derive(Clone)]
pub struct Page<'a> {
    pub background: Layer<'a>,
    pub hero: Actor<'a>,
    pub bullets: Volley<32>,
}

impl<'a> Page<'a> {
    fn draw<const EXACT:bool>(&mut self, out:&mut Canvas<'_,1024,96,EXACT>,
        cam:Camera, hero:Sprite<'a>, xy:[i16;2], shots:&Pool<Bolt,32>, tile:Tile) {
        out.layer(&mut self.background,Some(cam.pixels()));
        out.actor(&mut self.hero,Some((hero,xy)));
        out.volley(&mut self.bullets,shots,tile,|b|b.xy);
    }
}

/// Chemin conseillé pour un plan, le personnage et 32 tirs.
/// Utiliser compose pour obtenir le pic exact ou dépasser 96 réservations.
pub fn compose_bounded<'a>(ram:&mut Frame<1024,96>, page:&mut Page<'a>, cam:Camera,
    hero:Sprite<'a>, xy:[i16;2], shots:&Pool<Bolt,32>, tile:Tile,
    timing:Timing, offset:u32, work:u32, enter:fn(u32), send:fn(u16,u16,&[u16]))
    -> Result<Option<BoundedUsage>,BoundError>
{
    let ready = ram.prepare_bounded(page,|p,out|p.draw(out,cam,hero,xy,shots,tile))?;
    let Some(slot) = ready.usage().schedule(Window::MVS,offset,work,timing)
        else { return Ok(None) };
    enter(slot.wait);
    Ok(Some(ready.publish(send)))
}

/// Le pilote doit réserver la fenêtre avant l'émission de la première série.
pub fn compose<'a>(ram:&mut Frame<1024,96>, page:&mut Page<'a>, cam:Camera,
    hero:Sprite<'a>, xy:[i16;2], shots:&Pool<Bolt,32>, tile:Tile,
    timing:Timing, offset:u32, work:u32, enter:fn(u32), send:fn(u16,u16,&[u16]))
    -> Result<Option<Usage>,Error>
{
    let ready = ram.prepare(page,|p,out|p.draw(out,cam,hero,xy,shots,tile))?;
    let Some(slot) = ready.usage().schedule(Window::MVS,offset,work,timing)
        else { return Ok(None) };
    enter(slot.wait);
    Ok(Some(ready.publish(send)))
}

use ir68_2d::view::{Follow,Phase,Tracker,View};

/// Initialiser Runner::camera une fois. X solidaire des pieds, Y amorti.
pub fn side_camera(body:&Body<'_>) -> Option<Tracker> {
    let follow = Follow::new([160,144],[0,16],32,[0,1024])?;
    Some(Tracker::new(follow.lock([true,false]),body))
}
/// Après le déplacement des plateformes et du joueur, avancer le suivi
/// uniquement au pas PAL, puis dessiner la même phase sur tous les plans.
pub fn follow(tracker:&mut Tracker, clock:&PalInput, body:&Body<'_>,
              step:Option<Contacts>, smooth:bool) -> View {
    if let Some(hit) = step { tracker.step(body,hit.ground) }
    tracker.sample(if smooth { Phase::from_pal(clock.clock()) } else { Phase::LIVE })
}

// Prévision limitée au déplacement. Les effets du jeu restent au pas PAL.
use ir68_2d::{ahead::{Motion,Ahead,Budget},platform::Shuttle};

#[derive(Clone)]
pub struct Runner<'a> {
    pub body: Body<'a>,
    pub camera: Tracker,
    pub lift: Shuttle,
}

#[derive(Clone,Copy,Eq,PartialEq)]
pub struct Intent {
    pub horizontal:i16,
    pub jump:bool,
    pub drop:bool,
}
impl Intent {
    fn read(b:Buttons, horizontal:i16) -> Self {
        Self { horizontal, jump:b.pressed & 1 != 0, drop:b.held & 2 != 0 }
    }
}
impl Motion for Runner<'_> {
    type Key = Intent;
    type Event = Ride;

    fn advance(&mut self, key:Intent) -> Ride {
        let mut buttons = Buttons::default();
        buttons.pressed = key.jump as i32;
        buttons.held = (key.drop as i32) << 1;
        let p = self.lift.tick();
        let ride = with_platforms(&mut self.body,buttons,key.horizontal,&[p]);
        self.camera.step(&self.body,ride.contacts.ground);
        ride
    }

    fn continuous(&self, now:&Self, event:&Ride) -> bool {
        !event.crushed && self.body.position().into_iter().zip(now.body.position())
            .all(|(a,b)|a.abs_diff(b) <= i16::MAX as u32)
    }
}

/// Réutiliser le même appel refresh de la manette pour tous les systèmes.
/// La position de plateforme retournée est en Q8 dans le monde.
pub fn responsive(runner:&mut Ahead<Runner<'_>>, clock:&PalInput, keys:Option<Buttons>,
                  horizontal:i16) -> (Option<Ride>,View,[i32;2]) {
    let now = keys.map(|b|Intent::read(b,horizontal));
    let next = Intent::read(clock.pending(),horizontal);
    let frame = runner.refresh(clock.clock(),now,Some(next),Budget::One);
    let view = frame.visual.camera.sample(frame.phase);
    let floor = frame.visual.lift.platform().sample(frame.phase);
    (frame.event,view,floor)
}

// Boucle alternative à responsive. Aucun état de mouvement anticipé.
use ir68_2d::native::{Axis,Drive};

#[derive(Default)]
pub struct NativeInput {
    keys: Buttons,
    motion: Drive,
    gravity: Axis,
    lift: Axis,
    camera: [Axis;2],
}

/// Appeler une fois par rafraîchissement, en dehors du test de pas PAL.
/// Les animations et événements PAL gardent leur propre horloge.
pub fn direct(runner:&mut Runner<'_>, input:&mut NativeInput, held:i32,
              horizontal:i16) -> (Ride,View,[i32;2]) {
    input.keys.update(held);
    let p = runner.lift.refresh(&mut input.lift);
    let body = &mut runner.body;
    body.velocity[0] = horizontal;
    if input.keys.pressed & 1 != 0 && body.can_jump(core::slice::from_ref(&p)) {
        body.velocity[1] = -5 * ONE as i16;
        input.gravity.reset();
    }
    body.velocity[1] = body.velocity[1].saturating_add(input.gravity.take(64))
        .min(8 * ONE as i16);
    let ride = input.motion.step(body,held & 2 != 0,core::slice::from_ref(&p));
    if ride.contacts.ground || ride.contacts.ceiling { input.gravity.reset() }
    let view = runner.camera.refresh(body,ride.contacts.ground,&mut input.camera);
    (ride,view,p.position())
}

// Profils pédagogiques pour douze effets simultanés. Hypothèses à remplacer
// par les maxima de la scène réelle. Les deux modes gardent tous les effets.
use ir68_2d::fx::{Limits,Load,Plan,Variant};

const NONE:Load = Load { work:0,words:0,runs:0,switches:0,columns:0 };
const FX_LIMITS:Limits = Limits {
    window:Window::MVS,
    timing:Timing { fixed:1000, word:24, run:400, switch:32 },
    base:Load { work:130000,words:188,runs:16,switches:2,columns:55 },
    reserve:20276,words:1024,runs:96,columns:96,rom:65536,ram:4096,
};

/// La sélection est faite par le frontal Rust durant la compilation.
/// Les budgets vidéo concernent les pages déjà initialisées.
pub const EFFECTS:Option<Plan> = FX_LIMITS.select(12,&[
    Variant {
        shared:NONE,
        each:Load { work:3400,words:14,runs:5,switches:0,columns:2 },
        rom:16384,ram:1024,
    },
    Variant::quads(false,2200,1800,32768,2048),
]);

/// Exemple de raccordement. Le pilote reste responsable du rendu retenu.
pub fn effect_renderer() -> Option<usize> {
    EFFECTS.map(|p|p.index)
}


// Brancher ce groupe dans le même Canvas que le reste de la scène.
// Le choix de pose et les dégâts sont gérés séparément par la simulation.
use ir68_2d::volley::{Quad,Quads};

pub fn grouped_effects(out:&mut Canvas<'_,1024,96,false>,
                       page:&mut Quads<12>, items:&Pool<Quad<'_>,12>) {
    out.quads(page,items);
}

pub fn grouped_effects_exact(out:&mut Canvas<'_,1024,96>,
                             page:&mut Quads<12>, items:&Pool<Quad<'_>,12>) {
    out.quads(page,items);
}

// Historique d'une transition. Les deux plans ont des réservations disjointes.
use ir68_2d::map::Preload;

#[derive(Clone)]
pub struct Transition<'a> {
    pub displayed: Layer<'a>,
    pub incoming: Preload<'a>,
}

/// Exemple de préparation seule. Ajouter les autres objets dans le même
/// Canvas si nécessaire. Donner au plan une capacité nette, puis consulter
/// usage().schedule sur le résultat complet avant toute publication.
pub fn transition<'f,'a>(ram:&'f mut Frame<1024,96>,page:&'f mut Transition<'a>,
                         old_xy:[i32;2],words:u16,runs:u16)
    -> Result<ir68_2d::frame::BoundedReady<'f,Transition<'a>,1024,96>,BoundError>
{
    ram.prepare_bounded(page,|p,out|{
        if p.incoming.visible() {
            out.layer(&mut p.displayed,None);
            out.preload(&mut p.incoming,0);
        } else if p.incoming.remaining()==0 && words>=2*ir68_2d::map::COLS && runs>=2 {
            out.activate(&mut p.incoming,Some(&mut p.displayed));
        } else {
            out.layer(&mut p.displayed,Some(old_xy));
            let n = p.incoming.batch(words,runs);
            out.preload(&mut p.incoming,n);
        }
    })
}

// Un historique à deux versions par page physique, en mémoire permanente.
use ir68_2d::frame::History;
pub fn compose_buffered<'a>(ram:&mut Frame<1024,96>, page:&mut History<Page<'a>>, cam:Camera,
    hero:Sprite<'a>, xy:[i16;2], shots:&Pool<Bolt,32>, tile:Tile,
    timing:Timing, offset:u32, work:u32, enter:fn(u32), send:fn(u16,u16,&[u16]))
    -> Result<Option<BoundedUsage>,BoundError>
{
    let ready = ram.prepare_bounded_into(page,|p,out|p.draw(out,cam,hero,xy,shots,tile))?;
    let Some(slot) = ready.usage().schedule(Window::MVS,offset,work,timing)
        else { return Ok(None) };
    enter(slot.wait);
    Ok(Some(ready.publish(send)))
}



/// Retirer la salve en fin de vague. La prochaine publication doit masquer
/// les anciennes colonnes de chaque page physique avec cette réserve vide.
pub fn end_wave(bolts:&mut Pool<Bolt,64>) {
    bolts.clear();
}


/// Exemple de sortie groupée en fin de vague. Donner au pilote des tranches
/// de 96 mots au plus pour ces seuls masquages, sans rupture entre voisins.
pub const fn wave_frame() -> Frame<96,12> {
    Frame::coalesced(96)
}

/// Chaque acteur possède ses propres colonnes. Classer les réservations
/// contiguës dans l'ordre croissant avant la première préparation.
pub fn hide_wave<'f,'a>(ram:&'f mut Frame<96,12>,
    state:&'f mut History<[Actor<'a>;12]>)
    -> Result<ir68_2d::frame::Pending<'f,96,12,false>,BoundError>
{
    ram.prepare_bounded_into(state,|actors,out| {
        for a in actors { out.actor(a,None) }
    })
}


/// Exemple chiffré sur un profil fictif. La division reste hors de la boucle.
pub const KEEP_WORDS:u16=FX_LIMITS.timing.gap();

pub fn sparse_effects(out:&mut Canvas<'_,1024,96,false>,
                      page:&mut Quads<12>, items:&Pool<Quad<'_>,12>) {
    out.quads_split(page,items,KEEP_WORDS);
}

pub fn sparse_shots(out:&mut Canvas<'_,1024,96,false>,
                    page:&mut Volley<32>, items:&Pool<Bolt,32>, tile:Tile) {
    out.volley_split(page,items,tile,|b|b.xy,KEEP_WORDS);
}


/// Pour les poses qui changent de tuile mais conservent souvent la palette.
pub fn animated_actor<'a>(out:&mut Canvas<'_,1024,96,false>,
                          page:&mut Actor<'a>, pose:Sprite<'a>, xy:[i16;2]) {
    out.actor_gap(page,Some((pose,xy)),KEEP_WORDS);
}

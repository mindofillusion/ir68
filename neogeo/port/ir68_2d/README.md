# ir68_2d · 0.28.0

Les modules [card](src/card.rs) et [directions](src/directions.rs) permettent de lire un fichier dans une image de carte de 2 Kio et de calculer les chemins vers une destination sur une grille. Le [guide de mise en œuvre](../../NEOGEO-LECTURES.md) indique les tampons à réserver et les conditions de rejet.

Bibliothèque Rust 2021 pour les jeux de plateforme et de tir sur Neo Geo. Le rendu cible 320 × 224 et des tuiles de 16 × 16. Le code de la bibliothèque interdit les blocs unsafe. Sur la cible, la simulation et les commandes graphiques n’utilisent ni tas ni calcul flottant. L’accès aux ports reste à la charge du pilote du jeu.

[Partage de tuiles par page et transferts SCB1](tile_pages.md) décrit le dictionnaire exact, son coût en ROM programme et les routines de transfert pour le 68000.

## Placer un corps sur la grille

`Body::spawn` reçoit le coin supérieur gauche en Q8 et les dimensions en pixels entiers non nuls. Le bord droit et le pied sont exclus. Un pixel vaut 256 unités et une case en vaut 4 096. Seules les cases solides et la sortie de grille interdisent le placement. Une pente ou une plateforme à sens unique se résout pendant le mouvement.

```rust
use ir68_2d::{map::Grid, platform::{Body, Cell, Shuttle}, ONE};

let mut cells = [Cell::Air; 12];
cells[6] = Cell::Solid;
let map = Grid::new(4, 3, &cells).unwrap();
assert!(Body::spawn(map, [0, 0], [32, 16]).is_some());
assert!(Body::spawn(map, [1, 1], [32, 16]).is_none());

let mut rail = Shuttle::new([10 * ONE, 0], 16, false, 0, 256).unwrap();
assert_eq!(rail.tick().position(), [9 * ONE, 0]);
```

La navette déduit le signe de la vitesse de sa destination. Une vitesse nulle ou supérieure à 32 767, des extrémités identiques ou des coordonnées hors de ±2²⁸ unités Q8 sont refusées. Voir le [profil machine et ses limites](../ir68_codegen/rendu68.md) avant de lier le jeu.

## Installation et mutualisation

Dans l’atelier Linux, lancer `bash port/ir68_2d/compiler.sh` à la racine. Les objets hôte et M68000 sont écrits sous `tmp/ir68_2d/0.28`. Le script compile les dépendances, la bibliothèque et la scène sans lancer de test.

Les cinq dépendances sont des répertoires voisins dans port. Les manifestes de cargo/fps et cargo/portal désignent directement les deux lib.rs qui ne disposaient pas de manifeste. ir68_2d porte son propre espace de travail Cargo. Depuis un projet voisin, déclarer la dépendance locale avec le chemin relatif approprié.

```toml
[dependencies]
ir68_2d = { path = "../ir68_2d" }
```

| Bibliothèque existante | Points d’entrée | Usage |
|---|---|---|
| ir68_3d | video, fixed, interval, budget, pacing, timeline, assets | Calcul fixe, réservation des sprites, transferts différentiels, plan FIX, conversion des tuiles et palettes, horloge PAL |
| ir68_fps | gameplay, video::Pages | Projectiles sur grille FPS, sélection stable, impacts, déclencheurs, progression, pages vidéo |
| ir68_portal | parallax, smooth, video::peak | Parcours borné, interpolation et charge verticale |
| pad68 | input | Décodage, profils, détection des fronts des boutons |
| audio68 | audio | File de commandes, effets et outils audio hôtes |

Les modules réexportés gardent leurs contrats. En particulier, les projectiles FPS travaillent dans une grille de 64 cases et les indicateurs FPS utilisent Y vers le nord. Le plan FIX historique de 320 × 200 a ses propres marges. La nouvelle carte utilise Y vers le bas. Les calculs de physique 3D, la géométrie des portails et les noyaux spécifiques aux murs de Citadel restent dans leurs projets respectifs. Le chemin de dépendances pointe vers les sources publiées, indépendamment des candidates UV.

## Utilisation

Consulter [examples/scene.rs](examples/scene.rs) pour la coordination entre commandes, décor, héros et tirs.

1. Décrire le terrain par deux vues de grille empruntées, une grille de Tile et une de Cell. Chaque vue utilise l’ordre des lignes. Le constructeur refuse une taille incohérente. Fournir une vraie tuile transparente pour les bords si le décor le demande.
2. Créer un Body avec la position du coin haut gauche en Q8, soit 256 unités par pixel, et des dimensions entières en pixels. Appliquer les commandes et la gravité, puis appeler step. Le déplacement examine les frontières successives en X puis Y. Les plateformes OneWay bloquent la descente. Le jeu choisit si une commande permet de les traverser. Les variantes de pente et de transport sont décrites ci-dessous.
3. Centrer Camera avec une cible en Q8. Camera::layer prend deux facteurs signés en Q8. Les valeurs 0, 128 et 256 correspondent à un plan fixe, une demi-vitesse et la vitesse normale. La fonction parallax d’ir68_portal reste disponible pour un trajet prédéfini.
4. Réserver des plages disjointes de Slots. Un Layer occupe 21 colonnes de 15 tuiles, marges de défilement incluses. Utiliser une instance par plan et par page. Deux plans consomment 42 colonnes sur les 96 disponibles par ligne. Utiliser video::bands::plan avec les bandes de tous les groupes visibles avant émission et respecter son masque de sélection.
5. Layer::draw accepte une origine en pixels et une fonction de sortie recevant une adresse VRAM en mots et une tranche temporaire de mots à écrire avec un pas de 1. Consommer ou copier immédiatement la tranche. Les écritures sont destinées à une fenêtre vidéo réservée. Si une autre couche a changé les emplacements ou si une commande a été perdue, appeler invalidate. Le modèle direct produit SCB3 lui-même. Éviter de republier sur les mêmes emplacements via Pages::commit.
6. Charger les poses de Sprite avec load, puis déplacer avec place. Le tableau est ordonné par colonne. La réservation est conservatrice. Column::changes réutilise transfer::changes pour les différences de mots. Les modes d’animation sont Once, Loop et PingPong. Pool garde un ordre stable et restitue l’objet en cas de saturation.

### Pentes et plateformes mobiles

La grille conserve les cases Air, Solid et OneWay. Une correspondance exhaustive sur Cell doit aussi traiter Cell::Slope. Slope::UP monte vers la droite et Slope::DOWN descend. Slope::new(gauche,droite) définit la distance au sommet de la case de chaque côté, entre 0 et 16 inclus. Par exemple, (16,8) suivi de (8,0) monte de seize pixels sur deux cases. Les profils sont traversables par le dessous, sans flanc solide. Aligner les extrémités et placer des blocs Solid sous le terrain si nécessaire. Les contacts utilisent le point le plus haut du profil sous la largeur du corps. Le suivi horizontal est limité à 45° et s’interrompt à l’impulsion de saut.

Moving représente une surface sans épaisseur, avec son origine précédente et courante. L’appeler une fois par pas via advance, même à vitesse nulle. Shuttle déplace une telle surface sur un axe, avec demi-tour aux deux bornes. Partager le résultat de tick entre tous les personnages. Après cette avance, can_jump vérifie le support de départ. Après step_with, grounded_with vérifie le support d’arrivée. La vitesse verticale négative détache le passager, drop autorise la chute et Ride::crushed signale un blocage sous plafond. Le jeu reste maître des dégâts. Les côtés sont traversables. La résolution sépare X et Y et utilise le recouvrement horizontal final pour les réceptions, avec priorité à la surface la plus haute. Pour les traversées latérales rapides, subdiviser le pas si une collision intermédiaire sans recouvrement final doit compter.

```rust
use ir68_2d::{platform::{Body,Shuttle}, ONE};
fn tick(body: &mut Body<'_>, elevator: &mut Shuttle, jump: bool) {
    let platforms = [elevator.tick()];
    if jump && body.can_jump(&platforms) {
        body.velocity[1] = -5 * ONE as i16;
    }
    body.velocity[1] = body.velocity[1].saturating_add(64).min(8 * ONE as i16);
    let ride = body.step_with(false, &platforms);
    if ride.crushed { /* appliquer la règle du jeu */ }
}
```

### Défilement à 59,18 Hz

Les [sprites Neo Geo](https://wiki.neogeodev.org/index.php/Sprites) à zoom natif permettent une fenêtre de 32 tuiles avec rebouclage à 512 pixels. Le [rendu des sprites dans MAME](https://github.com/mamedev/mame/blob/master/src/mame/snk/neogeo_spr.cpp) décrit aussi la seconde moitié de cette fenêtre. L’anneau utilise le mode 32 et un zoom 0x0FFF. Ne pas modifier le zoom, le chaînage ou les emplacements du plan pendant son utilisation. Une instance par plan et par page. Les 21 colonnes restent réservées sur toute la hauteur. Seules 15 lignes de tuiles ont besoin de données valides à un instant donné.

La ligne physique est la ligne du monde modulo 32. Le registre SCB3 tient compte du décalage sur 512 pixels. Les colonnes tournent indépendamment sur 21 positions. En diagonale la colonne entrante est chargée en entier puis seules les cellules manquantes des autres colonnes sont envoyées. Les sauts d’au moins 15 rangées ou 21 colonnes et les invalidations entraînent une reconstruction de la fenêtre.

Layer::draw conserve le pas 1 et renvoie le nombre de colonnes touchées. Layer::draw_strided utilise un rappel (adresse, pas, mots) et retourne Traffic. Pour le franchissement vertical simple, le pilote programme le pas 64 pour les numéros puis les attributs, et rétablit le pas 1 pour les positions. Toute interruption de transfert exige invalidate. La fonction de rappel doit consommer les mots immédiatement ou les copier dans la file du pilote. Le pas est en mots.

| Mouvement pour un plan | Mots SCB1 | Mots de position et zoom | Total |
|---|---:|---:|---:|
| Initialisation | 630 | 63 | 693 |
| Caméra fixe | 0 | 0 | 0 |
| Déplacement vertical fin sans changement de rangée | 0 | 21 | 21 |
| Une rangée verticale | 42 | 21 | 63 |
| Une colonne horizontale | 30 | 21 | 51 |
| Une colonne et une rangée | 70 | 42 | 112 |

Comptage statique hors écritures d’adresses et de pas. Pour une transition de 15 à 16 pixels en Y, la version 0.1 demandait 651 mots, la version 0.2 en demande 63, soit une baisse de 90,3 %. Les 42 mots de contenu se répartissent en deux transferts de 21 mots avec draw_strided. Les 21 mots SCB3 forment le troisième transfert. Deux plans passant la frontière simultanément demandent 126 mots. Un plan défilant d’un pixel par rafraîchissement demande en moyenne 23,625 mots de données par rafraîchissement sur seize pas, hors initialisation.

Le budget NTSC du projet est de 202 752 cycles à 12 MHz par rafraîchissement, valeur de timeline::Pal::REFRESH. Pour 59,18 images/s, dessiner à chaque rafraîchissement et ne pas conditionner le rendu au seul tick PAL de 50 Hz. Mesurer séparément la simulation, la préparation, le transfert dans la fenêtre disponible et la permutation. La charge vidéo ne mesure pas le coût total du jeu.

### Ressources hôtes

assets::sprite_from_planes découpe une tuile 16 × 16 depuis ir68_3d::planes::Planes. Le format accepté est un écran brut de 320 × 200 en quatre plans consécutifs de 8 000 octets. L’index 0 est transparent. Un fichier ADF ou une archive TOSEC nécessite en amont un extracteur adapté. La bibliothèque ne dépend d’aucun jeu.

## Compilation et contrôle

Lancer depuis un processus PowerShell dédié pour isoler les variables du projet.

```powershell
pwsh -NoProfile -File ./Compiler.ps1 -HostOnly
pwsh -NoProfile -File ./Compiler.ps1 -RustLibrary "chemin/vers/rust-src/lib/rustlib/src/rust/library"
```

La commande complète utilise Rust 1.98.1, le cœur compilé en métadonnées et le processeur M68000. Sous Windows, préciser -RustLibrary. Les fichiers de sortie restent dans ir68_2d. Le script ne lance aucun test ni émulateur.

La compilation Linux utilise la chaîne Rust de l’atelier. L’exemple et les bibliothèques sont compilés sans liaison. Les chiffres ci-dessus décrivent des transferts théoriques, sans mesure du temps CPU ni de la fenêtre vidéo.

Sur SER5 après levée des restrictions, lancer cargo test --offline --locked -p ir68_2d et les suites d’origine. Les cinq scénarios adaptés de [contrats.rs](tests/contrats.rs) et les six nouveaux de [mouvement.rs](tests/mouvement.rs) sont préparés. Ils ne sont pas exécutés sur le PC pendant la migration.

Sur Geo-Lith AES et MVS, examiner les passages 255 → 256 et 511 → 0, les retours, les coordonnées négatives, les diagonales, les deux pages et les sauts de caméra. Mesurer le pire cas avec plusieurs plans, HUD, tirs, personnages et plateformes. Critère visé en mouvement continu, une vue publiée par rafraîchissement sans débordement VRAM ni saturation de ligne. Aucune cadence mesurée pour cette version.

## Nouveautés de la version 0.3

### Défilement diagonal

Employer `draw_strided` si le pilote sait commuter le pas de la VRAM. Le plan recharge les colonnes entrantes en entier et traite les rangées restantes par séries au pas 64 si cela réduit le nombre de séries. La coupure de l’anneau peut imposer deux fragments. Une diagonale de [0,0] à [16,16] charge 20 paires, 15 paires dans la nouvelle colonne et 42 commandes de position. Cinq séries suffisent au lieu de 23. Le pilote doit rendre le pas 1. Avec `draw`, la mise à jour par colonnes reste disponible. Slots::hide masque jusqu’à 32 colonnes consécutives par série.

### Simulation et tirs

Appeler `play::PalInput::refresh(held)` une fois par rafraîchissement. Some fournit les touches du prochain pas à 50 Hz. None laisse le temps de dessiner entre deux pas. Une pression brève reste mémorisée même si le relâchement survient avant le prochain pas. Dans ce cas pressed et released peuvent partager un bit. Un bit ne compte pas les répétitions. La phase de timeline::Pal est accessible par clock().

Pour les vagues, déclarer un tableau trié de `play::Event<T>`, puis créer une `play::Wave` au chargement du niveau. À chaque pas, passer à dispatch la date ou la distance cumulée, le nombre maximal d’apparitions et une fonction de réservation. En cas de refus, la vague conserve le prochain événement. Les événements simultanés restent ordonnés. Voir formation dans examples/scene.rs.

### Bitmaps Amiga sur hôte

Utiliser `amiga::Bitmap::new(bytes, largeur, hauteur, profondeur, pas, disposition)`. Le pas est la taille en octets d’une ligne d’un plan. Les 1 à 8 plans de couleur sont fournis sans compression. Layout::Separate range les plans successivement, Layout::Interleaved les regroupe par ligne. Le premier plan fournit le bit faible. Les données doivent avoir exactement la taille attendue.

`bitmap.tile([x,y], cle, masque)` découpe 16 × 16 pixels. Le masque facultatif est une seconde image de même taille à un plan. Les pixels transparents prennent l’indice 0. Pour la couleur locale i de 1 à count, utiliser l’indice source opaque[i-1]. Le résultat bytes utilise le convertisseur de tuiles existant. TooManyColors demande une autre répartition des couleurs ou une composition en plusieurs sprites. Pas de réduction silencieuse. Les formats HAM et les variations de palette en cours de ligne nécessitent une interprétation préalable. Les archives, systèmes de fichiers et décompacteurs spécifiques aux jeux sont hors du lecteur de plans.

Quatre scénarios supplémentaires dans tests/atelier.rs couvrent les fronts PAL, une vague saturée, les plans et les mouvements diagonaux. Leur exécution reste réservée à SER5.

## Sprites et double tampon en 0.4

Créer une instance de `sprite::Actor` par acteur et par page physique. Réserver ses colonnes avec `Slots::new`, puis créer les poses avec `Sprite::new` sur les mêmes colonnes. Les poses empruntent un atlas immuable. Passer à `show` la pose de la page, les coordonnées en pixels et le rappel d’écriture au pas 1. Voir `character` dans examples/scene.rs. Le rappel doit consommer les données immédiatement ou les copier.

Une pose identique réutilise ses tuiles. Lors d’un changement, seuls les mots modifiés de chaque colonne sont envoyés si le nombre de rangées reste le même. Les coordonnées sont regroupées par registre sur la partie visible. Pour quatre colonnes visibles, le premier placement demande trois séries de contrôle et un déplacement horizontal sans entrée de colonne n’en demande qu’une. Une pose immobile déjà chargée sur la même page ne demande aucune écriture. Ces décomptes excluent la programmation du pas.

Utiliser `hide` pour masquer et garder les tuiles. Utiliser `invalidate` après toute écriture extérieure ou transfert interrompu. Lors d’une reprise, le premier affichage rétablit les marges, le zoom et les coordonnées. L’API directe `load` et `place` reste disponible sans historique. Les commandes de placement sont désormais regroupées en tranches, dans l’ordre zoom, X puis Y après masquage des marges. La publication doit rester dans la fenêtre vidéo du pilote.

Deux scénarios supplémentaires dans tests/sprites.rs couvrent les pages, les modifications de pose, les marges et les coordonnées extrêmes. Exécution différée sur SER5.

## Tirs groupés en 0.5

Une `volley::Volley<N>` réserve N sprites consécutifs sur une page physique. Elle dessine une `pool::Pool<T,N>` de petits objets qui partagent la même tuile de 16 × 16, les mêmes attributs et le zoom natif. Elle convient aux tirs, aux étincelles et aux objets à collecter. Pour des poses différentes dans un même groupe, employer plusieurs groupes ou conserver Actor.

```rust
use ir68_2d::{pool::Pool, sprite::Tile, volley::Volley};

fn dessiner(page: &mut Volley<32>, tirs: &Pool<[i16; 2],32>, motif: Tile,
            ecrire: impl FnMut(u16,u16,&[u16])) -> u16 {
    page.draw(tirs, motif, |position| *position, ecrire)
}
```

Créer les pages une fois avec `Volley::<32>::new(premier_sprite)`. Réserver les emplacements auprès du pilote. Vérifier la capacité de chaque ligne en tenant compte des autres groupes. Une limite par groupe de 96 sprites ne garantit pas la capacité de toute la scène. Ne pas partager les instances de Volley entre les pages.

Le rappel reçoit l’adresse, le pas et les données, en mots. Le pilote copie ou consomme les données immédiatement. Restaurer le pas 1 en fin de dessin, même si le dernier rappel utilise le pas 64. Après une interruption ou une autre affectation des sprites, appeler invalidate. Le pilote peut précharger le groupe hors jeu avec une réserve vide et la tuile prévue. Cela masque tous les emplacements et initialise motif et zoom.

Le premier affichage programme les deux mots de tuile en deux séries au pas 64. Les tirs visibles utilisent les premiers emplacements dans l’ordre de la réserve. Les autres sont masqués par leur hauteur. Une modification de palette seule demande une série si les positions restent fixes. Chaque axe regroupe ses modifications entre les deux extrémités modifiées, quitte à réécrire quelques valeurs identiques au milieu. Un départ peut donc déplacer les tirs suivants dans la liste vidéo. Aucun numéro de sprite permanent n’est garanti pour un tir.

Pour N = 32 avec tous les tirs visibles, le premier affichage envoie 160 mots en cinq séries. Un déplacement horizontal commun envoie ensuite 32 mots en une série. Ces décomptes omettent les écritures d’adresses et de pas. La page conserve deux tableaux de N mots, soit 4N octets hors métadonnées. Le chargement du motif emploie un tampon de N mots. Garder la réserve dimensionnée au besoin réel.

Pool utilise deux indices supplémentaires pour trouver le premier emplacement libre et ignorer la fin vide lors d’une mise à jour. Le premier emplacement libre est toujours réutilisé. Une réserve très fragmentée peut toujours demander un parcours linéaire. Les trois scénarios de tests/salves.rs sont destinés à SER5.

## Préparer puis publier une page en 0.6

Le module `frame` ajoute une voie de préparation facultative pour les jeux qui partagent les mêmes ressources vidéo entre plans, acteurs et tirs. Les appels directs restent disponibles. La scène `compose` dans examples/scene.rs raccorde les trois types d’objets au même budget.

1. Réserver durablement un `Frame<W,R>` pour W mots de données et R séries de commandes. Choisir W et R selon le coût maximal de la scène, chargement initial inclus. Les capacités sont des bornes de stockage. Elles ne déterminent pas la durée disponible.
2. Regrouper les historiques Layer, Actor et Volley d’une page physique dans une structure qui implémente Clone. Conserver une structure distincte par page. Ne pas inclure les cartes, la simulation ni les réserves de tirs dans le clone. Les tranches immuables empruntées aux atlas peuvent être partagées.
3. Appeler prepare une fois par page à composer. Dans le rappel, passer exclusivement les historiques du brouillon fourni. Déclarer toutes les réservations, y compris les éléments immobiles ou à masquer. Pour masquer un plan ou un acteur, utiliser None. Pour les tirs, présenter une réserve vide. Les autres écritures de sprites en dehors de cette scène échappent au calcul. L’écran FIX relève d’un autre budget.
4. Si prepare renvoie une erreur, la page d’origine reste disponible pour retenter une scène plus légère. En cas de chevauchement physique corriger les réservations. En cas de surcharge de ligne réduire les éléments facultatifs. Ne jamais retirer un tir indispensable sans décision du jeu. Pour les plans, tenir compte du coût d’un rechargement après masquage.
5. Lire usage sur la valeur Ready. La laisser tomber abandonne la préparation. Appeler publish une seule fois après avoir obtenu la fenêtre vidéo. Le pilote doit consommer les séries dans l’ordre et restaurer le pas 1 à la fin. Le cache est mis à jour à l’issue du dernier rappel. Une interruption matérielle en cours de publication nécessite d’invalider tous les historiques de cette page.

```rust
use ir68_2d::{frame::{Frame,Error,Usage},map::Layer};

fn fond(buf: &mut Frame<768,64>, page: &mut Layer<'_>, origine: [i32;2],
        disponible: impl FnOnce(Usage) -> bool, envoyer: impl FnMut(u16,u16,&[u16]))
        -> Result<Option<Usage>,Error> {
    let pret = buf.prepare(page, |p,f| f.layer(p,Some(origine)))?;
    if !disponible(pret.usage()) { return Ok(None) }
    Ok(Some(pret.publish(envoyer)))
}
```

La réservation de sprites utilise 24 mots de 16 bits. Le calcul du pic utilise 225 compteurs signés de 16 bits. Chaque intervalle vertical ajoute une entrée et une sortie. Un parcours final des 224 lignes donne la première surcharge ou le pic. Une salve déclare les tirs effectivement visibles, même lorsque leur position n’a demandé aucun transfert. Les plans en anneau occupent chacun 21 colonnes sur toute la hauteur. Le tableau des commandes emploie trois mots par série et le tampon de données un mot par valeur. Prévoir aussi les métadonnées, le brouillon des historiques et les temporaires sur la pile du 68000.

`Usage::cycles` applique les coûts fournis par le pilote. Le modèle additionne le coût fixe, les mots, les ouvertures de série et les changements de pas. Le compteur switches suppose un pas initial de 1 et inclut le retour à 1. Le pilote doit éviter les reprogrammations inutiles ou les intégrer au prix d’une série. `Usage::schedule` réemploie anchor::Window et refuse une publication qui glisserait à la période suivante. L’offset vient de la publication précédente. Le travail CPU doit inclure toute la préparation jusqu’à l’envoi. Le pilote gère l’attente et les interruptions. Utiliser des bornes étalonnées sur la cible. Aucune cadence n’est déduite des seules capacités W et R.

Les cinq scénarios supplémentaires dans tests/cadre.rs sont réservés au banc SER5. Ils couvrent l’abandon d’un brouillon, les capacités insuffisantes, une collision d’emplacements, les limites par ligne et la fenêtre vidéo.

## Caméra et présentation entre deux pas PAL en 0.7

### Choisir le comportement

`Camera::focus` conserve le centrage direct. Pour un personnage de plateforme, créer un `view::Tracker` persistant à partir de sa position initiale. La cible de la caméra est le milieu du bord inférieur de sa boîte de collision, en Q8. Le déplacement des pieds reflète les pentes et la position des ascenseurs après résolution des contacts.

```rust
use ir68_2d::{platform::Body, view::{Follow,Tracker}};

fn suivi(joueur:&Body<'_>) -> Option<Tracker> {
    let reglage = Follow::new([160,144],[24,8],32,[6*256,4*256])?;
    Some(Tracker::new(reglage,joueur))
}
```

Dans cet exemple, les pieds peuvent se déplacer de X 136 à 184 et de Y 136 à 152 sans faire défiler la scène. En l’air, la limite supérieure passe de Y 136 à 104 pour absorber les sauts courts. La marge de descente ne change pas. Le déplacement maximal de la caméra est de 6 pixels sur X et de 4 sur Y par pas PAL. Régler ces vitesses selon le jeu, une caméra trop lente peut perdre un personnage rapide. Une vitesse nulle bloque l’axe après l’initialisation. Le suivi est borné par la carte de collision, y compris si elle est plus petite que l’écran. Recentrer avec snap au changement de niveau ou à la téléportation.

### Une horloge commune

Appeler `PalInput::refresh` une fois par rafraîchissement matériel. Pour chaque Some, faire avancer les plateformes, appliquer les commandes et résoudre le mouvement. Appeler ensuite `tracker.step(&joueur, trajet.contacts.ground)` une fois. Pour None, ne pas déplacer la simulation. Dans les deux cas, préparer la vue avant le rendu.

```rust
use ir68_2d::{platform::Moving, play::PalInput, view::{Tracker,Phase}};

fn positions(suivi:&Tracker, entree:&PalInput, plateforme:&Moving)
    -> Option<([i32;2],[i16;2],[i16;2])>
{
    let phase = Phase::from_pal(entree.clock());
    let vue = suivi.sample(phase);
    let joueur = vue.screen(vue.hero)?;
    let support = vue.screen(plateforme.sample(phase))?;
    Some((vue.camera.pixels(), joueur, support))
}
```

`View::screen` convertit une position monde Q8 avec l’origine entière du plan principal. None signale une coordonnée qui ne tient pas dans un i16. Le découpage au bord de l’écran reste assuré par les sprites. Appliquer `vue.camera.layer([128,64])` à un autre plan pour un déplacement horizontal à demi-vitesse et vertical au quart.

La présentation interpolée relit les deux derniers états de simulation. Elle a un pas de retard sur la chronologie PAL, soit 20 ms. Les commandes et collisions restent au pas courant. Pour un affichage immédiat, utiliser `Phase::LIVE` pour tous les éléments du même groupe. Ne pas mélanger le personnage interpolé avec une plateforme immédiate. Pour les autres éléments mobiles, appeler phase.between avec leurs deux positions Q8. Si un déplacement dépasse la plage signée de 16 bits en Q8 sur un axe, les deux coordonnées passent à la position courante.

### Calcul 68000

La fraction provient des cycles de retard de timeline::Pal. Les intervalles source et matériel valent respectivement 1 875 et 1 584 unités de 128 cycles. Leur rapport se réduit à 528/625. Le calcul Q15 utilise un produit signé 16 × 16 et un décalage. La position visuelle n’est jamais réinjectée dans la simulation. Les rapports de parallaxe 0, 64, 128 et 256 utilisent des constantes ou des décalages. Les autres, y compris négatifs, utilisent deux produits signés avec correction de la partie haute.

Les scénarios de tests/camera.rs sont préparés pour SER5. Examiner aussi la perception du délai, les changements de direction, le verrouillage vertical aux demi-tours d’ascenseur et le coût complet en situation de jeu.

## Présentation au temps courant en 0.8

Le module ahead est facultatif. Pour un défilement régulier, employer le mode Budget::One de l’exemple responsive. Son rôle est de retirer le pas de retard de l’interpolation entre les deux derniers états confirmés. La simulation PAL et la lecture à chaque rafraîchissement restent inchangées.

### Ordre des opérations

1. Créer un Ahead avec l’état de mouvement initial. Dans l’exemple Runner, chaque copie conserve un Body, un Tracker et une Shuttle. Les données immuables de la carte restent partagées.
2. Appeler PalInput::refresh une seule fois par rafraîchissement. Conserver le résultat pour la simulation. La commande effective est Some au pas PAL, None entre deux pas. PalInput::pending indique les boutons attendus au prochain pas si la manette ne change plus. Les fronts consommés ne sont pas répétés.
3. Appeler Ahead::refresh avec cette commande et une hypothèse pour le pas suivant. Si la dernière prévision correspond à la commande effective, les deux états échangent leurs rôles par changement d’indice. Sinon le mouvement confirmé est recalculé. Un événement est livré uniquement pour une commande effective.
4. Utiliser exclusivement Output::visual pour préparer le dessin à la phase Output::phase. Le Tracker et la plateforme de cette copie contiennent alors le segment du présent vers le prochain pas. Appliquer la même phase à tous les objets liés. En mode LIVE, visual est l’état confirmé.
5. Les dégâts, les sons, le score, les déclencheurs, la logique des ennemis et la publication vidéo se fondent sur les événements confirmés et l’état courant. Ne pas émettre ces effets depuis Motion::advance. Une projection peut être abandonnée.

### Contrat de validité

La clé compare exactement les entrées pertinentes. Tous les autres facteurs doivent faire partie de l’état privé de mouvement ou être immuables. Dans l’exemple, un appui sur saut est une impulsion, la descente un niveau et le déplacement horizontal une valeur Q8. Ajouter à la clé les facteurs nécessaires à chaque jeu. Ne pas conserver d’horloge externe, de hasard global ni d’objet mutable partagé dans advance.

Sur changement de carte, intervention d’un autre objet, correction réseau ou téléportation, utiliser edit avant de consommer la prévision. Recentrer aussi le Tracker avec snap si nécessaire. Donner None comme prochaine commande empêche de préparer la suivante. Pour ignorer également une prévision déjà préparée, l’invalider par edit avant refresh. Le filtre continuous peut suspendre la présentation d’un pas discontinu sans interdire sa confirmation future. L’exemple masque les écrasements et les déplacements qui dépassent la plage d’interpolation.

### Arbitrage sur 68000

Budget::One autorise au plus un appel de mouvement par rafraîchissement. Si le nouveau mouvement doit être recalculé après une prévision incorrecte, le dessin reprend directement l’état confirmé. Une légère correction ou une cadence de mouvement momentanément plus proche de 50 Hz reste possible lors de changements fréquents. Budget::Rebuild permet un second appel pour reconstituer immédiatement la prévision si la charge CPU le permet. Ne l’activer qu’après mesure.

L’anticipation repose sur une simulation bornée du prochain déplacement avec la physique habituelle. Le segment dessiné entre deux positions résolues reste une interpolation linéaire et ne reproduit pas toutes les trajectoires intermédiaires, en particulier lors des collisions obliques. Les fonctions de 0.7 restent disponibles pour un affichage immédiat sans prévision ou une interpolation strictement historique.

Les cinq scénarios supplémentaires dans tests/anticipation.rs couvrent le cycle de 625 rafraîchissements, le demi-tour, la modification extérieure, les fronts et l’arrêt devant un mur. Ils sont réservés au banc SER5.

## Direction instantanée à la fréquence vidéo en 0.9

Pour les jeux où le joueur doit pouvoir faire demi-tour sans correction de prévision, utiliser le chemin direct de examples/scene.rs. Le mouvement est alors décidé au rafraîchissement matériel. La position issue des collisions est la référence du prochain déplacement. Ni prévision ni interpolation historique sur ce groupe. Les entrées lues à ce rafraîchissement agissent sur ce même calcul.

### Brancher la boucle

- Créer un Drive par corps et un Axis par grandeur intégrée indépendamment. Conserver ces états entre les images. Pour la caméra, réserver deux Axis pour ses limites de vitesse. Pour une plateforme, réserver un seul Axis et partager son déplacement résolu entre tous les passagers.
- Lire les boutons à chaque rafraîchissement. Les fronts de saut passent directement par pad68::Buttons. Les systèmes PAL indépendants peuvent toujours avancer via PalInput, sans relancer la cinématique du joueur au même pas.
- Faire avancer les navettes une seule fois avec Shuttle::refresh. Appliquer la vitesse de marche signée et les impulsions. Pour la gravité, convertir son incrément par Axis::take avant de l’ajouter à la vitesse. Les vitesses en entrée et en sortie de Drive::step restent en Q8 par pas PAL.
- Appeler Drive::step une fois avec les plateformes à jour, puis Tracker::refresh. Dessiner la caméra et les personnages en mode LIVE, et les plateformes à leur position courante. Sur téléportation, réinitialiser les fractions du déplacement et les axes concernés, puis recaler le Tracker par snap.
- Ne pas cumuler direct et responsive sur le même état. Les objets mobiles avec lesquels le joueur interagit doivent partager une chronologie compatible. Si le jeu exige le déroulement PAL exact de tous les contacts, conserver le mode de simulation PAL.

### Pourquoi le demi-tour ne nécessite plus de correction

Le rapport de temps entre les deux cadences vaut 528/625. Axis conserve un reste signé dans l’intervalle de −312 à +312. Pour chaque vitesse v et déplacement d, le nouveau reste est l’ancien reste plus 528 × v moins 625 × d. L’addition des pas donne le déplacement demandé à moins d’une demi-unité Q8, hors blocages et recalages. Toute paire de vitesses opposées de même durée retrouve la position de départ en espace libre. Un arrêt ne produit jamais de mouvement résiduel. Une inversion ne doit pas remettre le reste à zéro.

Le cas courant de vitesse constante utilise la base et le reste précalculés. Au changement de vitesse, un produit fournit une première approximation et un produit scalaire retrouve le reste exact. La rectification se limite à une unité. Le calcul du rapport ne demande ni division ni flottants.

### Limites

Ce mode préserve la vitesse moyenne de translation libre. Il modifie les instants de collision, l’intégration des accélérations et parfois la hauteur des sauts par rapport au pas PAL. Les navettes atteignent exactement leurs extrémités et peuvent perdre une fraction du dernier déplacement à la butée. La zone de repos de la caméra, l’inertie décidée par le jeu, le mouvement du support et les arrondis en pixels entiers continuent de s’appliquer.

Pour une carte de test avec suivi horizontal immédiat, choisir une marge horizontale nulle et une vitesse maximale de caméra supérieure à la vitesse du joueur. Conserver le même rapport de parallaxe sur tous les rafraîchissements. La publication peut toujours être refusée si le budget de la page est dépassé.

Les cinq scénarios supplémentaires dans tests/direct.rs sont réservés au banc SER5. Le passage à la cadence vidéo ajoute des résolutions de collision par seconde face au mode PAL. En contrepartie, le chemin direct ne simule aucun pas futur et ne conserve aucune seconde copie spéculative du corps.

## Ancrage au pixel près en 0.10

Pour une caméra qui suit immédiatement le joueur sur X, initialiser Runner::camera avec side_camera dans examples/scene.rs puis utiliser direct à chaque rafraîchissement. La méthode Follow::lock reçoit deux booléens pour X et Y. Chaque valeur vraie verrouille l’axe concerné au point de suivi. Une valeur fausse conserve le réglage de cet axe.

| Réglage initial | Comportement |
|---|---|
| Follow::new seul | Marges et vitesses de suivi habituelles |
| follow.lock([true,false]) | X suit le déplacement résolu, Y conserve la marge de saut et le plafonnement de vitesse |
| follow.lock([false,true]) | Défilement vertical immédiat, suivi horizontal réglable |
| follow.lock([true,true]) | Ancrage des deux axes sur le personnage |

Un axe verrouillé ignore ses marges et sa vitesse maximale. La caméra repart à chaque image des coordonnées du personnage après résolution des contacts et du transport. Aucun déplacement de caméra en attente ne doit être rattrapé en cas de brusque arrêt ou de changement de sens. Les limites de la carte restent prioritaires. À proximité d’un bord, le personnage se déplace donc normalement dans l’écran. Le mode LIVE demeure nécessaire pour éviter la latence de l’interpolation.

### Cas des largeurs impaires

Un corps large de 15 pixels a son centre géométrique à 7,5 pixels du bord gauche. Si la caméra suit ce centre puis que les coordonnées du décor et du corps sont chacune ramenées au pixel inférieur, le bord gauche peut osciller d’un pixel selon la fraction du déplacement. Sur X verrouillé, le point de suivi est le pixel central, à 7 pixels dans cet exemple. La fraction Q8 du déplacement est préservée. La physique conserve le centre géométrique exact.

Tant que la caméra ne touche aucun bord de la carte, le coin gauche du corps à l’écran vaut toujours l’ancre X moins la moitié entière de la largeur. Garder la même origine pour le dessin du sprite et pour la carte, avec View::screen et Camera::pixels. Si l’image d’animation a une largeur différente, la caler sur le corps avec un décalage d’origine cohérent entre les deux orientations.

### Chemin 68000

Lors d’une inversion à vitesse absolue constante, Axis::take inverse les signes de la base et du reste de vitesse sans recalculer les produits. La fraction accumulée au fil des déplacements ne change pas de signe. Le cas de vitesse minimale signée reste dans le chemin de vitesse inchangée quand elle se répète. Les changements de valeur absolue de la vitesse passent toujours par le calcul habituel.

Le verrouillage d’un axe utilise une valeur réservée hors du domaine admis par Follow::new. Il n’ajoute aucun champ à Tracker et évite le calcul de la limite de vitesse sur cet axe. Le coût total dépend encore de la scène, des transferts et du pilote. Les cinq scénarios de tests/ancrage.rs sont destinés à SER5. Inclure au banc les demi-tours en pleine course avec des sprites de largeur impaire, les passages de colonnes et le transport en diagonale.

## Scènes de 96 colonnes au plus en 0.11

Pour un décor de 21 colonnes, un héros de deux colonnes et une salve de 32 tirs, la somme des réservations vaut 55. Même si tous ces objets se croisent sur une seule ligne, la charge de la scène ne peut pas dépasser 55 colonnes à cet endroit. La fonction compose_bounded de examples/scene.rs utilise cette propriété. Elle peut aussi convenir à deux plans de 21 colonnes avec le même personnage et les mêmes tirs si la fenêtre de transfert le permet.

### Choisir le mode de préparation

- Utiliser Frame::prepare_bounded si la somme de toutes les colonnes réservées est au plus égale à 96. Le nombre retenu pour une salve est sa capacité entière, même si elle est vide. Déclarer une fois toutes les réservations de la page, y compris les groupes immobiles et les objets à masquer. Les sprites extérieurs à cette déclaration ne sont pas couverts par la garantie.
- Utiliser Frame::prepare si la scène réserve davantage de colonnes en les répartissant verticalement, ou si le jeu a besoin du pic exact. La signature existante reste disponible. Les deux modes peuvent se succéder sur le même Frame et sur les mêmes historiques.
- Pour partager la description de la scène, prendre un paramètre const EXACT:bool dans une fonction qui reçoit Canvas<'_,W,R,EXACT>. Le compilateur spécialise cette fonction pour chaque mode utilisé. Voir Page::draw dans l’exemple. Une fonction qui reçoit seulement Canvas<'_,W,R> sélectionne le mode exact par défaut.

### Émission et limites

Le dessin utilise les mêmes méthodes layer, actor et volley. BoundedReady::usage et BoundedReady::publish renvoient BoundedUsage. Les méthodes words(), runs(), switches() et reserved() donnent les décomptes. Le nombre réservé est une borne du pic et ne dépend pas du nombre de tirs effectivement visibles. Seul Usage::peak du chemin exact donne le pic calculé à partir de la couverture déclarée.

Le coût du transfert et l’admission dans la fenêtre utilisent toujours cycles et schedule. Les mots et les séries nécessaires au dessin ne diminuent pas automatiquement avec cette optimisation. Abandonner la valeur préparée conserve les historiques et ne publie aucune commande.

BoundError::Reservations indique le total réservé si la préparation a abouti mais que ce total dépasse 96. Dans ce cas, le jeu peut choisir le chemin exact. Prévoir ce choix en amont pour éviter de refaire le travail au même rafraîchissement. Les rappels doivent pouvoir être rejoués sans faire avancer la simulation ni modifier les ressources externes. BoundError::Frame distingue les erreurs déjà connues, notamment les chevauchements, les dépassements de tableaux et les transferts invalides. Ces erreurs peuvent apparaître avant le contrôle du total.

### Coût du chemin borné

Le tableau de couverture reste alloué dans Frame pour permettre le retour au mode exact. Le chemin borné ne le remet pas à zéro, ne le remplit pas et ne le parcourt pas. Les méthodes de réservation communes traitent les colonnes par mots de 16 bits, avec recherche de la première colonne fautive uniquement sur conflit. Les contrôles de capacité et d’adressage restent actifs.

Les cinq scénarios supplémentaires dans tests/colonnes.rs sont destinés à SER5. Ils couvrent les deux modes jusqu’à 96 réservations, le retour au mode exact pour 97, les frontières de mots et de table, la première collision de réservations, les refus et l’abandon d’une page. Mesurer séparément la préparation et la publication du pilote sur le programme lié.

## Effets simultanés et décision à la compilation en 0.12

Le module fx sert à choisir une technique de dessin pour un groupe complet. Tous les profils doivent conserver les mêmes effets, aux mêmes instants et avec le même résultat graphique. Les événements de jeu, les dégâts et les collisions gardent leur calendrier indépendamment de ce choix. Le module ne dessine aucun contenu et ne réduit jamais le nombre demandé.

1. Définir Limits avec la fenêtre, les tarifs du pilote, la charge prioritaire, la réserve CPU et les capacités disponibles. Compter également les interruptions, la préparation des pages et les traitements de fin de publication dans work.
2. Déclarer une Variant par technique. Le surcoût partagé va dans shared, le surcoût marginal dans each. Les coûts en ROM et RAM concernent le groupe entier. Prévoir le cas où toutes les poses évoluent à la fois, le masquage, les changements de pas et les coupures de séries.
3. Appeler Limits::select dans une constante de la scène, en classant les techniques par ordre de préférence. Le résultat donne l’indice de la première méthode admissible et les marges estimées. None exige de revoir le profil ou le rendu. Le calcul conservateur par réservations s’applique jusqu’à 96 colonnes. La fenêtre précédente peut avoir été utilisée en entier.
4. Le dessin reste soumis aux contrôles de Frame. L’estimateur ne connaît ni les adresses ni le placement des sprites. Il ne prouve ni l’équivalence visuelle des méthodes ni la tenue de la cadence. Le tarif fixe de Timing est ajouté une seule fois grâce à Usage::cycles.

Dans examples/scene.rs, EFFECTS compare deux hypothèses synthétiques pour douze effets visuels. Le second profil suppose une mise en commun de six séries pour deux colonnes de deux tuiles par objet, sur page initialisée. Le frontal Rust choisit le profil pendant la compilation. Les tarifs et la charge du jeu sont fictifs. Ce cas ne décrit aucune ROM commerciale. Quatre scénarios différés sont fournis dans tests/effets.rs.

## Effets de 32 × 32 pixels en 0.13

Utiliser volley::Quads pour un ensemble d’effets de même taille dont les images changent indépendamment. Une animation comporte des poses de quatre tuiles dans l’ordre haut gauche, bas gauche, haut droite, bas droite. Chaque tuile garde son numéro, sa palette et ses inversions. Quad reprend le coin supérieur gauche à l’écran et emprunte la pose. On peut emprunter les quatre tuiles de la valeur courante d’un Player ou d’une table d’animation.

### Raccordement

1. Réserver un Quads<N> par page physique. N vaut de 1 à 48, avec deux colonnes par élément. Conserver cet historique avec le plan, les acteurs et les tirs dans la structure transmise à Frame.
2. Préparer un Pool<Quad<'_>,N> à partir des objets visibles ou potentiellement visibles. Conserver l’ordre de priorité voulu par le jeu. Traiter un refus de spawn au niveau du jeu. Les effets n’ont aucune autorité sur les dégâts ou sur les dates de collision.
3. Appeler out.quads dans le même Canvas que le reste de la scène, une fois par groupe à chaque publication. Un pool vide retire les effets qui restent affichés. Les exemples grouped_effects et grouped_effects_exact illustrent les deux chemins. En accès direct, Quads::draw renvoie le nombre d’effets au moins partiellement visibles. Le pilote doit consommer les données immédiatement et restaurer le pas 1 à la fin.
4. Appeler invalidate après une réutilisation des emplacements ou l’interruption d’une écriture déjà commencée. Une page abandonnée avant publish conserve son ancien historique.
5. Pour préparer le zoom sans afficher d’effets, publier un pool vide sur chaque page avant le jeu. Ce premier envoi initialise le zoom et masque toutes les colonnes. Les données de tuiles sont ensuite écrites à l’apparition des objets.

### Transferts par groupe

Les quatre mots de chaque colonne sont répartis en quatre séries SCB1 au pas 64. Les coordonnées suivent au pas 1, horizontalement puis verticalement. Le premier affichage ajoute le zoom. Les différences sont suivies séparément pour chaque série, avec regroupement des écarts entre sa première et sa dernière modification. L’adresse de départ tient compte du pas.

| Situation sur une page pour 12 effets | Mots au maximum | Séries au maximum |
|---|---:|---:|
| Initialisation à vide | 48 | 2 |
| Premier affichage complet sans initialisation préalable | 168 | 7 |
| Toutes les poses et positions changent après initialisation | 144 | 6 |
| Translation horizontale seule, mêmes colonnes visibles | 24 | 1 |
| Même dessin sur la même page | 0 | 0 |
| Disparition de tout le groupe initialisé | 24 | 1 |

La visibilité est traitée avant l’encodage des positions. Une seule colonne est dessinée si l’autre sort entièrement à gauche ou à droite. Les colonnes restantes sont compactées dans l’ordre du pool. Une entrée ou une sortie peut donc provoquer plusieurs changements dans le préfixe visible. Les 32 lignes verticales sont tronquées à la fenêtre pour le calcul de charge. Le mode borné réserve toute la capacité indépendamment du nombre d’éléments visibles.

### Coûts

Utiliser fx::Variant::quads avec initial à true si un premier affichage ou une invalidation peut survenir pendant la phase considérée. Donner à Limits::select la capacité N réservée. Les arguments de temps CPU et de mémoire restent à fournir pour le projet. L’exemple EFFECTS conserve les coûts fictifs de la 0.12. La structuration des séries ne suffit pas à prévoir le temps de préparation sur 68000.

Les six tableaux de mots occupent 24 octets par effet réservé, soit 288 octets pour douze effets, hors compteur, réservation et alignement. La copie de la page lors de prepare a un coût et la pile doit accueillir les temporaires. La mémoire des poses empruntées reste extérieure. Les six scénarios dans tests/groupes.rs sont réservés au banc SER5.

## Précharger un décor sur une page masquée en 0.14

Utiliser cette méthode quand un changement de carte, un saut de caméra ou une nouvelle page risque de demander une reconstruction complète. Prévoir deux réservations disjointes de 21 colonnes chacune. La destination est libre, masquée ou réservée au chargement depuis le départ. Ne jamais lui attribuer les emplacements du plan affiché. La méthode ne nécessite ni copie de la carte ni second tableau de commandes.

### Préparer et publier

1. Créer le plan de destination et appeler layer.preload(origine) avec l’origine finale en pixels. Conserver le Preload obtenu dans la même structure d’historique que le plan actif. L’origine est fixe pendant le chargement. Choisir la prochaine vue assez tôt pour terminer avant son apparition.
2. Sur chaque brouillon de page, continuer le défilement du plan actif avec Canvas::layer. Déduire le coût de ce plan et des autres objets avant de définir la place disponible pour le chargement. Preload::batch(mots,séries) indique le nombre de colonnes admissibles en mémoire. Preload::traffic(n) annonce la contribution exacte de n colonnes au flux. Zéro ne produit aucune écriture.
3. Appeler Canvas::preload sur la destination. La première tranche non vide masque les 21 emplacements. Chaque tranche écrit des colonnes entières de contenu, puis le zoom et X des seules colonnes reçues. Aucun affichage partiel. Le jeu reste responsable du respect du pas et de la fenêtre.
4. Appeler usage().schedule sur l’image complète. Inclure la préparation des colonnes dans le coût CPU. Si la fenêtre ne suffit pas, abandonner le brouillon. Une nouvelle tentative sur la même période doit aussi compter le temps déjà dépensé. Le prochain chargement repart du dernier envoi publié.
5. Quand remaining() vaut zéro, appeler Canvas::activate sur la page suivante avec l’ancien plan, sans déclarer une seconde fois les mêmes emplacements. Réserver 42 mots et deux séries pour masquer l’ancien et exposer le nouveau dans la même fenêtre. Sans plan à retirer, 21 mots et une série suffisent. Le booléen renvoyé concerne le brouillon. Seule la publication change la visibilité enregistrée dans l’historique d’origine.
6. Après publication, visible() indique que finish() peut restituer le Layer actif avec son historique complet. Le prochain dessin à la même origine ne transfère aucun mot. Pour abandonner le chargement, cancel() rend un plan invalidé. Cette opération ne modifie aucun registre et n’efface aucune ancienne vue. En cas d’interruption effective du pilote, réinitialiser tous les emplacements et historiques concernés.

L’exemple transition de examples/scene.rs utilise les mêmes commandes avec le chemin borné. Les réservations des deux plans comptent dans le plafond de 96. Le chemin exact différencie l’occupation réelle de la fenêtre par le plan affiché et les colonnes masquées. Ne pas interrompre la représentation des autres objets de la scène pendant une transition.

### Dimensionnement

Une tranche de n colonnes non nulle coûte 32 × n mots et n + 2 séries. Lorsque les quinze tuiles d’une colonne franchissent la limite de l’anneau de 32 rangées, compter 2 × n + 2 séries. La première tranche ajoute 21 mots et une série. Ces commandes restent au pas 1. Le coût d’un changement de pas à la frontière avec les autres groupes est intégré au décompte global de Frame.

Avec six colonnes par tranche, prévoir au maximum 213 mots et 15 séries au premier passage. Les trois tranches suivantes portent sur six, six et trois colonnes. La cinquième fenêtre permet d’activer le décor complet. Cette latence de préparation suppose un chargement anticipé et ne s’applique pas au mouvement courant. Un changement imprévu de destination hors des données prêtes peut imposer de maintenir l’ancien décor.

Le code de copie vertical commun avance par largeur de grille à partir d’un unique calcul d’indice. Les tuiles hors carte conservent leur valeur de bord. Les six scénarios de tests/precharge.rs sont réservés au banc SER5. Inclure les origines négatives, les coupures de l’anneau, les abandons de tranches, les collisions de réservations et le premier déplacement suivant l’activation.

## Deux versions de l’historique en 0.15

Quand une page contient de nombreux acteurs, tirs ou effets, le renvoi du brouillon par valeur peut coûter de la pile. L’exemple compose_buffered prépare la même scène que compose_bounded en gardant les deux versions de Page dans la RAM du jeu.

1. Réserver un frame::History<Page> par page physique. History::new(page) initialise les deux versions. History::from_pair([active,libre]) permet une initialisation constante quand les deux valeurs sont connues. Dans ce cas, seule la première version doit refléter l’état courant.
2. Appeler Frame::prepare_into pour la couverture exacte ou Frame::prepare_bounded_into si les réservations ne dépassent pas 96 colonnes. À chaque tentative, clone_from recopie l’état publié dans le brouillon. Garder les ressources volumineuses et la simulation hors de Page. Les versions ne doivent pas partager d’état mutable.
3. Réserver la fenêtre avec usage().schedule. En cas de refus, abandonner la valeur Pending. Un essai suivant écrase le brouillon abandonné, y compris si un préchargement l’a déjà fait avancer. Compter la préparation de chaque tentative dans la charge CPU.
4. Appeler publish dans la fenêtre retenue. Le sélecteur change après la dernière série, même si le flux est vide. Un pilote ne doit pas revenir avant d’avoir consommé chaque série. Après un transfert interrompu, les écritures physiques déjà réalisées restent visibles. Invalider les caches concernés via current_mut() avant de reconstruire la page. Pour un préchargement partiellement écrit, reprendre depuis un plan masqué et invalidé.
5. Lire l’état publié avec current(). L’alternance concerne la RAM du jeu. Elle ne modifie ni les réservations de sprites ni les adresses physiques. Le pilote reste responsable de toute permutation matérielle.

L’API par valeur reste disponible pour les pages courtes. Le nouveau chemin emploie la même file, le même contrôle d’admission et la même boucle d’émission. Il demande une version permanente supplémentaire de Page et un sélecteur, avec leur alignement. Il ne supprime pas le coût de la copie initiale et ne garantit pas une amélioration de la cadence. Six scénarios différés dans tests/historiques.rs couvrent le flux vide, les échecs, les deux modes, l’invalidation et l’activation d’un plan.


## Contacts et fin de vague en 0.16

### Plateformes

Appeler Body::bounds après le déplacement et le transport. Le résultat conserve les deux extrémités de chaque axe en Q8. Quand un personnage doit être confronté à plusieurs objets au même instant, calculer ses limites une seule fois puis utiliser Bounds::overlaps pour chaque paire. Les bords droit et inférieur sont exclus. Un contact de bord seul ne crée pas de recouvrement. Body::overlaps emploie la même règle. Refaire le calcul si une résolution modifie la position.

### Tirs

Dans platform, créer Disk::fixed(centre,rayon) pour une tourelle fixe ou Disk::moving(départ,arrivée,rayon) pour une cible mobile. Employer des coordonnées en pixels entiers dans le même repère pour les deux trajectoires. Le rayon est la somme des rayons, de 0 à 255 inclus. Réutiliser la cible pour tous les tirs de ce calibre pendant ce pas.

Appeler disque.hits(ancien,nouveau) avant d’éliminer un tir sorti de l’écran. Les deux mouvements sont supposés linéaires pendant le même intervalle. Si une composante relative reste strictement en dehors de la bande du même côté aux deux instants, toute la trajectoire est hors du disque. Le rejet utilise des comparaisons de mots signés. Les limites de la bande sont saturées au domaine i16. Les différences pour le calcul exact sont formées en i32. Les tangences sont conservées.

Le noyau est ir68_3d::collision::sweep. Il accepte des positions relatives entre −1023 et 1023 et un déplacement relatif de 64 pixels au plus par axe. Le déplacement à borner est la différence des deux déplacements. Au-delà, le noyau renvoie faux, y compris si un contact a eu lieu. Éviter les sauts de caméra entre repères et borner le pas dès la simulation. La fonction hit_disk conserve ses arguments dans le repère relatif. Le filtrage ajoute un coût si la plupart des paires sont proches. Mesurer aussi la situation où tous les tirs touchent la même cible.

L’exemple shooter construit la cible une fois avant le parcours de la réserve. La fonction salvo accepte directement une cible préparée. Chaque appel à salvo avance les projectiles. Pour plusieurs cibles, avancer chaque projectile une seule fois et examiner les cibles dans ce même rappel de Pool::update. Ne pas avancer la simulation pendant la préparation des pages.

### Remise à zéro

Pool::clear retire tous les éléments. Pour un type sans destructeur, seules les trois bornes de la réserve sont modifiées. Les anciennes données restent dans les cases inaccessibles. Chaque nouvelle insertion écrit sa case avant de la rendre visible. Les types à destructeur empruntent le parcours existant de Pool::update afin de libérer les éléments actifs. Ne pas réinitialiser la page vidéo en même temps. Lors du prochain dessin de chaque page physique, les historiques de Volley et Quads doivent pouvoir masquer les colonnes disparues.

Les huit scénarios de tests/contacts.rs restent à exécuter sur SER5. Ils couvrent les bords en Q8, la tangence, le mouvement relatif, les limites signées, le rapprochement avec sweep, les trous après réemploi, les destructions et la capacité nulle.


## Composition Amiga hors ligne en 0.17

Le module amiga est compilé uniquement sur l’hôte. Il fonctionne sur des plans déjà décompressés et correctement identifiés. Chaque Bitmap déclare ses dimensions, sa profondeur, son pas de ligne en octets et son organisation. Les plans d’une même composition doivent donner le même sens à chaque indice de couleur. Si deux feuilles utilisent des tables différentes, ramener les indices à un espace commun avant la composition.

### Préparer une pose

1. Créer une tuile vide avec Composite::new(). Les 256 emplacements sont transparents.
2. Appeler blit pour chaque couche dans l’ordre arrière vers avant. Fournir l’image, le coin source, la taille, le coin destination signé, la clé facultative et le masque facultatif. Toute la zone source doit exister. La destination est découpée aux limites des 16 × 16 pixels. Un rectangle nul est refusé.
3. Le masque possède un seul plan et les dimensions de l’image source. Son pas peut être différent. Un bit nul ou l’indice clé conserve le pixel déjà composé. Un zéro source opaque reste une couleur normale. Le masquage se fait avant le décompte de couleurs.
4. Appeler pack pour une tuile indépendante ou pack_into pour partager une palette. Les deux chemins réemploient le même encodage que Bitmap::tile et le convertisseur de sprites de ir68_3d.

Exemple de raccordement pour un détail placé deux pixels à gauche du bord de la tuile. Le masque accompagne la feuille des détails.

```rust
use ir68_2d::amiga::{Bitmap,Composite,Error,TilePalette};

fn pose(fond:&Bitmap<'_>, details:&Bitmap<'_>, masque:&Bitmap<'_>,
        groupe:&mut TilePalette) -> Result<[u8;128],Error> {
    let mut t=Composite::new();
    t.blit(fond,[0,0],[16,16],[0,0],None,None)?;
    t.blit(details,[8,0],[12,10],[-2,3],Some(0),Some(masque))?;
    t.pack_into(groupe)
}
```

### Partager les couleurs

Créer TilePalette::default() avant la première pose. Chaque nouvelle couleur visible reçoit l’indice libre suivant, de 1 à 15. Une pose refusée avec TooManyColors laisse la palette inchangée. Réessayer la pose avec une nouvelle palette pour conserver ses couleurs si elle en contient au plus quinze. Au-delà de quinze couleurs dans une seule pose, la découper en couches en tenant compte des réservations et des limites de lignes. Aucun rapprochement de couleurs n’est effectué.

Après la dernière pose, indices() donne la liste source ordonnée. ink(table) convertit cette liste via les mots de couleur Neo Geo déjà fournis par le projet. Un indice absent de la table renvoie None. Fournir le résultat à assets::palette::Bank::assign pour la planification des écritures. Finaliser les groupes avant de figer les palettes des animations.

Cette composition permet de préparer des motifs fixes sans superposer des sprites à l’exécution. Une animation indépendante ou un arrière-plan qui défile sous un objet justifient généralement de garder les couches séparées. Comptabiliser les combinaisons supplémentaires dans le budget de ROM graphique. Sept scénarios synthétiques sont réservés au banc SER5 dans tests/masques.rs.


## Partager les motifs de poses en 0.18

Le générateur hors ligne assets::patterns::Bank utilise les symétries de motif::Tile, le dictionnaire d’Atlas et les attributs de sprite::Tile. Les tuiles dont seuls les mots de couleur ou les miroirs changent peuvent ainsi partager 128 octets de plans. Les miroirs des tuiles sont enregistrés dans les deux bits de poids faible des attributs. Pour retourner un objet composé de plusieurs tuiles, il faut aussi permuter leurs positions et combiner les inversions.

### Préparer le dictionnaire

1. Créer une banque avec Bank::new(premier, capacité). La plage est exprimée en tuiles, sans décalage implicite. Ne pas recouvrir une zone déjà réservée par le projet. La limite absolue est Tile::LIMIT, soit 524 288 tuiles ou 64 Mio pour toute la ROM graphique. Le générateur n’ajoute aucune tuile transparente.
2. Préparer un Composite et appeler banque.insert(&pose, &couleurs). Chaque entrée de la table est un mot de couleur Neo Geo déjà déterminé par le projet. Un indice visible absent renvoie MissingColor. Deux indices distincts associés au même mot sont fusionnés. Le noir opaque reste distinct de la transparence.
3. Conserver les résultats, puis copier banque.data() dans la zone réservée, à partir de premier × 128 octets dans le flux de plans. Le conditionnement final en puces reste à la charge du projet. Les numéros restent stables pour un ordre d’insertion fixe.
4. Appeler layers() sur chaque résultat. Une pose entièrement transparente ne réclame aucune couche. De 1 à 15 mots opaques, une couche suffit. De 16 à 30, deux couches aux masques disjoints doivent partager la position et le zoom. Compter les deux réservations dans le budget de ligne, même si les masques ne se recouvrent pas. Une 31e couleur distincte est refusée. Si les deux motifs ne tiennent pas, Full laisse le dictionnaire intact.
5. Pour une scène, rassembler les ink() de toutes les couches simultanées dans un seul appel à palette::Bank::assign. Associer chaque numéro de palette obtenu à la couche correspondante avec tile(numéro). Programmer toutes les écritures nécessaires avant l’affichage. Une pose vide n’efface pas à elle seule une ancienne réservation, le pilote doit la masquer.

### Choisir le mode de production

La méthode pack_into de la 0.17 stabilise la numérotation des couleurs pour un groupe. Elle reste utile pour les animations qui partagent une palette. L’encodage par symétries renumérote les couleurs selon l’orientation canonique. Il peut économiser des motifs et accroître le nombre de palettes nécessaires. Comptabiliser séparément les plans uniques, les palettes simultanées, le nombre de colonnes visibles et le trafic vidéo. Les motifs et les couleurs n’utilisent aucune tolérance. L’identité s’entend après conversion vers les mots de couleur fournis.

Les six scénarios de tests/motifs.rs sont réservés au banc SER5. Le raccordement nécessite la version correspondante de port/ir68_3d/atlas.rs, comprise dans le lot 0.18 avec la bibliothèque 2D.


## Regroupement des séries VRAM en 0.19

Frame::new() conserve les frontières d’origine. Pour autoriser des séries plus longues, construire par exemple Frame::<96,12>::coalesced(96). Le réglage indique la longueur maximale en mots d’une série créée par fusion. Il ne découpe pas une série déjà plus longue. Zéro désactive le regroupement. Le pilote doit savoir consommer entièrement la plus longue série possible.

Seules deux séries successives au même pas et dans la même banque peuvent être réunies. La seconde doit commencer exactement à l’adresse qui suit la dernière écriture de la première, en tenant compte du pas. Les trous, les chevauchements, les changements de pas et la frontière entre 7FFF et 8000 interdisent la fusion. L’ordre des mots reste celui des rappels d’origine. Aucune adresse manquante n’est remplie. Les deux mots de suivi supplémentaires appartiennent au flux, indépendamment du nombre de commandes.

### Exemple de fin de vague

Douze acteurs de huit colonnes sont masqués pour la première fois. Leurs réservations couvrent les colonnes 1 à 96 dans l’ordre croissant. Le pilote écrit les 96 mots de hauteur de 8201 à 8260 en hexadécimal. Les exemples wave_frame et hide_wave utilisent un historique permanent. En présence de trous, prévoir assez de commandes pour le cas non regroupé.

| Limite de fusion | Mots | Séries dans cet exemple |
|---:|---:|---:|
| 0 | 96 | 12 |
| 16 | 96 | 6 |
| 32 | 96 | 3 |
| 96 | 96 | 1 |

La préparation vérifie la capacité en mots avant la fusion. Même si la dernière commande occupe le dernier emplacement libre, elle peut encore être prolongée. La capacité en commandes porte sur les séries réellement conservées. En cas d’échec, abandonner le brouillon. Une page déjà masquée peut ne plus demander aucune écriture.

Les valeurs Usage et BoundedUsage indiquent le nombre effectif de séries après fusion. Les prévisions par objet et Preload::traffic restent exprimées avant rapprochement avec les séries voisines. Elles peuvent servir de bornes prudentes. La fusion ne réduit ni le nombre de mots ni les changements de pas. La tarification de chaque série doit rester valable pour les longueurs admises, notamment quand le pilote utilise plusieurs boucles selon la taille du bloc. Compter le surcoût de la préparation dans le temps de travail avant la fenêtre.

Les quatre scénarios de tests/series.rs et les trois scénarios internes de frame.rs sont réservés au banc SER5. Inclure les essais historiques d’ir68_3d::transfer. Le fichier port/ir68_3d/transfer.rs fourni avec ce lot est requis pour la compilation.


## Changements dispersés dans les salves et les effets en 0.20

Quand les deux extrémités d’un groupe changent souvent et que le centre reste fixe, Canvas::volley_split et Canvas::quads_split permettent de sauter le plus long intervalle inchangé dans chaque registre. Les méthodes draw_split proposent le même choix en émission directe. Un registre conserve au plus deux séries, indépendamment du nombre d’objets. Les méthodes volley, quads et draw gardent le mode à une seule plage par registre.

### Réglage

Passer comme dernier argument de Canvas le nombre de mots inchangés que l’on accepte de réécrire pour éviter une ouverture de série. Timing::gap() donne la partie entière du prix d’une ouverture divisée par celui d’un mot, plafonnée à 65 535. Quand le coût d’un mot est nul, toute la plage est conservée. Calculer le seuil une fois dans une constante de profil, comme KEEP_WORDS dans la scène. L’émission directe reçoit le seuil juste avant le rappel du pilote.

Seul un intervalle strictement plus long que le seuil est sauté. En cas d’égalité entre plusieurs intervalles, le premier est retenu. Le pas ne change pas entre les deux séries d’un même registre. La règle minimise la somme des tarifs de mots et de séries pour ce registre dans la limite de deux séries, avant tout regroupement avec les voisins. Elle n’intègre pas le travail supplémentaire de préparation. Augmenter le seuil si le coût CPU l’exige ou garder la plage unique pour les groupes denses.

### Capacité et fenêtre vidéo

- Volley garde son motif et son zoom groupés. Prévoir cinq séries au premier envoi avec tous les tirs visibles, puis jusqu’à six lors d’un changement de motif avec deux plages sur chaque axe.
- Quads garde les sept séries initiales au maximum. Sur une page initialisée, les quatre registres au pas 64 et les deux axes au pas 1 peuvent demander jusqu’à douze séries. Utiliser Variant::quads_split pour la borne prudente de la phase complète. La borne conserve tous les mots et majore le nombre de séries, même quand les deux maximums ne sont pas simultanés.
- Si le tampon est trop court, la préparation est refusée sans publication. Une nouvelle tentative en mode à plage unique économise des séries mais peut coûter davantage de mots. La réserver seulement si la fenêtre et le temps de préparation le permettent. Préférer un choix anticipé au niveau de la scène.
- Frame::coalesced conserve ses règles. Les deux séries séparées par un intervalle ne peuvent pas fusionner directement. Toujours demander usage().schedule sur le résultat complet et tenir compte du coût de préparation dans work.

Exemple synthétique dans tests/intervalles.rs. Dans un groupe de douze effets de deux colonnes, seuls le premier et le dernier changent de position, de tuile et de palette. Les vingt colonnes du milieu restent fixes. Avec 24 cycles par mot et 400 par ouverture, le seuil est 16. Le modèle prévoit 24 mots et 12 séries au lieu de 144 mots et 6 séries. Le gain de publication serait de 480 cycles avant la prise en compte du travail supplémentaire. Mesurer aussi la situation où toutes les colonnes changent. Les six scénarios du lot restent réservés au banc SER5.


## Poses animées en 0.21

Pour un acteur dont les tuiles changent souvent de numéro en gardant leur palette, utiliser out.actor_gap(page, Some((pose, xy)), KEEP_WORDS). L’exemple animated_actor dans examples/scene.rs emploie la même constante que les effets. En émission directe, utiliser page.show_gap(pose, x, y, KEEP_WORDS, send). Les deux entrées historiques actor et show gardent le seuil zéro.

Le seuil exprimé en mots vient de Timing::gap() ou de ir68_3d::transfer::gap(coût_mot, coût_série). Le calcul est possible à la compilation. Chaque intervalle intérieur de longueur inférieure ou égale au seuil reste dans la série. On ne prolonge ni le début ni la fin. Les colonnes restent indépendantes et le pas physique de 64 mots est conservé. Une colonne identique ne demande aucun transfert de tuiles. Cette règle porte sur les mots SCB1. Zoom, position, hauteur et masquage gardent leur fonctionnement habituel.

La fonction partagée changes_by lit les différences dans l’ordre des indices. L’ancienne pose est consultée directement dans l’atlas emprunté. La fonction changes reste disponible pour deux tableaux de mots. Sans référence antérieure, elle émet toute plage non vide en une fois. Invalider l’acteur après toute réaffectation externe de ses emplacements ou interruption d’une publication.

### Budget d’un changement de pose

Pour une colonne de seize tuiles dont seuls les seize numéros changent, le seuil zéro donne seize mots en seize séries. Dès le seuil un, on écrit trente et un mots en une série. Avec les coûts indicatifs de 24 cycles par mot et 400 par ouverture, la publication seule passerait de 6 784 à 1 144 cycles à position fixe. Cette estimation exclut la préparation et les autres charges de la scène.

Prévoir jusqu’à deux mots par tuile, plus le contrôle de position. Réserver assez de séries dans le cas de changements clairsemés. Un échec par manque de mots autorise une nouvelle préparation au seuil zéro depuis l’historique publié si la capacité en séries et le temps restant le permettent. Utiliser usage().schedule sur la scène complète en incluant le travail de préparation. Les six scénarios de tests/acteurs.rs sont réservés au banc SER5. Le fichier port/ir68_3d/transfer.rs de la 0.21 est nécessaire.

## Défilement par rangées en 0.22

Layer::draw_strided et Canvas::layer conservent leurs signatures. La carte reste rangée par lignes. Une page garde sa propre tête de colonne et sa propre dernière origine. Les deux mots de chaque tuile restent dans l’ordre numéro puis attribut.

Pour les rangées entrantes, la préparation calcule une seule adresse de départ dans la carte, puis avance d’une largeur par ligne valide. Une ligne négative ou située sous la carte emploie la tuile de bord. Le passage de la colonne physique 20 à la colonne 0 découpe la zone commune en deux morceaux au maximum. Quand un morceau tient dans la carte, les lectures et les deux écritures dans les tampons avancent en parallèle. Le chemin de bord accepte les cartes plus étroites que l’écran et les origines négatives.

Ce découpage concerne la lecture des données. Dans un mouvement vertical pur, même avec une tête tournée, chaque rangée produit deux séries de 21 mots au pas 64, suivies à la fin du groupe de la mise à jour des positions Y. Lors d’une diagonale, les colonnes entrantes entières restent séparées pour éviter une double écriture du coin. Le choix du sens de transfert conserve le critère de la version précédente. La génération des X partage la progression de 16 pixels entre plan, préchargement et acteur.

Exemples pour une page déjà initialisée, sans autre commande groupée

| Déplacement | Mots | Séries |
| --- | ---: | ---: |
| 1 pixel vertical dans la même tuile | 21 | 1 |
| 1 rangée verticale complète | 63 | 3 |
| 10 rangées verticales en un appel | 441 | 21 |
| De [0,0] à [16,16] | 112 | 5 |
| De [64,0] à [80,16] après [0,0] | 112 | 7 |

Ces nombres décrivent le flux de commandes avant la fusion éventuelle des séries. Le gain recherché concerne les calculs du 68000 pendant la préparation. Les six scénarios de tests/anneau.rs sont à exécuter sur SER5 avec les essais existants de défilement, de préchargement et de sprites. Mesurer séparément le coût des morceaux intérieurs, des bords et des lignes qui traversent la fin de l’anneau.

## Chargement des colonnes et préchargement en 0.23

Le plan visible et le plan masqué utilisent le même parcours des colonnes. Une bande regroupe des colonnes adjacentes qui couvrent les mêmes lignes. La préparation détermine une seule fois la première ligne lisible, les marges verticales, la coupure de l’anneau à 32 tuiles et l’indice de départ dans la carte. La copie avance ensuite d’une largeur de grille par tuile. Le même tampon de quinze couples numéro et attribut sert à toute la bande.

Pour les diagonales traitées par colonnes, l’ordre reste celui du monde de gauche à droite. En allant vers la gauche, la bande neuve précède les mises à jour partielles. En allant vers la droite, elle les suit. Si le transfert par rangées est préférable, le coin appartient toujours à la bande neuve. La tête physique peut revenir de la colonne 20 à la colonne 0 au milieu de la copie.

Les interfaces de Layer, Preload et Canvas sont inchangées. Prévoir les mêmes capacités en mots et séries. Consulter Preload::traffic avant la préparation et la charge totale de la page avant la publication. Le gain de préparation est attendu principalement lors des reconstructions et des préchargements de plusieurs colonnes.

### Particularité du 68000

Conserver les frontières de fonction de ring_positions, RowWords::publish et Layer::write_columns. Elles séparent le tableau local de son utilisation à un décalage variable. L’assembleur brut de rustc peut perdre cet indice sur la pile du 68000. Toute modification du niveau d’optimisation ou de la chaîne de compilation impose une relecture du code généré et un contrôle sur le banc. Les objets de compilation seuls ne sont pas destinés à la cartouche.

Les six cas de tests/bandes.rs complètent tests/anneau.rs et tests/precharge.rs. Sur la cible, reprendre notamment le trajet [0,0], [64,0], [83,16] avec un motif et un attribut distincts par colonne. Les deux parties de la rangée nouvelle contiennent 16 puis 4 couples. Le X de la première colonne logique vaut −3 pixels et se trouve à la position physique 5 du plan. Vérifier également une origine de préchargement à [−32,−48] avec deux séries par colonne et une tuile de bord distincte.

## Coordonnées et zoom sur 68000 en 0.24

Un tableau constant de 21 mots de zoom natif est partagé par le décor, son préchargement et les acteurs. La tranche envoyée ne dépasse jamais les colonnes concernées. Le décor utilise un seul tampon de travail pour les deux axes. Les valeurs sont transmises lors du rappel au pilote avant réutilisation du tampon.

Le remplissage des positions X successives et des positions Y identiques emploie la même boucle control_words. Elle reçoit un tampon emprunté et un pas de valeur. Ce pas interne vaut 2 048 pour X et zéro pour Y. Le pas d’écriture en VRAM reste un mot dans les deux cas. Ne pas forcer l’intégration de la boucle dans la fonction qui possède le tableau.

Le diagnostic complémentaire de ir68_codegen/stack_words.py vise trois formes de boucle émises par le backend m68k. Il agit dans la chaîne compiler.optimize sur une paire IR et assembleur. Le script compiler.sh de la bibliothèque reste une compilation rustc seule. Les trois essais de tests/registres.rs détaillent la largeur maximale, le retour après découpage, le préchargement fractionné et les axes indépendants. Confirmer sur le banc les mots de contrôle de chaque colonne, notamment les positions intermédiaires et la dernière de chaque série.

## Salves et effets en 0.25

Les interfaces existantes de Volley, Quads, Frame et Canvas ne changent pas. Une seule table de zoom natif couvre maintenant les quatre familles de rendu. Le plan et les acteurs lisent au plus 21 mots, les tirs et les effets jusqu’à 96. La longueur envoyée reste celle du groupe ou de la partie visible pour un acteur.

### Motif de salve

Volley compare les deux mots de la tuile avant le premier rappel. Le premier contient le numéro bas, le second les bits hauts de numéro, la palette et les inversions. Un changement de palette ou de numéro haut seul déclenche une série au pas 64 sur le second mot. Si les deux mots changent, l’ordre reste numéro puis attribut. Lors de l’initialisation, les deux mots et le zoom sont envoyés pour toute la réservation, même si le groupe est vide. Après une écriture extérieure, appeler invalidate sur la page concernée.

### Effets sur deux colonnes

Quads conserve quatre intervalles distincts pour le contenu des colonnes et deux pour les axes. Les quatre premiers correspondent au numéro et à l’attribut de la tuile du haut, puis de celle du bas. Chaque intervalle commence à la première valeur changée et reste vide tant que sa fin vaut zéro. Les mises à jour arrivent dans l’ordre physique croissant. Le mode fractionné mémorise le plus grand trou de chaque registre indépendamment.

La collecte remplit une structure empruntée. La publication appelle explicitement les quatre séries de contenu dans leur ordre matériel. Garder cette séparation sur m68k pour éviter l’indexation d’un tableau de descripteurs sur la pile. Continuer à appliquer la chaîne de compilation IR68 complète avant toute liaison de cartouche. La génération brute de rustc peut notamment placer des sauvegardes MOVEM.L à deux octets d’écart.

Les cinq scénarios de tests/registres_groupes.rs sont réservés au banc. En complément des contrôles de VRAM sur hôte, reprendre sur la cible les changements de palette seuls, les quatre registres modifiés dans des colonnes différentes, les groupes vides et les réservations maximales de 96 colonnes. Mesurer la préparation et la pile sur la chaîne complète. Les plafonds de transfert de la version précédente restent applicables.

## Bords des groupes 32 × 32 en 0.26

Le calcul des colonnes utilise les mêmes bornes que Sprite. Pour un effet à X = −16, seule la colonne de droite reste visible à X = 0. À −15, les deux colonnes sont présentes. À 304, il reste la colonne de gauche. Les limites verticales exclusives sont −32 et 224. Un acteur garde ses numéros physiques et masque les colonnes sorties. Quads compacte les colonnes dans le même ordre de lecture. Le modèle de tests/decoupage.rs relit les mots actifs après chaque déplacement sur une page persistante.

Le calcul horizontal commun reste hors ligne sur 68000 pour éviter une conversion de condition en indice incorrecte observée dans la sortie LLVM 19. Les mots X et Y sont calculés séparément. Le zoom natif reste partagé. Aucune nouvelle commande du pilote ni modification de l’API publique. La taille des cadres avant réécriture IR68 ne donne ni un maximum de pile ni un temps par image.

## Import et effets en 0.27

Les modules anim5 et scanlines prennent en charge le sous-ensemble décrit dans le bilan du lot 28. Anim5 est réservé à la préparation des ressources sur hôte. Ouvrir un FORM ANIM complet, traiter la première image puis appeler advance tant que le résultat vaut Ok(true). Les marques de dirty_tiles sont relatives à la page de référence du delta. Décoder rgb_row de gauche à droite avant de convertir la palette. Les codes HAM ne sont pas des indices de couleur. Les changements de palette entre images et les formats non reconnus sont exclus. Les cycles de couleur annexes CRNG et DRNG ne sont pas joués.

Bands::change reçoit les changements de configuration dans l’ordre croissant des lignes. Résoudre les écritures à la même ligne avant l’appel. La méthode tile précalcule les coupures dans une tuile sur hôte. La méthode changes publie les zones qui diffèrent entre deux configurations. Le pilote reste responsable du choix et du coût des transferts.

demos::Roto produit des adresses de texels Q8 par incréments, sans division dans la boucle. demos::runs distingue les répétitions et suites contiguës du reste de la table. demos::Cycle fait avancer une phase uniquement après publication. cycle_ink garde intact le mot transparent. Les exemples d’appel sont dans tests/imports.rs et tests/effets_demo.rs.
## 0.27.1 • Plans à pas variable

Sur hôte, appeler amiga::gather_plane par plan avec une suite de Strip. Chaque bande redéfinit l’adresse de départ, le nombre de lignes et le modulo signé à ajouter au nombre d’octets lus. Fournir un tampon de la taille exacte. Un échec laisse la sortie intacte. Rassembler les plans obtenus puis utiliser Bitmap::new avec Layout::Separate. Voir tests/modulos.rs.

## 0.28.0 · Colonnes de silhouette

Le module hôte `ir68_2d::assets::silhouette` prépare les graphismes à zoom natif. Le pilote reste responsable de la réservation, des numéros de tuiles, des palettes et du masquage des emplacements inutilisés. Utiliser une colonne indépendante par bande émise. Conserver l’origine de la pose et son ancre initiale, y compris les marges supprimées. Les coordonnées de chaque bande s’ajoutent au coin supérieur gauche initial.

```rust
use ir68_2d::assets::silhouette::{columns, Mode};

// Les tuiles source de 128 octets sont déjà entrelacées et rangées
// colonne par colonne. La C-ROM de sortie commence ici à la tuile 1.
let mut rom = vec![0u8; 128];
let mut plan = Vec::new();
let mut source = [0u8; 4 * 128];
source[128] = 1;
columns(&source, 2, Mode::Repack, |s| {
    let first = rom.len() / 128;
    plan.push((s.x, s.y, first, s.height()));
    rom.extend_from_slice(s.tiles);
}).unwrap();
```

En mode `Aligned`, on peut conserver toute la banque existante et retrouver le premier numéro par `base + (x / 16) * rows + y / 16`. En mode `Repack`, écrire les tuiles dans une nouvelle banque pendant le rappel comme dans l’exemple. Borner la banque à la capacité de la cartouche et tenir compte du coût de la table des positions. Ne pas dupliquer une pose quand le gain est nul. Respecter les éventuelles références partagées. L’entrée est une planche complète de 1 à 16 tuiles de haut et de 1 à 4096 colonnes. Cette dernière limite est celle des coordonnées de préparation. Le pilote doit respecter les limites de l’écran et du matériel.

Une seule palette par colonne, transparence d’indice 0, sans animation matérielle, retournement, chaînage ni réduction. Les trous intérieurs restent présents. Les masques de collision et les dimensions logiques ne changent pas. Une colonne totalement transparente est omise. Aucun calcul de silhouette sur le 68000. L’intégration du parcours des descripteurs dans un pilote de jeu doit être chronométrée séparément.

## Atlas d’imposteurs et banque IRSP

Le module `impostor::atlas` fournit sur l’hôte la projection octaédrique dans les deux sens, un secteur frontal de 9 × 3 directions et une fonction de sélection horizontale pour la construction de tables. La fonction `impostor::elevation` s’utilise aussi sur le 68000. L’élévation est propre à chaque caméra. Les seuils de changement sont à 6 unités, avec retour en dessous de 3. Le jeu choisit l’unité de pente.

La voie normale de compilation des sprites utilise `assets::SpriteBank`. Le découpage est automatique pour toutes les poses, sans paramètre de désactivation. L’outil bas niveau silhouette sert aussi aux études de planches. Ses deux modes effectuent tous deux le découpage. Le compilateur choisit seul celui qui conserve les palettes.

```rust
use ir68_2d::assets::SpriteBank;
let mut source = SpriteBank::new(1).unwrap();
let mut data = [0u8; 256];
data[128] = 1;
let pose = source.push(&data, 2, [8, 32], &[2,2]).unwrap();
assert_eq!(pose, 0);
// Dans le générateur du jeu, enregistrer source.bytes() sous le même
// nom que le module Rust compilé, avec l’extension .sprites.
```

Le [contrat des sorties du compilateur](../ir68_codegen/sprites68.md) décrit les adresses de tuiles et les descripteurs.

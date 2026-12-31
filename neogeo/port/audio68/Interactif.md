# audio68 · Jalons et transitions musicales

Le 68000 signale un changement de situation. Le Z80 choisit le raccord sur l’horloge de la musique, juste avant les attaques du pas courant. Les appels du jeu restent indépendants du nombre d’images par seconde. Le pilote à pages classique reste disponible en assemblant `driver/audio68.asm` seul.

## Préparer une partition

Une **entrée** est un `Point(page, pas)`, numéroté à partir de zéro. Une **sortie** est un `Marker` sur un point, avec des règles décidées par le compositeur. Une même position peut jouer les deux rôles. Après un saut, le Z80 joue immédiatement la destination sans réévaluer son repère au même instant. Cette règle borne le coût et permet de laisser passer une phrase en sautant à elle-même.

1. Définir les débuts de phrase, les reprises et les sorties en fonction de la pulsation, de l’harmonie et de la fin des notes. Le moteur ne déduit pas la tonalité d’un enregistrement.
2. Préparer `music.bin` avec [score::page](src/score.rs). Chaque page contient 32 pas et désigne sa suite naturelle. Les morceaux d’une même partition peuvent occuper plusieurs pages.
3. Déclarer les sorties et compiler `markers.bin` à partir de cette même partition avec [interactive::compile](src/interactive/compiler.rs). Recompiler les deux ensemble après tout déplacement de page. Le compilateur vérifie les adresses, les doublons, les masques, la capacité et les chemins de retour ou de liaison.
4. Si nécessaire, préparer le tempo pas à pas avec `interactive::groove` et `Layer::groove`. Le calcul répartit les fractions de tic du timer B sur la grille. Le compteur de base du jeu doit correspondre à la vitesse passée à `groove`.
5. Assembler [interactive.asm](driver/interactive.asm) dans un dossier contenant aussi [audio68.asm](driver/audio68.asm), `music.bin`, `layers.bin`, `markers.bin`, `drums.bin`, `burst.bin` et `rates.bin`. La commande est `pasmo --bin interactive.asm audio.m1 audio.sym`. Le jeu fournit ses propres banques d’instruments.

## Commandes de jeu

~~~rust
use audio68::{Command, Player, Status, interactive::Cue};
let mut bus = Player::new();
bus.push(Command::Speed(12));
bus.push(Command::Page(0));
let status = bus.cue(Cue::State(2));
assert_eq!(status, Status::Added);
~~~

Utiliser un seul propriétaire du port audio et appeler `Player::service` une fois par VBlank sur 68000. L’accusé confirme la réception par le Z80. La transition peut être plus tardive. Contrôler `Status::Full` et les compteurs d’acquittement. Envoyer les changements d’état une fois et les événements sur leur front.

| Message | Traitement |
| --- | --- |
| `State(0..=3)` | Contexte persistant, évalué à chaque sortie qui le reconnaît. |
| `Trigger(1..=3)` | Événement ponctuel. Le dernier reçu remplace le précédent. Il attend un repère compatible, même à travers une boucle. |
| `Cancel` | Annule l’événement en attente. Une liaison engagée va jusqu’au bout. |
| `Pause` et `Resume` | Coupent les voix et conservent le temps restant, les curseurs et la décision en attente. Les attaques reprennent au prochain pas. |
| `Play`, `Page`, `Stop` | Réinitialisent l’état, l’événement et les curseurs. Pour un raccord musical, demander un événement de sortie. |

Priorité au déclencheur compatible, puis à l’état, puis à `Default`. Sans action, la partition avance normalement. Un événement incompatible reste armé. Les identifiants des événements et des états sont propres à la partition.

## Raccords

| Action | Usage |
| --- | --- |
| `Tracks(mask)` | Modifier les couches au même pas. Bits 0 à 3 pour mélodie SSG, basse SSG, groupe FM et percussions ADPCM-A. |
| `Jump(point, masque)` | Atteindre une autre phrase, éventuellement dans un autre morceau. `None` conserve le masque. |
| `Legato(point, liaisons)` | Tenir les voix sélectionnées durant le premier pas cible. Les bits 0 à 2 correspondent aux deux SSG et au groupe FM. Utiliser uniquement pour des notes communes. Les percussions suivent la destination. |
| `Cycle(curseur, entrées)` | Alterner 2 à 15 reprises par sortie, avec huit curseurs indépendants. Une entrée répétée donne plus de poids à une phrase. |
| `Insert(point, masque)` | Déclencheur ponctuel uniquement. Mémoriser la position et le masque, jouer une séquence temporaire. |
| `Return` | Repère par défaut isolé. Restaurer la position et le masque, puis appliquer le contexte courant au point de reprise. Un événement reçu pendant la séquence attend la sortie suivante. |
| `Bridge { via, until, to }` | Jouer la phrase de liaison de `via` inclus à `until` exclu, puis entrer sur `to`. La transition suit les pages naturelles et ignore les repères intermédiaires. |
| `Stop` | Arrêter à cet endroit sans jouer ce pas. Placer ce repère après la cadence finale. |

Les inserts ont un seul niveau. Les liaisons et inserts ne sont pas interrompus par une nouvelle intention. Les commandes de transport immédiates restent prioritaires. Le pilote ne mélange pas deux flux stéréo.

## Deux partitions de contrôle

- [Exemple interactif](examples/interactive.rs) pour les masques, le legato, le dernier pas de page, les commandes pendant une annonce et le retour dans un contexte modifié. Une note fixe permet de contrôler les écritures de registres.
- [Carte de deux morceaux](examples/landmarks.rs) pour les grilles de Midnight Express (136 BPM, pages 0 à 11) et Turbo Injection (148 BPM, pages 12 à 24). Les pages contiennent ici le rythme, sans les notes des maquettes. Chaque page vaut quatre mesures à 4/4. Vitesse globale 12, un pas par croche. Les entrées ont des noms dans le source. Les pages 0 et 12 introduisent chaque morceau et ne figurent dans aucune liste de reprises.

Dans la seconde carte, `Trigger(1)` demande la conclusion et `Trigger(2)` la liaison vers le morceau suivant. La prochaine sortie se trouve au plus quatre mesures après la réception en lecture ordinaire. Les liaisons durent une mesure pour le premier morceau et cinq pour le second. Une transition engagée termine cette phrase avant de changer de tempo. Le jeu peut armer une autre demande pendant ce temps.

## Coût et vérification

Le [module Rust](src/interactive.rs) conserve la file existante de huit octets et le bit d’acquittement. Les nouveaux identifiants sont 25 à 28 pour les états, 29 à 31 pour les événements et 64 pour l’annulation. Le profil indépendant `scene` utilise ses propres commandes et son propre séquenceur. Ne pas envoyer ces identifiants au pilote moteur spécifique de Lotus 0.8.16.

La table en M1 démarre à $6800. Son index de 1 024 octets donne un numéro de ligne pour chaque pas. Les lignes de 32 octets sont partagées quand leur contenu est identique. La ligne zéro est vide. 127 autres lignes sont disponibles, listes de reprises et descriptions des ponts comprises. Le Z80 utilise $F812 à $F81E et huit curseurs à partir de $F820. Aucune allocation en course.

Depuis ce répertoire, exécuter les tests avec Rust 2021, Pasmo, un compilateur C et le répertoire du cœur Z80 de Geolith.

~~~sh
cargo test --offline
export Z80_CORE=/chemin/vers/geolith/src/z80
export PASMO=/chemin/vers/pasmo
bash tests/check_z80.sh
~~~

Le [banc de test](tests/interactive_z80.c) injecte les NMI et IRQ, contrôle les registres et compare les décisions. Sur la carte à deux morceaux, 1 728 octets de jalons donnent une image de test de 28 746 octets dans la fenêtre fixe de 32 Kio. Les 1 024 pages jouées et les 22 sorties vers l’autre titre sont contrôlées. Sans commande, le même couple position et curseurs revient toutes les 204 pages pour Midnight Express et 34 pour Turbo Injection, après la première exposition. Les phrases individuelles reviennent plus tôt. Le test écrit `pages.csv`. Le cœur Z80 est exécuté avec ports simulés, sans attente BUSY du YM2610. Ces essais ne mesurent ni le mixage, ni la charge avec les deux moteurs, ni la cadence du jeu.

## Références de conception

Implémentation indépendante en Rust et assembleur Z80. Les [marqueurs et déclencheurs](https://github.com/scummvm/scummvm/blob/4dfacbfb40d9f98c583c3204275b7514a695b8bf/engines/scumm/imuse/imuse.cpp#L993-L1009), les [sauts conditionnels](https://github.com/scummvm/scummvm/blob/4dfacbfb40d9f98c583c3204275b7514a695b8bf/engines/scumm/imuse/imuse_player.cpp#L467-L480), les [commandes de partie](https://github.com/scummvm/scummvm/blob/4dfacbfb40d9f98c583c3204275b7514a695b8bf/engines/scumm/imuse/sysex_scumm.cpp#L146-L185) et la [gestion des états et séquences](https://github.com/scummvm/scummvm/blob/4dfacbfb40d9f98c583c3204275b7514a695b8bf/engines/scumm/imuse_digi/dimuse_scripts.cpp#L247-L307) de ScummVM ont servi de références fonctionnelles. Le format audio68 est spécifique à la Neo Geo. Il ne lit pas les partitions iMUSE et n’embarque aucun code ni morceau de ScummVM.

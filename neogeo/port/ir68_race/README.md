# ir68_race • Conduite, courbes et classement

Bibliothèque Rust `no_std`. Les trois fonctions sont indépendantes de la NeoGeo. La démonstration complète est dans `port/ionrift7`. Le paramétrage se fait à la compilation. Le pilote de jeu conserve le contrôle des entrées, de la caméra et du rythme de la simulation.

## Faire réagir un adversaire

Utiliser un `Rival` par concurrent visible et un identifiant non nul, stable pendant son passage. L’état requiert huit octets. En remplaçant le concurrent d’un emplacement, changer son identifiant pour réinitialiser automatiquement sa trajectoire. Appeler `Driver::step` une fois par tick de simulation, même quand une présentation est sautée. Le point de départ `path` doit rester stable pour cet identifiant.

```rust
use ir68_race::{Driver, Rival};

let driver = Driver {
    notice: 360, commit: 148, clearance: 18,
    dodge: 24, stride: 2, interval: 2,
};
assert!(driver.valid());
let mut car = Rival::default();
assert_eq!(driver.step(&mut car, 5, 28, 32, 500), 28);
assert_eq!(driver.step(&mut car, 5, 28, 32, 310), 26);
assert_eq!(driver.step(&mut car, 5, 28, -40, 300), 26);
assert_eq!(driver.step(&mut car, 5, 28, -40, 290), 24);
assert_eq!(driver.step(&mut car, 5, 28, 20, 148), 24);
```

| Paramètre | Effet |
| --- | --- |
| `notice` | Début de réaction à une profondeur Z inférieure ou égale à cette valeur |
| `commit` | Gel de la voie courante à Z inférieur ou égal au seuil |
| `clearance` | Écart latéral strictement inférieur à ce seuil pour déclencher la manœuvre |
| `dodge` | Amplitude demandée, 0 pour maintenir sa voie |
| `stride` | Déplacement maximal sur un pas actif |
| `interval` | Nombre de ticks entre deux pas actifs |

Vérifier `valid()` avant de construire la ROM. Les positions latérales du pilote et du concurrent utilisent le domaine signé de −64 à 64. La profondeur est mesurée depuis la caméra. Dans Ion Rift, une unité longitudinale représente 0,5 m et le joueur est à Z = 96. Une valeur de `commit` supérieure à 96 stabilise le passage avant d’atteindre le joueur.

La première décision fixe un objectif de déport à l’opposé du joueur. À égalité, la parité de l’identifiant départage les deux côtés. Si la destination dépasse la marge latérale de 60, le sens s’inverse. Le véhicule rejoint progressivement sa destination puis conserve sa voie. Si le conducteur manque de temps, le verrouillage arrête le mouvement à la position atteinte. Cette règle évite le changement de direction à chaque mouvement du joueur. Elle ne modélise ni l’inertie complète, ni les interactions entre plusieurs adversaires.

Dans `ionrift7/main.rs`, `rival_lane` choisit le profil dans `settings::DRIVERS`. Huit emplacements indexés par les trois bits bas de l’identifiant suffisent aux six objets consécutifs de la fenêtre. La voie obtenue est arrondie au cran graphique le plus proche parmi 33 positions et mémorisée pour le dessin, les coups et les contacts. Les positions des sprites suivent la section locale via `ir68_guide`. Les navettes orange et turquoise demeurent neutres et gardent leurs propres profils `LANES`.

## Construire un parcours

`bend` interpole une paire de composantes signées entre les clés régulièrement réparties. La dérivée est nulle à chaque clé. Fournir au moins deux points, une longueur non nulle et une abscisse comprise entre 0 et la longueur, bornes incluses. Le calcul à précision étendue est prévu pour le générateur hôte.

```rust
use ir68_race::bend;
let keys = [[0, 0], [64, -16], [0, 0]];
assert_eq!(bend(&keys, 100, 200), [64, -16]);
assert_eq!(bend(&keys, 150, 200), [32, -8]);
```

Les clés d’Ion Rift définissent une déviation et une pente locales en 1/128. Changer les valeurs dans `course.rs` puis reconstruire l’atlas, les paramètres de caméra et les tests de l’arme. Les quatre secteurs possèdent chacun 832 vues. Les portions extérieures centrales partagent la chaussée et les ouvrages d’art. Les approches disposent de leurs propres tables de projection. Le point final d’une section et le point initial de la suivante doivent rester compatibles. Cette méthode permet de créer un circuit original. Pour un circuit réel, prévoir des données de géométrie, d’altitude et de dévers indépendantes.

## Insérer un résultat

Le classement a une capacité constante choisie par le jeu. Une entrée occupe dix octets. Le secteur zéro signale une ligne libre, les secteurs jouables commencent à 1. Le résultat est le rang à partir de zéro, ou la capacité si le candidat ne se qualifie pas. Les égalités respectent l’ordre d’arrivée. La saisie et le stockage sont à la charge de l’appelant.

```rust
use ir68_race::{insert, ResultLine};
let mut scores = [ResultLine::default(); 2];
let n = insert(&mut scores, 310, 3);
scores[n].initials = [66, 90, 65];
assert_eq!(insert(&mut scores, 2130, 4), 0);
assert_eq!(scores[1].initials, [66, 90, 65]);
assert_eq!(insert(&mut scores, 310, 3), 2);
```

Ion Rift utilise cinq lignes en RAM de travail. Les scores restent disponibles entre les parties tant que le jeu est chargé. Le mode entraînement est exclu. La bibliothèque n’écrit ni sur une carte mémoire ni dans la mémoire de sauvegarde MVS.

## Reproduire les essais

Les tests unitaires parcourent les voies et les positions du joueur, vérifient la vitesse de déport, le verrouillage, la réutilisation d’un emplacement, l’ordre des scores et les nœuds de courbe. `ionrift7/run.py` compare le résultat du 68000 à la compilation Rust hôte et vérifie l’ordre en mémoire vidéo. `records.py` joue plusieurs parties consécutives uniquement via la manette et relit les lettres et les chiffres dans la couche FIX.

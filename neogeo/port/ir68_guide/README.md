# ir68_guide · Profils de conduite

Un profil distingue le tracé fourni par le jeu, la réaction au pilote, la pose sur la surface et l’ordre de dessin. Les fonctions de conduite sont indépendantes du matériel vidéo. La préparation des sections avec `Surface::sample` demande la compilation hôte avec `--cfg 'feature="bake"'`. La cartouche lit des tables entières et projette les points dans la vue en cours.

## Choisir une ligne

Le centre vaut 0. La gauche vaut −64 et la droite +64. `Steering::Fixed(n)` fixe la distance au centre. `Steering::Yield` passe progressivement de `cruise` à `refuge` selon la position du pilote du même côté. Les bornes `start` et `end` règlent le début et la fin du mouvement. La courbe est cubique, avec une pente nulle aux extrémités. Cette réaction dépend de la position latérale actuelle. Elle ignore la distance entre véhicules et ne prédit pas les collisions.

`RacingLine::Authored` reprend la position signée du tracé. `Respond` en conserve le côté, applique la règle puis restitue le signe. Une position centrale reste centrée. Pour un choix différent sur chaque côté, configurer deux `Stream` indépendants.

```rust
use ir68_guide::{Priority, RacingLine, Steering, Stream};
let rule = Steering::Yield { cruise: 53, refuge: 16, start: 20, end: 55 };
let lane = RacingLine::Respond(rule);
assert_eq!(lane.lane(-40, 60), -53);
assert_eq!(lane.lane(-40, -60), -16);
assert_eq!(lane.lane(40, 60), 16);
let flow = Stream {
    steering: rule, origin: 367, speed: -5, height: 6,
    bank_q8: 256, priority: Priority::ByDepth,
};
assert!(flow.priority.foreground(94, 96));
assert!(!flow.priority.foreground(96, 96));
```

`origin` et `speed` sont une position et un déplacement signé par tick dans les unités du jeu. Ion Rift les passe à `ir68_traffic::gap`, sur une boucle de 1 024 unités avec deux navettes espacées de 512. La position du pilote est convertie dans le repère du côté considéré avant `Steering::lane`. Les valeurs 0 à 64 sont des coordonnées transversales, pas des pixels.

## Poser un véhicule

```rust
use ir68_guide::Surface;
let road = Surface { rx: 46, ry: 43, floor: 29, half: 31 };
let side = road.sample(64, 0, 6, 256);
assert_eq!((side.x, side.y, side.lean), (40 * 512, 0, 64));
let outside = road.sample(64, 256, 6, 256);
assert_eq!((outside.x, outside.y, outside.lean), (31 * 512, -23 * 512, 0));
```

Les paramètres sont la voie signée, l’ouverture (0 tunnel, 256 extérieur), la hauteur au-dessus de la piste et le coefficient d’inclinaison (0 horizontal, 128 demi-dévers, 256 pente complète). Le profil combine une ellipse et un plancher, avec une transition de la normale autour du raccord. La hauteur décale le centre selon cette normale. Les coordonnées retournées ont neuf bits fractionnaires, Y positif vers le haut. Un quart de tour vaut 64. Ajouter x et y à l’axe 3D local, puis projeter le point. En entrée ou sortie de tunnel, évaluer la section à la distance du véhicule.

Sur une autre piste, le développeur peut employer `RacingLine` et `Priority` avec ses propres sections transversales. Pour un anneau relevé réel, il faut fournir le tracé, les altitudes, les largeurs et le dévers local. Le modèle elliptique ne donne aucune de ces mesures.

## Régler Ion Rift

Modifier `port/ionrift6/settings.rs` puis reconstruire avec `bash port/ionrift6/build.sh` depuis l’atelier IR68.

- `LANES[0]` commande le trafic de droite, `LANES[1]` celui de gauche. `MIN_Z` et `MAX_Z` bornent la visibilité des navettes. `PLAYER_Z` sert à la projection du pilote et à la comparaison des profondeurs. Le reste du jeu est calibré pour 96.
- `TRACK_LANES` donne 32 positions de −16 à 16, communes au placement initial des objets. `RIVALS` permet de changer uniquement la conduite des adversaires gris. Leur voie est arrondie au cran le plus proche parmi 33 positions. Le calcul du tir et du contact emploie la même voie que la projection. Une modification de ce choix peut changer les scores.
- `TARGET_HEIGHT` et `TARGET_BANK` règlent l’appui des ennemis. `TARGET_ORDER` détermine le plan des six objets de jeu. `Behind` et `Ahead` imposent un côté du pilote. `ByDepth` met devant le pilote tout mobile dont Z est strictement inférieur au sien. À égalité le pilote reste devant. Dans un même groupe, l’ordre des emplacements reste fixe.
- `TUBE` décrit la surface de guidage. Si l’on modifie la géométrie du tunnel, il faut aussi adapter le maillage du décor et la trajectoire du pilote. Le guidage seul ne redessine pas la piste.

Pour rendre les adversaires réactifs, remplacer la déclaration de `RIVALS` par celle-ci.

```rust
use ir68_guide::{RacingLine, Steering};
pub const RIVALS: RacingLine = RacingLine::Respond(Steering::Yield {
    cruise: 48, refuge: 12, start: 16, end: 48,
});
```

`guide_bake.rs` prépare 2 210 poses pour les navettes et 561 pour les cibles. Les 17 ouvertures sont sélectionnées selon la position longitudinale. Les navettes ont huit inclinaisons graphiques et seize tailles. Une ligne réactive pour les adversaires ajoute une table de 33 × 129 octets. La ROM standard élimine cette table. Le jeu sélectionne les valeurs à chaque tick, sans branche spécifique à une image ou à un secteur pour la réaction.

## Vérifier

Les variantes `IR68_FIXED_TRAFFIC=1` et `IR68_RIVAL_TEST=1` s’appliquent séparément à la construction. La première impose voie 53, hauteur 8, demi-dévers et priorité arrière au trafic. La seconde active le profil réactif des adversaires montré ci-dessus. La cartouche standard conserve les adversaires sur le tracé et rend les navettes réactives. Les réglages sont compilés, sans menu dans le jeu.

`check-guidance.sh profiles` compare ces variantes sur les mêmes entrées puis rétablit la ROM standard. Le banc surveille les points projetés et les deux groupes de sprites en mémoire vidéo. Il vérifie qu’un seul groupe est actif par mobile. Les tests de conservation du score concernent uniquement le profil standard. Une navette orange ou turquoise reste neutre, même lorsqu’elle passe au premier plan.

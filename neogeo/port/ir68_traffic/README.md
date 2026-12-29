# ir68_traffic

Ce module Rust `no_std` sépare le mouvement longitudinal, la taille du sprite et le placement de décors en perspective. Il ne dépend ni de la manette ni du pilote vidéo. Le compilateur produit une bibliothèque hôte pour la fabrication des décors et une bibliothèque cible pour la course.

## Deux files en sens opposés

```rust
use ir68_traffic::{gap, detail};
let camera = 100;
let tick = 30;
let z = gap(camera, tick, 113, 4);
let autre = gap(camera, tick, 367, -5);
assert_eq!((z, autre), (133, 117));
assert_eq!(gap(camera, tick, 625, 4), z ^ 512);
assert!(detail(autre) >= detail(z));
```

`gap(camera, tick, origin, speed)` renvoie une profondeur entre 0 et 1023. Le calcul est `(origin + tick × speed − camera) modulo 1024`. La caméra et l'origine emploient la même unité. La vitesse est signée en unités par tick. La période divise 65 536, ce qui conserve la continuité au rebouclage des compteurs u16. Le temps de simulation doit progresser même si le jeu saute une présentation. Deux origines décalées de 512 produisent une paire régulièrement espacée. À la réapparition, masquer les objets très éloignés pour limiter leur apparition soudaine.

`detail(z)` consulte une table de 256 octets pour choisir un indice de 0 à 15. Il faut tester le plan proche avant de dessiner. Dans Ion Rift, les profondeurs de 37 à 885 sont actives. L'adresse de la première tuile d'une navette est `base + inclinaison × 192 + detail(z) × 12`. Chaque pose occupe quatre colonnes de trois tuiles. Conserver assez de place pour 576 tuiles par modèle si les trois inclinaisons sont employées. Le pilote donne la priorité de dessin au joueur et aux cibles.

## Traverser une structure

```rust
use ir68_traffic::{clip, CrossSection};
let (a, b) = clip(6352, 6368, 54, 24, 4096).unwrap();
assert_eq!((a,b), (24,70));
let coupe = CrossSection { axis: [0,5120], floor: 29, z: a };
assert_eq!(coupe.point(34, 0), [17408,-9728,12288]);
```

`clip` traite un tronçon non bouclé. Le résultat est vide lorsque le plan proche est nul ou que le volume n'a aucune épaisseur visible. Découper un volume qui chevauche deux tours avant l'appel. Tant que le fond reste visible, projeter les faces latérales jusqu'au plan de coupe. Supprimer la façade dès qu'elle passe derrière le plan proche.

`CrossSection::point` produit un point caméra Q9, au format de `ir68_3d::projection_batch::project_many`. L'axe est déjà en Q9. Le décalage latéral, la hauteur, la distance au sol et Z sont en unités entières. Dans ce jeu, une unité vaut un demi-mètre. Maintenir les composantes d'axe à distance des limites de i32 pour permettre l'addition des décalages. La projection utilise le centre (160,100). Voir `viaduct.rs` pour les faces, `shuttle.rs` pour les modèles et `main.rs` pour le déplacement en temps réel.

## Tests

Depuis la racine de l'atelier, exécuter `rustc --edition 2021 --test port/ir68_traffic/lib.rs -o tmp/traffic-test && tmp/traffic-test`. Les tests couvrent les deux sens de circulation, le retour à zéro du compteur, l'espacement des paires, la monotonie des tailles, les plans de coupe et l'ancrage au sol.

## Visibilité partagée avec les vues sur grille

Pour un jeu lié à `ir68_3d`, utiliser `ir68_3d::placement::DepthRange::new(37, 885).contains(z)` après `gap` pour la fenêtre de visibilité des convois. Cette opération est indépendante de la trajectoire. Réserver `gap` aux parcours périodiques. Les décors dont la position est absolue sur une carte utilisent `WorldView::project` avec le plan du joueur. Voir le chapitre « Objets ancrés et convois » de la bibliothèque FPS.

# ir68_beam · Tracer un projectile en perspective

Cette bibliothèque Rust `no_std` relie deux points écran par une tuile 16 × 16. L’origine de l’écran est en haut à gauche, Y croît vers le bas. Le jeu reste responsable de fournir une suite de points 3D, de les projeter et de choisir la couleur et la priorité des sprites.

```rust
use ir68_beam::{anchor, checked_index, tile};
let (x, y) = (100i16, 80i16);
let (dx, dy) = (7, -4);
let id = checked_index(dx, dy, 1).unwrap();
let top_left = (x - anchor(dx), y - anchor(dy));
assert_eq!(top_left, (98, 74));
let pixels = tile(id, [1, 2, 3, 4]);
assert_ne!(pixels[6 * 16 + 2], 0);
assert_ne!(pixels[2 * 16 + 9], 0);
assert!(checked_index(12, 0, 0).is_none());
```

Pour une trajectoire courbe, échantillonner le centre de la piste à plusieurs profondeurs, ajouter le décalage de la bouche du canon puis projeter chaque point. Calculer les écarts entre points voisins. Le dernier point d’une tuile doit être le premier de la suivante.

`checked_index` refuse les écarts supérieurs à 11 pixels en valeur absolue sur l’un des axes et les styles hors de 0 à 3. En cas de refus, subdiviser puis reprojeter, ou prévoir une autre primitive. Une saturation déplacerait l’extrémité et créerait un trou. `index` est la voie rapide sans contrôle. N’y accéder que si les limites ont été prouvées. Le coin de la tuile est le premier point diminué de `anchor` sur chaque axe.

Le générateur prépare 23 × 23 directions et longueurs pour quatre styles, soit 2 116 tuiles de 128 octets en 4 bits par pixel, 264,5 Kio en ROM graphique. `tile` reçoit quatre indices de palette pour bord, sillage, cœur et pointe. Réserver zéro à la transparence. Les tests vérifient les extrémités, la continuité et la correspondance des indices.

Dans Ion Rift 06, `pulse.rs` répartit sept points sur la profondeur pendant dix ticks. Le 68000 les projette et sélectionne six tuiles. `bake.rs` vérifie les deux sens de 832 vues, les 129 commandes et les dix âges, soit 2 146 560 trajectoires. Les plus grands écarts observés sont 9 pixels en X et 6 en Y. Cette preuve concerne le domaine testé, à recalculer si le tracé, la caméra ou l’arme change. Le tir conserve la fenêtre de touche du jeu. Les contacts se calculent en coordonnées de piste, indépendamment de la couleur des pixels.

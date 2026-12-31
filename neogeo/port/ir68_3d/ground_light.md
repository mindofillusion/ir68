# IR68 · Projection de lumière sur le sol

Le module [ground_light](ground_light.rs) d’`ir68_3d` calcule l’empreinte de sources orientées sur un sol plan. La génération se fait sur l’hôte sans allocation dans le module. La cible 68000 reçoit uniquement l’indexation des variantes. Le code est utilisable avec `no_std`.

## Précalcul sur l’hôte

Le sous-module `bake` est disponible hors cible m68k. Cet exemple projette deux sources symétriques et vérifie l’index de la variante centrale.

~~~rust
use ir68_3d::ground_light::{Atlas, bake::{Camera, Source}};

let view = Camera { focal: 72., height: 40. };
let beams = [-72., 72.].map(|x| Source {
    origin: [x, 0.],
    tangent: 0.,
    radius: 30., spread: 0.78,
    range: 575., cap: 260.,
    fade_from: 124.2, fade_length: 690.,
});
let light = view.sample(0., 10., &beams);
assert!(light > 0. && light <= 1.);
assert_eq!(Atlas::<3, 9, 16>::checked_index(1, 4, 0), Some(208));
~~~

Les coordonnées écran sont relatives au point de fuite. La profondeur augmente vers l’avant et X vers la droite. Pour une ligne située à `y` pixels sous l’horizon, le facteur de conversion vaut `hauteur / y`. La position au sol vaut `[x × facteur, focale × (facteur − 1)]`. La profondeur zéro correspond à la section où l’échelle vaut un. Garder la même convention pour les sources et la route.

Chaque source définit son origine, sa tangente de direction, sa demi-largeur initiale et son ouverture par unité de profondeur. Le faisceau s’élargit avant de se terminer par une section elliptique. La portée, la longueur de cette section et l’atténuation se règlent séparément. Le maximum des intensités évite de doubler la luminosité dans le recouvrement. Le jeu reste responsable du relief, de la trame, des palettes et du masquage par les véhicules.

## Banque de tuiles

Construire les images par pente, puis par orientation et enfin par défilement fin. Vérifier les indices avec `Atlas::checked_index` sur l’hôte. Après validation, `Atlas::index` sélectionne la même entrée sur cible. Le nombre de variantes doit tenir dans 65 536 entrées. Calculer séparément la taille et la position des images dans la banque graphique.

## Budget graphique

Avec trois pentes, neuf orientations et seize phases de défilement, prévoir 432 variantes. À raison de 42 tuiles de 128 octets par variante, elles occupent 2 322 432 octets. Les seize phases permettent un décalage horizontal au pixel près sur une tuile de 16 pixels. Le choix du format des tuiles et de la palette appartient au moteur de rendu.

## Tests

~~~sh
rustc --edition 2021 --test ground_light.rs -o test-ground
./test-ground
~~~

Les tests couvrent les coordonnées hors limites, les dimensions qui débordent, le passage par l’horizon, une source décentrée et la coupure de la lumière.

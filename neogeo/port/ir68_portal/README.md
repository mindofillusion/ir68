# ir68_portal

Bibliothèque Rust `no_std`. Un portail coupe une portion de voie à une distance longitudinale connue. Les unités de la caméra, du seuil et des bornes de profondeur doivent être identiques. Déplier les distances avant de franchir la fin d'un circuit bouclé.

```rust
use ir68_portal::{Span, smooth, peak};
let visible = Span::new(24, 1920).unwrap();
let gate = visible.split(7500, 7808);
assert_eq!(gate.before.unwrap().far, 308);
assert_eq!(gate.after.unwrap().near, 308);
assert_eq!(smooth(50, 0, 100), 128);
assert_eq!(peak(224, &[(0, 96, 28), (96, 192, 20), (0, 192, 20)]), 48);
```

- `Span::new` exige un plan proche positif et un plan lointain strictement supérieur. `split` renvoie `None` pour une portion vide. Un seuil derrière la caméra laisse toute la longueur dans `after`.
- Projeter les bords aux mêmes coordonnées au seuil. Partager le sommet entre le dernier quadrilatère extérieur et le premier intérieur. `Span::next` parcourt les joints à pas fixe du fond vers la caméra et conserve le dernier fragment. Un pas nul termine le parcours.
- `smooth(x, début, fin)` renvoie un poids entier entre 0 et 256. Employer début < fin. Utiliser un intermédiaire suffisamment large pour les produits. L'exemple du jeu précalcule les poids à la construction pour économiser les divisions sur 68000.
- `peak` additionne les colonnes potentiellement actives sur chaque ligne de `0` à `lines - 1`. Chaque intervalle inclut son début et exclut sa fin. Tenir compte des colonnes transparentes et découper les intervalles en cas de rebouclage vertical. Ce calcul ne vérifie ni les cycles de transfert ni les limites de la ROM.

Voir `port/ionrift4/junction.rs` pour le profil, la coupe et la projection, puis `bake.rs` pour les contraintes de tuiles. Depuis la racine de l'atelier, exécuter `rustc --edition 2021 --test port/ir68_portal/lib.rs -o tmp/test-portal && tmp/test-portal`.

## Parallaxe

`parallax(phase, last, margin, travel, reverse)` calcule l'origine horizontale d'une fenêtre dans une couche plus large. Avec 448 pixels de source et 320 affichés, `margin` vaut 128. `last` est le dernier indice inclus. `travel` est la course totale en pixels. La fonction renvoie `None` quand la phase est hors plage, que le dernier indice est nul ou que la course dépasse la marge. Le calcul est entier et le déplacement est arrondi au pixel le plus proche. Inverser le sens parcourt exactement la même série dans l'autre sens.

```rust
use ir68_portal::parallax;
let x = [6, 25, 48, 80, 127].map(|d| parallax(32, 127, 128, d, false).unwrap());
assert_eq!(x, [63, 57, 52, 44, 32]);
```

Superposer les plans du fond vers l'avant en laissant passer les pixels transparents. Le jeu effectue ce travail dans `panorama.rs` à la compilation. `display.rs` sélectionne la carte de tuiles en fonction de la distance. Les cinq plans avancent ensemble selon des rapports fixes. Pour rendre le vent indépendant du véhicule, il faudrait changer ce mode de composition.

La [couverture par colonne](../ir68_codegen/coverage68.md) et la grille de proximité sont disponibles dans `ir68_portal::coverage`.

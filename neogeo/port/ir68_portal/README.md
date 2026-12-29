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

## Projection à profondeur constante

`affine::slopes::<N>(first, step)` produit une suite signée Q12 vérifiée à la compilation si les arguments sont constants. Le résultat vaut `None` si une pente sort de la plage de 16 bits. Appeler `affine::texel(origin, distance, slope)` pour chaque colonne du segment visible. L’arrondi vers le bas porte sur le produit complet. Il reste donc identique si le découpage commence au milieu du segment. Utiliser uniquement sur un plan perpendiculaire au regard, à profondeur constante et avec des pentes en progression arithmétique. Le noyau assembleur correspondant emploie MULS.W, LSL.L #4 et SWAP avant l’ajout de l’origine sur 16 bits.

Le générateur `scb_pairs68.py --pairs 1 --stream` traite une paire prête en RAM. Il libère le registre de boucle pour le masque de teinte. Le code appelant doit réinitialiser les registres de départ et servir le chien de garde. L’option indépendante `--sparse` traite la teinte à gauche avant la vérification à droite et économise des lectures si de nombreuses teintes sont nulles. Mesurer selon les données. Le flux ne contient aucune table de codes graphiques.

## Fusion de luminance sur 68000

Pour des octets de forme `TTTT00LL` (teinte et luminance), ajouter `--packed` à `scb_pairs68.py --pairs 1 --stream`. Le mot médian peut être lu directement par OR.W avant le masque 0x0f0f. Valider le format à la conversion de toutes les ressources et pour chaque source dynamique, après élimination des pixels transparents. Si les bits 2 et 3 peuvent être non nuls, garder le mode ordinaire. Le mode compact réserve A6 à la seconde adresse vidéo et requiert deux octets de RAM par rang au-delà du troisième. Il reste compatible avec `--sparse` et les changements de palette.

## Déterminants de surfaces obliques

La fonction constante `determinant::exact_shift(dx, dy, bound)` vérifie que la réduction à 16 bits est sans reste sur toute une arête. Le majorant absolu fourni doit couvrir à la fois les rayons possibles et les vecteurs vers la caméra. Avec `Some(k)`, décaler les deux déterminants positifs de k bits avant la division. Avec `None`, conserver la normalisation par rayon. Pour des opérandes non signés limités à 24 bits, `determinant::shifts24()` fournit les 256 décalages de cette normalisation. Toujours exclure le diviseur nul après réduction.

## Entrées de bandes déroulées sur MC68000

Le [générateur de bandes](../ir68_codegen/strip_dispatch68.py) fournit du GNU as. Pour traiter les dernières lignes d’un bloc de huit paires, concaténer `inline_tail(8, 12)` et `paired_rows(8)`. Charger dans D2.W l’opposé de la longueur à traiter, de −8 à −1. Les bits 8 à 15 de D0 doivent être nuls. Écarter une longueur nulle avant le saut.

Chaque ligne consomme un indice signé de 16 bits sur A3 et un sur A2. A1 désigne le matériau partagé. Les octets lus sont écrits respectivement via A0 et A4. Les deux indices doivent rester dans la zone accessible du matériau. Pour un corps qui dépasse les limites de la table d’octets, `word_tail` renvoie séparément la table de mots et le saut. Placer la fin de la table à portée du déplacement PC signé de huit bits.

## Fenêtres disjointes

`coverage::visible_runs(&[4, 4, 255, 4, 7], 255)` produit successivement les couples `(4, 0..2)`, `(4, 3..4)` et `(7, 4..5)`. Choisir une sentinelle réservée ou utiliser des clés Option avec None comme sentinelle. La clé doit distinguer les branches qui ne peuvent pas partager un traitement. Garder les limites verticales et les profondeurs individuelles. Si la file de parcours est pleine, traiter le reste colonne par colonne. L’itérateur ne possède ni file ni tampon de rendu.

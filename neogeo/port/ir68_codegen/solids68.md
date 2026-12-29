# Rendu de solides, rues et maillages sur MC68000

Les optimisations portent sur les entrées de la vue courante. Il n'y a pas de cache d'image. Les couleurs, les identifiants de surface et la profondeur restent à la charge de l'appelant.

## Solides et plans

- `solid::View::draw` et `microgrid::Grid::draw` partagent les mêmes arêtes en quarts de pixel. Le pas est de 16 ou 8 quarts. La borne inférieure est incluse et la supérieure exclue. Les grilles restent respectivement en mots de 80 × 42 et en octets de 160 × 84. Les huit lignes d'instruments de la première grille sont préservées.
- L'aire orientée d'un quadrilatère est obtenue avec le déterminant des diagonales. Les coordonnées de −4 096 à 4 095 garantissent que les différences tiennent sur un mot signé. La grille temporaire de bornes coûte deux octets par ligne en Rust. Sa durée de vie se limite à une face.
- Sur une arête longue, l'interpolation utilise le quotient et le reste de départ et du pas. Les restes sont normalisés pour traiter aussi les pentes négatives. Une plage de moins de cinq échantillons garde le calcul direct. Le générateur 68000 utilise une division avant décalage quand le produit de la hauteur par le pas dépasse 32 767. Après saturation des colonnes négatives à zéro, le résultat est le même que pour une division large.
- `section::Surface` garde la comparaison lexicographique profondeur puis encre. Les deux faces d'une arête coupée relisent le même point à Z = 64. Les six faces sont validées avant écriture. Dans le profil 114O, la table de 60 octets qui suit les indices décrit le premier producteur et les relectures. Les pointeurs utilisent le tampon des lignes avant son effacement. Régénérer ensemble la routine et les deux tables lorsque la topologie change. Aucune hypothèse de visibilité fondée sur une trace.
- `city::Strip` et `fine_scene` partagent la projection validée. La densité est appliquée avant la division perspective. La grille standard conserve ses pentes Q4. La grille fine suit le plancher exact du quotient. Les identifiants optionnels suivent les mêmes plages que l'encre.

## Triangles

`scene::render` et le profil rapide 106 ignorent uniquement les plans entièrement intérieurs avant la première coupe. Les intersections arrondies sont vérifiées sur tous les plans suivants. Le tampon temporaire du profil rapide conserve son format de six octets de position et un octet de masque par sommet. Le masque initial tient sur cinq bits. Les faces conservent leur ordre.

## Simulation

```rust
use ir68_3d::{sortie::State, timeline::FixedHz};
let mut state = State::new();
let mut clock = FixedHz::<100>::new();
for _ in 0..5 { // cinq retours verticaux matériels
    for _ in 0..clock.advance() {
        state.advance(0);
    }
}
assert_eq!(state.time, 8);
```

La fréquence de simulation est choisie à la compilation. Utiliser une valeur strictement positive correspondant aux unités des vitesses et des temporisations du jeu. L'horloge occupe deux octets et conserve la phase exacte à 12 MHz et 202 752 cycles par retour vertical. Traiter chaque événement de commande une seule fois, même si plusieurs pas sont dus. Pour un moteur PAL avec suivi audio, conserver `timeline::Pal`. Les jeux existants gardent leur cadence.

## Validation

Le banc partagé inclut les contrôles de grandes arêtes, des coutures, des égalités de profondeur, de la propriété des pixels et des classifications de coupe. Les essais de temps et de conformité des binaires 68000 nécessitent un banc d'émulation distinct. Les chiffres par noyau ne se convertissent pas directement en cadence de jeu.

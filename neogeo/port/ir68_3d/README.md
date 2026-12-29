# IR68 3D · Remplissage et occultation

Ce chemin de rendu travaille en mémoire dans un repère de **320 × 200**. Le pilote choisit comment présenter l’image dans la fenêtre Neo Geo. Les tableaux de l’exemple appartiennent à l’appelant. Sur console, réserver les grands tampons dans la RAM du jeu et les réutiliser.

## Peindre une ligne

`fill::Span::new(x, end, color)` exige un intervalle non vide inclus dans la ligne. `Span::clipped` reçoit des bornes signées, les coupe aux bords puis refuse le vide et les couleurs supérieures à 15. Le pixel de droite est exclu. Seule la convention `Span::crossings` transforme deux intersections égales en un pixel.

```rust
use ir68_3d::{fill::Span, planes::Planes};

let mut buf = [0u8; 32000];
Span::clipped(-5, 17, 9).unwrap().paint(&mut buf, 199).unwrap();
let p = Planes::new(&buf).unwrap();
assert_eq!(p.index(16, 199), Some(9));
assert_eq!(p.index(17, 199), Some(0));
```

`masks` livre les mots de gauche à droite, avec le pixel le plus à gauche dans le bit 15. Un intervalle contenu dans un mot produit un seul appel. `paint` remplace les quatre bits de chaque pixel ciblé, y compris pour effacer une couleur. Les plans sont contigus, espacés de 8 000 octets. L’ordonnée 200 est refusée avant la première écriture.

`strips::Pairs::draw` traite les intersections dans un tampon de 16 000 octets. Il accepte les couleurs 0 à 3. Chaque bloc de seize pixels couvre huit lignes, avec le second plan à seize octets du premier. Pour écrire le seul pixel 319, donner deux fois 319.

## Couvrir un triangle

`scanline::triangle` attend trois sommets avec `0 <= y0 < y1 < y2 <= 200` et les abscisses dans `0..320`. La dernière ligne est exclue. Les deux moitiés utilisent des pentes Q8 et des positions Q16. Les pentes hors du domaine signé de seize bits sont calculées à précision réduite. Couper les segments avant de les peindre.

```rust
use ir68_3d::{coverage::Coverage, fill::Span, scanline::triangle};

let t = [[10, 4], [18, 12], [12, 24]];
let mut buf = [0u8; 32000];
triangle(t, |y, left, end| {
    if let Some(span) = Span::clipped(left, end, 5) {
        span.paint(&mut buf, y as u16).unwrap();
    }
}).unwrap();
let mut c = Coverage::new();
assert!(!c.hidden(t));
assert!(c.cover(t));
assert!(c.hidden(t));
```

Le masque `Coverage` occupe 8 000 octets. Le remplir du premier plan vers le fond, avec des faces opaques uniquement. Conserver la face lorsque `hidden` renvoie faux. Le [banc MC68000](../ir68_codegen/rendu68.md) vérifie les spécialisations de `triangle` utilisées par `Coverage`. Un autre visiteur crée une autre spécialisation Rust à contrôler dans le programme appelant.

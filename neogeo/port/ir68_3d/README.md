# IR68 3D · Remplissage et occultation

Pour les sprites Neo Geo, voir le [guide du masquage par bandes](sprite_mask.md) et ses deux méthodes de vérification.
Ce chemin de rendu travaille en mémoire dans un repère de **320 × 200**. Le pilote choisit comment présenter l’image dans la fenêtre Neo Geo. Les tableaux de l’exemple appartiennent à l’appelant. Sur console, réserver les grands tampons dans la RAM du jeu et les réutiliser.

Pour projeter des phares ou des projecteurs orientés, consulter le [guide de projection de lumière au sol](ground_light.md). Il décrit le précalcul sur l’hôte et le choix de la variante sur 68000.

## Choisir une grille et projeter un objet

Pour les solides, utiliser `solid::View` sur 80 × 42 mots ou `microgrid::Grid` sur 160 × 84 octets. Ces deux grilles partagent les intersections d’arêtes. Le [guide des solides](../ir68_codegen/solids68.md) détaille les limites des coordonnées, le traitement des pentes négatives et la mise à jour des tables de maillage.

Pour placer un objet fixe sur une carte de 64 × 64 cases, `placement::WorldPoint::cell` prend un indice de 0 à 4095. Les positions sont en Q8 et le vecteur de visée unitaire en Q12. La focale est comprise entre 1 et 512 pixels. La projection utilise l’œil pour calculer la profondeur et le joueur pour éliminer les objets déjà dépassés.

Pour une silhouette étendue, utiliser `WorldView::project_sprite` puis `ir68_fps::view::visible_runs`. Le [guide de la vue subjective](../ir68_fps/SCENE.md) explique le découpage des objets dont le pivot sort du champ.

```rust
use ir68_3d::placement::{DepthRange, WorldPoint, WorldView};

let here = WorldPoint::cell(32 * 64 + 32);
let camera = WorldView { eye: here, player: here, cos: 4096, sin: 0 };
let next = WorldPoint::cell(32 * 64 + 33);
let p = camera.project(next, DepthRange::new(16, 4095), 219, 160,
                       |a, b| a * b, |n, d| n / d).unwrap();
assert_eq!((p.center, p.depth), (160, 256));
```

Le résultat est `None` si la profondeur sort de 16 à 4095, des bornes inclusives choisies ou du champ latéral, ou si le joueur a atteint le plan de l’objet. Une projection valide ne garantit pas la visibilité derrière un mur. Pour le jeu sur grille, consulter aussi [ir68_fps](../ir68_fps/README.md).

## Avancer la simulation

Créer une fois `timeline::FixedHz::<100>::new()` pour une simulation à 100 Hz. À chaque rafraîchissement matériel, appeler `advance()` une seule fois et dérouler le nombre de pas retourné avant le rendu. Conserver les entrées si aucun pas n’est dû. La fréquence doit être non nulle. Ce calcul fixe le rythme logique, sans garantir que le dessin tienne dans le budget du 68000.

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

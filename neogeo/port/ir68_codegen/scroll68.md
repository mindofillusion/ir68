# Défilement de la carte 2D sur MC68000

## Choisir une ancre

`Camera::focus_at` reçoit le point suivi en pixels Q8 et sa position
souhaitée à l'écran en pixels entiers. La limite droite se déduit de la
largeur de la grille moins 320 pixels. La limite basse se calcule de même
avec 224 pixels. Un axe trop court reste à zéro. L'ancre est une distance
non signée et peut dépasser les dimensions de l'écran.

```rust
use ir68_2d::{map::{Camera, Grid}, ONE};

let map = Grid::new(32, 29, &[0u8; 32 * 29]).unwrap();
let mut camera = Camera::default();
camera.focus_at(&map, [225 * ONE + 1, 200 * ONE + 255], [120, 144]);
assert_eq!(camera.pixels(), [105, 56]);
assert_eq!(camera.layer([-256, 512]), [-106, 113]);
```

`focus` conserve le centrage en [160, 112]. La parallaxe multiplie
directement la position Q8 par un rapport signé Q8 et arrondit vers le
bas après le produit. Passer par `pixels()` avant de multiplier perdrait
la fraction. Les rapports 0, 64, 128 et 256 gardent leur chemin court.

## Ce que montre le code machine

Sur la base `78a72ca`, la création de l'itérateur de deux axes dans
`anchored` revient avec quatre octets de pile en moins. La lecture de la
cible utilise alors l'ancre [160, 112] comme adresse $00A00070 dans le
banc. Pour une caméra en [225, 200] pixels et des rapports [128, 256],
`layer` ne revient pas en 4 096 instructions. Les deux opérations
traitent désormais les axes explicitement.

Pour une ligne de quatre tuiles lue à partir de la colonne −1 sur six
positions, l'ancien `RowWords::span` ne produisait que des tuiles de bord.
La nouvelle boucle vérifie une seule fois la plage contiguë. Au bord,
la sélection reste dans une fonction séparée pour éviter qu'un MOVE
efface la retenue entre la comparaison et le branchement. Le compteur
est borné par les 21 colonnes de l'anneau. Les mots d'identifiant et
d'attribut sont écrits séparément au même décalage.

Les sections nécessaires à ces trois entrées dans le banc passent
ensemble de 1 086 à 756 octets, en comptant les sous-routines partagées
une seule fois et hors chemins de panique. Ce total dépend de la sélection
du banc et ne prédit pas la taille d'une ROM.

## Reproduction sur SER5

Dans une copie temporaire sur le SSD de ser5-infra, verrou commun
déjà détenu, utiliser le kit rustc 1.85.1, GNU ar pour m68k et Unicorn
2.1.4 avec les assertions activées. `IR68_AR` permet de choisir l'archiveur.

```bash
set -e
source ./env.sh
source port/build.sh
out="$PWD/build/defilement"
mkdir -p "$out"
args=("${common[@]:2}" -L "dependency=$out")
for name in ir68_3d ir68_portal pad68 audio68 ir68_fps ir68_2d; do
    src="port/$name/lib.rs"
    if [[ ! -f "$src" ]]; then src="port/$name/src/lib.rs"; fi
    rustc "${args[@]}" --crate-name "$name" "$src" -o "$out/lib$name.rlib"
    args+=(--extern "$name=$out/lib$name.rlib")
done
python3 -B port/ir68_codegen/run_scroll68.py "$out"
```

Le [banc](run_scroll68.py) extrait les sections nécessaires des rlib 2D
et 3D. Il vérifie la pile, les registres préservés, les sentinelles et
les accès aux tuiles. Il couvre 20 231 portions de lignes, 448 positions
ancrées et 66 867 paires de rapports de parallaxe, dont les 65 536
rapports signés sur chacun des axes. Le contrat de `__mulsi3` est simulé.
Les chemins de panique restent hors mémoire. Le banc dépend de l'ABI
Rust du kit et de ses noms de symboles. Il ne couvre ni les transferts
VRAM ni la cadence du jeu.

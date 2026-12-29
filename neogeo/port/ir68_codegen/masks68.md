# Masques de seize positions

`ir68_3d::mask16` et `ir68_2d::mask16` exposent la même [API Rust](../ir68_3d/mask16.rs).
Les fonctions travaillent sur des mots non signés, sans allocation ni accès matériel.
Le bit 0 est celui de poids faible. Une file de positions ne garde ni les doublons
ni l'ordre d'arrivée.

## Parcourir les positions qui viennent de s'activer

```rust
use ir68_2d::mask16::{added, take_first};

let before = 0b0011;
let now = 0b1101;
let mut pending = added(before, now);
assert_eq!(take_first(&mut pending), Some(2));
assert_eq!(take_first(&mut pending), Some(3));
assert_eq!(take_first(&mut pending), None);
```

Pour obtenir les positions libérées, utiliser `added(now, before)`. Pour des
événements qui peuvent survenir plusieurs fois entre deux rafraîchissements,
conserver une file d'événements séparée.

| Fonction | Résultat pour le mot 0x8004 | Résultat pour zéro |
| --- | ---: | ---: |
| `first` | 2 | 16 |
| `leading` | 0 | 16 |
| `count` | 2 | 0 |
| `lowest` | 0x0004 | 0 |
| `without_lowest` | 0x8000 | 0 |

Pour une ligne de seize pixels avec le bit fort à gauche, `leading` renvoie
l'abscisse du premier pixel actif. La sentinelle 16 est hors de la ligne.
Ne pas l'employer comme décalage d'un mot de seize bits.

`distance(a, b)` compte les différences entre les deux motifs.
[La grille 3D](../ir68_3d/microgrid.rs) l'utilise pour chercher le masque
le plus proche sur quinze bits. Le bit de palette est retiré par l'appelant.
Les égalités conservent le premier motif rencontré.

## Sélection MC68000

La [passe](masks68.py) reconnaît les fonctions C complètes de la forme
`u16 -> u16` ou `(u16, u16) -> u16` dans l'IR vérifié de rustc.
Les noms sont libres. Les arguments et le résultat sont étendus par zéro.
Les appels intégrés à une routine plus longue restent du ressort de cette
routine. L'emploi de l'API Rust ne garantit donc pas une substitution.

- Pour `first` et `leading`, le zéro est traité avant tout décalage.
  Le MC68000 saute un octet puis un groupe de quatre bits s'ils sont vides.
  La boucle finale demande au plus quatre décalages et teste la retenue.
- Pour `count` et `distance`, les additions se font par groupes de deux,
  quatre puis huit bits. Chaque octet final vaut au plus huit. L'addition
  sur un octet produit donc un résultat de 0 à 16 sans retenue.
- Les trois autres formes utilisent les opérations logiques du 68000 sur
  un mot. D0 est remis à zéro avant les écritures partielles. D1 et A0
  sont disponibles comme registres temporaires.

Les intrinsics LLVM de recherche doivent définir le résultat pour zéro.
Une convention d'appel différente, une opération supplémentaire, des
opérandes incompatibles ou une relocalisation dans la section à remplacer
écartent cette spécialisation. Les contrôles ELF du pilote restent actifs.
`take_first` modifie le masque en mémoire et ne fait pas partie des sept
fonctions pures reconnues.

## Reproduire sur le SSD de SER5

Utiliser la copie temporaire et le verrou commun décrits dans
[CONTRIBUTING.md](../../CONTRIBUTING.md). Après le banc rapide, préparer le
kit, llvmlite 0.44, Unicorn 2.1.4 et vasm. Dans la copie temporaire sous le
même verrou, depuis la racine du dépôt, exécuter les commandes suivantes.

```bash
set -e
source ./env.sh
source port/build.sh
python3 -B -m unittest -v test_masks68
out="$PWD/build/masks"
mkdir -p "$out"
args=("${common[@]:2}" -L "dependency=$out")
for name in ir68_3d ir68_portal pad68 audio68 ir68_fps ir68_2d; do
    src="port/$name/lib.rs"
    if [[ ! -f "$src" ]]; then src="port/$name/src/lib.rs"; fi
    rustc "${args[@]}" --crate-name "$name" "$src" -o "$out/lib$name.rlib"
    args+=(--extern "$name=$out/lib$name.rlib")
done
dir=port/ir68_codegen
python3 -B "$dir/compiler.py" --out "$out/masks.o" -- rustc "${common[@]:2}" \
    -L "dependency=$out" --extern "ir68_2d=$out/libir68_2d.rlib" "$dir/bench_masks68.rs"
python3 -B "$dir/run_masks68.py" "$out/masks.rust.o" "$out/masks.o"
```

Le [banc machine](run_masks68.py) appelle les [sept fonctions](bench_masks68.rs)
sur les 65 536 valeurs du premier argument. Les deux fonctions binaires
reçoivent chacune six séries pour le deuxième argument, dont une permutation
affine. Cela ne couvre pas toutes les paires de mots possibles.
Chaque objet est comparé à des résultats calculés séparément. Le banc lit D0
sur 32 bits et vérifie aussi la pile, les registres préservés, les entrées
et les sentinelles autour des sorties.

## Mesures sur SER5

| Section | Octets avec rustc 1.85.1 | Octets avec IR68 |
| --- | ---: | ---: |
| `first` | 76 | 42 |
| `leading` | 116 | 40 |
| `count` | 56 | 48 |
| `lowest` | 20 | 14 |
| `without_lowest` | 22 | 14 |
| `distance` | 62 | 54 |
| `added` | 22 | 14 |
| **Total** | **374** | **226** |

Les 2 228 224 appels des deux objets ont donné les résultats attendus.
La réduction de 39,57 % porte sur les sections de code de ce banc compilé
avec `-C opt-level=s`. Le remplissage de l'objet ELF peut subsister avant
la liaison. Aucune cadence de jeu ou économie de ROM n'est déduite de ce chiffre.

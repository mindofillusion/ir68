# Arithmétique saturée et conversions de largeur

Les bibliothèques 2D et 3D partagent [fixed::saturation](../ir68_3d/fixed/saturation.rs).
Ces fonctions `no_std` conservent la valeur la plus proche dans l'intervalle de
destination en cas de dépassement. Le calcul historique `fixed::ir68_q15`
continue de reboucler.

## Choisir une opération

- Pour une caméra en Q8, calculer le déplacement avec `sub_i32`, l'appliquer avec
  `add_i32` et convertir la position finale avec `pixel_q8`. Ce dernier arrondit
  vers le bas avant de saturer. Une valeur de −1 en Q8 donne le pixel −1.
- Pour un budget non signé de 16 bits, `sub_u16` s'arrête à zéro et `add_u16`
  à 65 535. Pour distinguer un dépassement d'un budget exactement épuisé,
  comparer la demande à la réserve avant de soustraire.
- Les six conversions portent les noms de leurs types de départ et d'arrivée.
  Par exemple, `i32_to_u8(-2)` donne 0 et `i32_to_u8(300)` donne 255.
- Pour un produit Q15, `q15(i16::MIN, i16::MIN)` donne 32 767. Le produit est
  calculé sur 32 bits avant le décalage et la saturation.

```rust
use ir68_2d::fixed::saturation::{add_i32, pixel_q8, sub_u16};
let position = add_i32(i32::MAX - 16, 256);
assert_eq!(pixel_q8(position), 32767);
assert_eq!(sub_u16(640, 700), 0);
```

## Sélection du code MC68000

[Le compilateur](saturate68.py) reconnaît les dix fonctions C complètes
du [banc Rust](bench_saturate68.rs) à partir de leur IR LLVM vérifié.
Les noms sont libres. Il vérifie les extensions de signe ou de zéro, le
graphe des opérations, les bornes, le sens de la soustraction et le retour.
Une section avec relocalisation ou sans gain de taille reste hors de la passe.
Les fonctions composées `q15` et `pixel_q8` sont des API Rust. Le banc
ne revendique aucune substitution pour ces deux fonctions.

Pour une addition ou une soustraction signée, BVC suit immédiatement le
calcul. Lors d'un débordement, le signe du résultat rebouclé indique la
borne à choisir. ADD place ce bit dans X. SUBX produit alors un masque nul
ou plein et BCHG inverse le bit 31. Pour un compteur non signé, BCC teste
la retenue ou l'emprunt. Aucune instruction modifiant ces indicateurs
ne s'intercale entre le calcul et le branchement.

Pour réduire une largeur de moitié vers un entier non signé, le code teste
la moitié haute de l'argument en mémoire. Les offsets suivent l'ordre
gros-boutiste du 68000. Un entier signé négatif est traité avant le test de
dépassement positif. Pour la conversion signée sur 16 bits, la comparaison
du mot réétendu et de l'entrée sur 32 bits détecte les deux débordements.

## Banc sur le SSD de SER5

| Fonction | Octets avant la passe | Octets après |
| --- | ---: | ---: |
| `i32_to_i16` | 42 | 22 |
| `i32_to_u16` | 54 | 22 |
| `i32_to_u8` | 54 | 24 |
| `i16_to_u8` | 56 | 20 |
| `u16_to_u8` | 34 | 18 |
| `u32_to_u16` | 24 | 20 |
| `add_i32` | 24 | 20 |
| `sub_i32` | 24 | 20 |
| `add_u16` | 22 | 18 |
| `sub_u16` | 22 | 16 |
| **Total** | **356** | **200** |

Ces tailles portent sur les sections de code du banc pour rustc 1.85.1,
avec le traitement d'assemblage du profil 2D. Le remplissage de l'objet
ELF peut subsister. Aucune mesure de cadence ou de taille de ROM.

Suivre [le protocole SER5](../../CONTRIBUTING.md) pour le banc rapide.
Les commandes suivantes s'exécutent dans cette même copie temporaire sur
SER5, sous le verrou commun, avec le kit, llvmlite 0.44, Unicorn 2.1.4 et vasm.

```bash
set -e
source ./env.sh
source port/build.sh
python3 -B -m unittest -v test_saturate68
out="$PWD/build/saturation"
mkdir -p "$out"
args=("${common[@]:2}" -L "dependency=$out")
for name in ir68_3d ir68_portal pad68 audio68 ir68_fps ir68_2d; do
    src="port/$name/lib.rs"
    if [[ ! -f "$src" ]]; then src="port/$name/src/lib.rs"; fi
    rustc "${args[@]}" --crate-name "$name" "$src" -o "$out/lib$name.rlib"
    args+=(--extern "$name=$out/lib$name.rlib")
done
dir=port/ir68_codegen
python3 -B "$dir/compiler.py" --out "$out/sat.o" -- rustc "${common[@]:2}" \
    -L "dependency=$out" --extern "ir68_2d=$out/libir68_2d.rlib" "$dir/bench_saturate68.rs"
python3 -B "$dir/run_saturate68.py" "$out/sat.rust.o" "$out/sat.o"
```

Le [banc différentiel](run_saturate68.py) effectue 363 224 appels MC68000
sur les deux objets. Il couvre chaque entrée des deux conversions sur
16 bits. Les entrées 32 bits et les opérations binaires sont échantillonnées
avec des cas limites et des séries pseudo-aléatoires reproductibles.
Le résultat de référence utilise des entiers Python et une limitation
explicite. D0 est contrôlé sur 32 bits, avec la pile et les registres préservés.

# Progression, interpolation et profils en boucle

[ir68_motion](../ir68_motion/lib.rs) travaille en unités de 1/64 mètre. Un
tour de 4 096 mètres comprend 262 144 unités. La distance peut continuer à
croître ou reboucler sur 32 bits. Le calcul ne dépend pas du nombre d'images
présentées.

## Choisir une fonction

| Fonction | Résultat |
| --- | --- |
| `phase::<N>(d)` | Indice entier entre 0 et N − 1 |
| `phase_q8::<N>(d)` | Indice dans les bits hauts et fraction dans l'octet bas |
| `between(lo, hi, f)` | Interpolation signée avec poids plafonné à 256 |
| `sample(&keys, d)` | Interpolation cyclique entre deux clés successives |

Les quatre fonctions sont utilisables en contexte constant, sans allocation.
Le nombre de clés va de 1 à 16 384. La première clé suit naturellement
la dernière. Une copie supplémentaire de cette première clé modifierait
l'espacement des points sur la piste.

```rust
use ir68_motion::{phase_q8, sample};

const ALTITUDE: [i16; 4] = [-120, 80, 160, -40];
let distance = 229_376;
let p = phase_q8::<4>(distance);
assert_eq!((p >> 8, p & 255), (3, 128));
assert_eq!(sample(&ALTITUDE, distance), -80);
```

La phase fractionnaire est tronquée à huit bits. L'interpolation arrondit
ensuite à l'entier le plus proche, vers le plus grand en cas d'égalité.
Ainsi, à mi-chemin entre −1 et 0, la valeur est 0 dans les deux sens.

## Sélection du code MC68000

La passe [motion68.py](motion68.py) examine le graphe LLVM des fonctions
complètes à convention C après inlining. Les noms des fonctions sont libres.
La signature, les extensions, les constantes, les dépendances entre opérations
et les accès aux deux clés doivent correspondre. La sélection exige aussi une
section ELF dédiée, un ou deux appels à `__mulsi3` selon le cas et une
réduction stricte de taille. Une multiplication que rustc a déjà remplacée
par des décalages autonomes conserve son code initial.

- Le produit de la distance modulo un tour par N tient dans 32 bits non
  signés. Deux `MULU.W` traitent les seize bits bas et les deux bits hauts.
  Pour la phase entière, le décalage de 18 bits revient à garder le mot haut
  du produit puis à le décaler de deux bits.
- La différence de deux clés signées peut valoir 65 535. Pour éviter sa
  troncature à un mot, deux `MULS.W` calculent séparément les produits des
  clés par les poids complémentaires `256 - f` et `f`. Ajouter 128 à leur
  somme et décaler arithmétiquement de huit bits préserve l'arrondi.
- L'adresse de la première clé emploie un déplacement signé qui vaut au plus
  32 766 octets. Pour la seconde, la dernière position ramène à la base de
  la table avant la lecture. Les lectures volatiles sont refusées.

## Mesures sur SER5

| Fonction du banc | Cas par objet | Octets rustc | Octets IR68 |
| --- | ---: | ---: | ---: |
| `position`, 832 vues | 262 144 | 44 | 30 |
| `small`, 13 vues | 4 144 | 44 | 30 |
| `fractional`, 832 vues | 6 595 | 44 | 30 |
| `height`, 13 clés | 4 144 | 138 | 82 |
| `long_track`, 16 381 clés | 53 248 | 138 | 82 |
| `blend` | 78 129 | 96 | 46 |
| Total | 408 404 | 504 | 300 |

Le [banc différentiel](run_motion68.py) contrôle les deux objets en mode
MC68000, soit 816 808 appels. Chaque résultat est comparé à un calcul
indépendant en entiers. Le banc contrôle les deux adresses et la largeur
des lectures, les registres préservés, la pile et l'absence de changement
des tables. Dans l'objet initial, le banc simule la multiplication de
`__mulsi3` selon sa convention d'appel. Il vérifie que les six fonctions
spécialisées n'ont plus besoin de ces huit appels externes et que le corps
autonome de `large` est conservé.

Les tailles concernent les six sections de code avant liaison, sans la
routine de multiplication commune. Aucune durée d'image ni estimation de
cycles n'est déduite de cette mesure.

## Reproduction

Sur le SSD de ser5-infra, dans une copie temporaire de l'atelier sous
verrou commun, avec le kit configuré, rustc 1.85.1, llvmlite 0.44 et
Unicorn 2.1.4. Conserver les assertions Python actives.

```bash
set -e
source ./env.sh
source port/build.sh
python3 -B -m unittest -v test_motion68
out="$PWD/build/motion"
mkdir -p "$out"
cg=port/ir68_codegen
rustc "${common[@]:2}" --crate-name ir68_motion port/ir68_motion/lib.rs \
    -o "$out/libir68_motion.rlib"
python3 -B "$cg/compiler.py" --out "$out/motion.o" -- rustc "${common[@]:2}" \
    --extern "ir68_motion=$out/libir68_motion.rlib" "$cg/bench_motion68.rs"
python3 -B "$cg/run_motion68.py" "$out/motion.rust.o" "$out/motion.o"
```

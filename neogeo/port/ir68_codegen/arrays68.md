# Boucles de mots et accès indexés sur MC68000

Les bibliothèques [ir68_3d](../ir68_3d/word_table.rs) et
[ir68_2d](../ir68_2d/src/lib.rs) exposent le même module `word_table`.
Les trois fonctions Rust sont utilisables en `no_std`, sans allocation.
Elles travaillent en RAM ordinaire. Ne pas leur confier de ports matériels.

## Préparer une ligne de tuiles

```rust
use ir68_2d::word_table::{expand, offset, sum};

let mut tiles = [0u16; 256];
tiles[7] = 15;
tiles[255] = 42;
let mut row = [0; 3];
expand(&[255, 7, 7], &tiles, &mut row);
offset(&mut row, 0x100);
assert_eq!(row, [298, 271, 271]);
assert_eq!(sum(&row), 840);
```

- `expand` écrit un mot par indice. La table de 256 mots couvre toute la plage d'un octet non signé.
- `offset` ajoute une base à chaque mot, sur place. L'addition peut modifier les bits d'attribut. Ajouter les attributs après le décalage.
- `sum` accumule les mots modulo 65 536. La somme vide vaut zéro.

La longueur commune des entrées et sorties est vérifiée par Rust. Pour des
tranches de taille dynamique, convertir en références de tableaux de taille
connue avec `try_into()` et traiter l'erreur si les longueurs diffèrent.

## Sélection par le compilateur

[Le banc Rust](bench_arrays68.rs) illustre la forme à viser pour chaque fonction
exportée. Les appels du petit exemple ci-dessus peuvent être fusionnés ou
évalués à la compilation. Ils ne garantissent pas trois substitutions.

[La passe](arrays68.py) examine une fonction entière après vérification par LLVM.
Le nom est libre. Les trois signatures C acceptées correspondent aux exemples
du banc, avec une longueur constante de 1 à 65 536 éléments. La passe exige
une entrée, un corps et une sortie. L'indice 32 bits commence à zéro,
avance de un et sort lorsque le prochain indice vaut la longueur. La passe
vérifie aussi les adresses, les types, les attributs des références, la valeur
retournée et l'absence de relocalisations dans la section remplacée.

Les accès volatils ou atomiques, les appels ordinaires, un indice signé,
une table trop courte, un pas différent ou une fonction plus complexe
restent hors de cette passe. Les autres passes IR68 restent disponibles.
Avec rustc 1.85.1 et `-C opt-level=s`, une somme de deux mots utilise une
condition booléenne particulière et conserve son code d'origine.

Les pointeurs avancent par post-incrément. Pour `expand`, le MC68000
ne multiplie pas implicitement l'indice par deux. Chaque tour remet D0 à
zéro, charge un octet puis le double. Le déplacement dans `(a1,d0.w)`
reste ainsi compris entre 0 et 510, même pour la séquence 255, 0.
A2 est sauvegardé puis restauré. Pour `sum`, D0 est initialisé à zéro
et les additions sur 16 bits laissent son mot haut nul.

`DBRA` démarre à N − 1. Avec `--no-dbra`, `SUBQ.W` et `BNE.S` démarrent
à N modulo 65 536. Le compteur initial nul dans ce second cas représente
65 536 tours. Les tableaux vides n'entrent jamais dans ce chemin.

## Résultats du banc sur SER5

| Fonction | Éléments | Octets avant | Octets DBRA | Octets SUBQ | Cycles estimés DBRA | Cycles estimés SUBQ |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| `row_offset` | 128 | 62 | 18 | 20 | 2 868 | 3 378 |
| `row_sum` | 64 | 60 | 16 | 16 | 1 196 | 1 446 |
| `row_expand` | 256 | 82 | 36 | 36 | 11 364 | 12 382 |

Les octets sont les tailles des sections de code des trois fonctions dans
les objets ELF. Le fichier objet conserve du remplissage. Le résultat
n'indique donc pas la taille finale d'une cartouche.

Le rapport JSON indique `kind`, `elements`, `counter`, `before`, `after`,
`asm` et `estimated_cycles_68000`. Le modèle suit les
[tables MC68000](https://wiki.neogeodev.org/index.php/68k_instructions_timings).
Il comprend le prologue, le corps, chaque branche et le retour RTS, hors
appel, interruptions et attentes mémoire. DBRA coûte 10 cycles par tour
et 14 au dernier. SUBQ.W suivi de BNE.S coûte 14 cycles et 12 au dernier.
Ces estimations ne mesurent ni la cadence d'un jeu ni le temps sur console.

## Reproduire sur SER5

Dans une copie temporaire sur le SSD de SER5, sous le verrou commun,
suivre [le protocole](../../CONTRIBUTING.md) pour le banc rapide.
Les sept tests de reconnaissance y sont inclus. Le banc machine demande
en plus le kit de compilation, vasm et Unicorn 2.1.4.
Depuis la racine de cette même copie, avec `IR68_KIT` configuré, exécuter
sous le même verrou les commandes suivantes.

```bash
set -e
source ./env.sh
source port/build.sh
out="$PWD/build/scene"
mkdir -p "$out"
args=("${common[@]:2}" -L "dependency=$out")
for name in ir68_3d ir68_portal pad68 audio68 ir68_fps ir68_2d; do
    src="port/$name/lib.rs"
    if [[ ! -f "$src" ]]; then src="port/$name/src/lib.rs"; fi
    rustc "${args[@]}" --crate-name "$name" "$src" -o "$out/lib$name.rlib"
    args+=(--extern "$name=$out/lib$name.rlib")
done
dir=port/ir68_codegen
probe=(-- rustc "${common[@]:2}" -L "dependency=$out" \
       --extern "ir68_2d=$out/libir68_2d.rlib" "$dir/bench_arrays68.rs")
python3 -B "$dir/compiler.py" --out "$out/dbra.o" "${probe[@]}"
python3 -B "$dir/compiler.py" --no-dbra --out "$out/subq.o" "${probe[@]}"
python3 -B "$dir/run_arrays68.py" "$out/dbra.rust.o" "$out/dbra.o" "$out/subq.o"
```

Le banc compare les trois objets à un calcul indépendant, sur 32 séries
par fonction, soit 288 exécutions. Il contrôle aussi la pile, les registres
préservés et des sentinelles autour des tampons. Il ne lance aucune ROM.

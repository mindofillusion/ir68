# Booléens numériques et chargement d'un plan 2D

## Choisir une tranche

Dans [transition](../ir68_2d/examples/scene.rs), les capacités transmises à
[Preload](../ir68_2d/src/map.rs) sont celles qui restent après réservation
des commandes de l'ancien plan et des autres objets.

```rust
let columns = incoming.batch(words_left, runs_left);
let cost = incoming.traffic(columns);
assert!(cost.words <= words_left && cost.runs <= runs_left);
canvas.preload(&mut incoming, columns);
```

`batch` donne le plus grand nombre de colonnes admissibles et `traffic`
le coût d'une demande limitée aux colonnes restantes. Aucun des deux ne fait
avancer le curseur. Le plan ne devient visible qu'après activation. Vérifier
aussi la fenêtre temporelle de publication avec `schedule`.

| Tranche | Mots | Séries sans coupure | Séries avec coupure |
| --- | ---: | ---: | ---: |
| Vide | 0 | 0 | 0 |
| Première colonne seule | 53 | 4 | 5 |
| Plan entier au départ | 693 | 24 | 45 |
| Une colonne après la première tranche | 32 | 3 | 4 |

La première tranche masque les 21 emplacements. Une colonne coûte ensuite
30 mots de tuiles et deux mots de contrôle. Les 15 lignes se répartissent
sur deux séries si le rang initial dans l'anneau est compris entre 18 et 31.
Les abscisses et le zoom demandent deux séries par tranche non vide.

Le code de `batch` et de `traffic` est déjà compilé dans la rlib quand le
pilote reçoit la scène. Avec rustc 1.85.1 sur MC68000, le premier budget
de 693 mots et 24 séries à l'origine renvoyait **0 colonne au lieu de 21**.
La bibliothèque utilise maintenant le mot haut de la différence de deux
`u16` étendus à 32 bits pour borner les restes et prendre le minimum.
Les deux surcoûts sont des quotients entiers bornés à 0 ou 1.

## Corriger une conversion dans le pilote

Sur MC68000, `Scc` dépose 255 pour vrai dans l'octet bas. Conserver les
huit bits par `AND.L #255` est incorrect après une extension numérique
de `i1`. Une conversion vers un indice de mots pouvait ainsi lire à
l'octet 510 au lieu de l'octet 2. Une sélection entre 16 et 0 donnait 4080.

[truth68.py](truth68.py) reconnaît une comparaison de deux arguments
`i16` ou un test de leur intersection avec zéro. La fonction doit tenir
dans un bloc. La passe exige que les opérandes LLVM et toute la séquence
assembleur correspondent, du chargement des arguments au RTS.
Elle remplace uniquement le masque 255 par 1. Le rapport `.ccr.json`
classe ces corrections dans `scaled_selects` avec le champ `kind`.

| Cas | Condition |
| --- | --- |
| `zext` | Retour numérique sur 8, 16 ou 32 bits |
| `select_bit` | Choix entre une puissance de deux de 1 à 256 et zéro |
| `index_word` | Indice étendu à 32 bits puis lecture d'un mot aligné sur deux octets |

Les retours directs de `i1`, les extensions signées, les autres indexations
et les lectures volatiles restent hors du périmètre. La passe cible la
signature de rustc 1.85.1 avec la cible `m68k-unknown-linux-gnu`.

## Rejouer sur SER5

Dans une copie temporaire sur le SSD de ser5-infra, avec le verrou commun
déjà détenu, les dépendances de l'atelier, llvmlite 0.44, Unicorn 2.1.4
et `m68k-linux-gnu-ar` accessible dans PATH ou via `IR68_AR`. Les
contrôles Python doivent garder les assertions actives.

```bash
set -e
source ./env.sh
source port/build.sh
python3 -B -m unittest -v test_truth68
cg=port/ir68_codegen
out="$PWD/build/booleens"
mkdir -p "$out"
python3 -B "$cg/compiler.py" --out "$out/bools.o" -- rustc "${common[@]:2}" "$cg/bench_truth68.rs"
python3 -B "$cg/run_truth68.py" "$out/bools.o"
args=("${common[@]:2}" -L "dependency=$out")
for name in ir68_3d ir68_portal pad68 audio68 ir68_fps; do
    src="port/$name/lib.rs"
    if [[ ! -f "$src" ]]; then src="port/$name/src/lib.rs"; fi
    rustc "${args[@]}" --crate-name "$name" "$src" -o "$out/lib$name.rlib"
    args+=(--extern "$name=$out/lib$name.rlib")
done
args+=(--crate-name ir68_2d port/ir68_2d/src/lib.rs)
rustc "${args[@]}" -o "$out/libir68_2d.rlib"
rustc "${args[@]}" --emit="llvm-ir=$out/library.ll"
python3 -B "$cg/run_preload68.py" "$out/libir68_2d.rlib" "$out/library.ll"
```

L'émission simultanée de l'IR, de l'objet et de l'assembleur de toute
la bibliothèque 2D a provoqué un arrêt de LLVM 19 sur le banc. Les deux
invocations séparées ci-dessus fonctionnent. Le banc vérifie les indices
de champs dans l'IR et exécute les sections extraites de la rlib.

Les douze fonctions du [banc Rust](bench_truth68.rs) couvrent les dix
conditions de comparaison, une sélection et une extension signée. Les
788 160 appels comprennent 65 680 contrôles de l'adresse et de la taille
de lecture. Le banc de préchargement ajoute 56 672 appels sur 22 positions
du curseur et 32 rangs de départ. Ces contrôles ciblés n'évaluent ni
le temps vidéo ni l'exécution intégrale de la scène.

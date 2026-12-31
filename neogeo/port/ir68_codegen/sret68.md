# Rétablir la pile après un retour indirect de rlib

## Défaut observé

Le kit rustc 1.85.1 pour MC68000 utilise un pointeur caché pour
renvoyer certains agrégats. Dans le [banc Rust](bench_sret68.rs),
`Phase::LIVE.between` reçoit ce pointeur en première position sur
la pile. L'appelant a déjà réservé les arguments sortants dans son
cadre de 44 octets. L'appelé déplace l'adresse de retour de quatre
octets avant le RTS. Au retour, le SP de l'appelant vaut donc le SP
attendu plus quatre. Le second mot long de la position est lu à la
place du premier. Après deux appels, le décalage atteint huit octets.

## Utilisation

Le traitement est facultatif. Passer `--sret-rlib FICHIER` pour chacune
des bibliothèques réellement liées. Les options explicites remplacent
la liste de `IR68_SRET_LIBS`, séparée par `:` sous Linux. Relancer la
compilation si les bibliothèques changent. Le pilote écrit un fichier `.sret.json` à côté
de l'objet. La liste `restored` identifie les instructions ajoutées et
la liste `skipped` décrit les sites reconnus mais conservés. Les lignes
sont celles de l'assembleur à l'entrée de la passe. Les valeurs de
`bytes` et `stack_bytes` désignent respectivement la taille du résultat
et la correction de pile. Sans option ni variable, le traitement reste désactivé.

Ajouter `--require-sret` pour arrêter la construction avant l'écriture
de l'objet final si une correction reconnue a été écartée. Ce mode
exige au moins une bibliothèque et l'assembleur de l'appelant. Le
rapport de refus permet d'identifier le site à revoir. Toujours vérifier
le code de sortie avant d'utiliser un objet qui pourrait dater d'une
compilation antérieure.

Dès qu'une correction est appliquée, le pilote relit l'objet ELF après
les autres passes. Chaque paire appelant et appelé doit présenter le
nombre annoncé de JSR absolus avec relocalisation R_68K_32 sans décalage
et l'opcode $598F immédiatement après l'adresse. Un écart bloque la
production de l'objet final, même sans `--require-sret`.

Le [module](sret68.py) croise trois observations avant d'ajouter
`subq.l #4, %sp` juste après le JSR. Cette instruction sur registre
d'adresse ne touche pas les indicateurs.

1. L'IR du kit déclare et appelle directement le même symbole Rust
   externe avec un premier pointeur `sret` de même taille. Le nombre
   d'appels doit correspondre aux JSR du même appelant.
2. L'assembleur de l'appelant présente un cadre fixe, un pointeur
   écrit en tête des arguments et une seule sortie équilibrée. Une
   compensation déjà présente exclut le cadre. Le retour indirect
   éventuel de l'appelant reste intact.
3. Une seule définition couvre la section de code dans les archives
   fournies. Le désassemblage de chaque RTS montre le même déplacement
   de l'adresse de retour. Un saut indirect ou une branche vers le
   milieu de la séquence fait écarter la définition.

Les causes `callee`, `calls` et `frame` désignent respectivement une
preuve absente dans les bibliothèques, une divergence des appels et
un cadre ou un passage du pointeur non reconnu. Une liste vide
n'atteste pas l'intégralité de l'ABI. La passe cible les noms Rust
historiques et les résultats de type tableau d'octets dans l'IR.
Elle laisse de côté les appels indirects, les symboles C et les
autres conventions. Les appels internes fastcc continuent à relever
de [returns68.py](returns68.py). Une rlib déjà produite reste intacte,
y compris si elle contient elle-même des appels à corriger.

## Reproduction sur le SSD de SER5

Dans une copie temporaire de ser5-infra avec le verrou commun déjà
détenu. Utiliser le kit 1.85.1, llvmlite 0.44, Unicorn 2.1.4 et les
outils GNU m68k. Les variables `IR68_AR`, `IR68_OBJDUMP` et `IR68_AS`
permettent de préciser les exécutables.

```bash
set -e
source ./env.sh
source port/build.sh
unset IR68_SRET_LIBS
cg=port/ir68_codegen
out="$PWD/build/retours"
mkdir -p "$out"
python3 -B -m unittest -v test_sret68
args=("${common[@]:2}" -L "dependency=$out")
libs=()
for name in ir68_3d ir68_portal pad68 audio68 ir68_fps ir68_2d; do
    src="port/$name/lib.rs"
    if [[ ! -f "$src" ]]; then src="port/$name/src/lib.rs"; fi
    lib="$out/lib$name.rlib"
    rustc "${args[@]}" --crate-name "$name" "$src" -o "$lib"
    libs+=("$lib")
    args+=(--extern "$name=$lib")
done
python3 -B "$cg/compiler.py" --out "$out/avant.o" -- rustc "${args[@]}" "$cg/bench_sret68.rs"
export IR68_SRET_LIBS="$(IFS=:; echo "${libs[*]}")"
python3 -B "$cg/compiler.py" --out "$out/apres.o" -- rustc "${args[@]}" "$cg/bench_sret68.rs"
python3 -B "$cg/compiler.py" --out "$out/scene.o" -- rustc "${args[@]}" \
    --crate-name scene26 port/ir68_2d/examples/scene.rs
unset IR68_SRET_LIBS
python3 -B "$cg/run_sret68.py" "$out/libir68_2d.rlib" "$out/avant.o" "$out/apres.o" "$out/scene.o"
```

Le [banc machine](run_sret68.py) mesure le SP au retour du premier
appel d'origine. Il exécute ensuite les trois fonctions corrigées,
dont un double appel et une fonction qui retourne à son tour un
tableau. Les 12 480 exécutions contrôlent les résultats, la pile et
les registres préservés. Le chemin LIVE ne doit jamais appeler
la multiplication externe. Son adresse est laissée hors mémoire.

Pour la scène, le banc rapproche le rapport des relocalisations de
l'objet final. Il extrait les trois paires JSR et SUBQ qui appellent
`Sprite::position` et les lie aux véritables fonctions de la rlib.
58 044 positions vérifient le découpage, les deux limites verticales,
la pile et les sentinelles. Les autres appels et la scène complète
ne sont pas exécutés par ce banc. Les tailles portent sur les
sections exécutables avant liaison, sans mesure de cadence.

## Définitions de la même unité de compilation

`--sret-local` ajoute à l'analyse les définitions Rust `define dso_local void` avec paramètre initial `sret`. La preuve vient de l'objet brut émis par la même invocation de rustc. Elle reprend le contrôle des sorties, du cadre fixe, du pointeur passé et des relocalisations finales. Un appel retenu reçoit `SUBQ.L #4,SP` immédiatement après le JSR. Le champ `library` du rapport contient alors le nom de l'objet local.

Sans cette option, l'analyse des rlib conserve son périmètre. L'option se combine avec `--sret-rlib` et `--require-sret`. Les conventions `fastcc`, les appels indirects et les symboles C sans nom Rust restent hors de ce mécanisme. Voir le [couloir IR68 FPS](../ir68_fps/SCENE.md) pour le cas du retour de 14 octets.

# Courbes de guidage et de piste sur MC68000

## Choix de la précision

Le guidage et la trajectoire emploient le même polynôme cubique. Les deux
bibliothèques restent indépendantes et utilisables en `no_std`. Le poids
de transition va de zéro à l'unité avec une pente nulle aux extrémités.

| Bibliothèque | Fonction constante | Unité | Poids au quart du trajet |
| --- | --- | ---: | ---: |
| [ir68_guide](../ir68_guide/lib.rs) | `ease_q8` | 256 | 40 |
| [ir68_race](../ir68_race/lib.rs) | `ease_q10` | 1 024 | 160 |

Pour une unité N et une fraction t bornée à N, le résultat est
`(t² × (3N − 2t) + N²/2) / N²` avec division entière. L'arrondi à
mi-chemin choisit le plus grand entier. Les deux fonctions acceptent
tout `u16`. À partir de N elles renvoient N.

### Déplacement latéral

`Steering::Yield` conserve la voie de croisière jusqu'à `start` et la voie
de refuge à partir de `end`. Les voies peuvent être croissantes ou
décroissantes entre 0 et 64. Les seuils doivent être strictement ordonnés.
Pour les entrées intermédiaires, la différence de deux positions signées
est calculée sur 32 bits avant la mise à l'échelle. Le numérateur est au
plus égal à 65 535 × 256 et le dénominateur est positif.

Avec une voie initiale de 52 et un refuge à 16, les seuils 12 et 54
donnent 34 à la position 33. Une entrée de −32 768 doit encore donner 52.

### Profil ouvert

`bend` interpole les deux coordonnées signées des clés d'un trajet.
Pour K clés, il y a K − 1 intervalles. La position terminale restitue
directement la dernière clé. Une table doit comporter au moins deux
clés et la position doit appartenir à l'intervalle de zéro à la longueur
incluse. La longueur doit être non nulle.

Pour plus de 65 535 intervalles, le nombre d'intervalles est d'abord
décomposé en quotient et reste par la longueur. La position multipliée
par le reste tient sur 32 bits. Le produit des deux autres termes est
inférieur au nombre d'intervalles. Cette décomposition conserve le reste
exact qui sert à calculer la fraction Q10.

Les deux coordonnées sont évaluées explicitement. Dans un prototype
avec `array::from_fn`, LLVM 19 insérait des copies de registre entre la
comparaison et le retour de boucle, ce qui rendait le test de fin incorrect
sur MC68000. Un défaut analogue touchait la sélection du poids de guidage.
Le banc exécute donc aussi le code extrait des rlib, compilé séparément
du pilote de scène.

## Sélection par le compilateur

[ease68.py](ease68.py) reconnaît deux fonctions C complètes après
inlining. Le graphe LLVM doit contenir le test non signé, le chemin du
polynôme et la jonction des deux résultats avec leurs prédécesseurs exacts.
La section ELF doit être isolée et comporter deux appels à `__mulsi3`.
Une signature, une branche ou une constante différente empêche la sélection.

En Q8, le carré de 255 tient dans un mot. Deux `MULU.W` suffisent.
En Q10, le carré de 1 023 occupe vingt bits. La passe multiplie séparément
son mot bas et son mot haut par le facteur commun, puis additionne les
contributions avant l'arrondi. Le produit total ne dépasse pas 2³⁰.
Aucun décalage immédiat ne dépasse huit positions.

## Résultats sur le SSD de SER5

| Section | Octets initiaux | Octets après modification | Contrôle |
| --- | ---: | ---: | --- |
| `lane_weight` | 102 | 42 | 65 536 entrées par objet |
| `bend_weight` | 102 | 60 | 65 536 entrées par objet |
| `Steering::lane` dans la rlib | 380 | 246 | 327 936 appels |
| `bend` dans la rlib | 432 | 468 | 132 119 appels |

Les deux premières lignes comparent rustc et le pilote sur les mêmes
sources. Les deux dernières comparent les tailles des bibliothèques de
départ et modifiées. La prise en charge des grandes tables et le calcul
séparé des deux axes ajoutent 36 octets à `bend`. Les méthodes des rlib
conservent des appels 32 bits à `__mulsi3` et `__udivsi3`. Les dépendances
aux produits et divisions 64 bits ont disparu de ces chemins.

Le [banc machine](run_ease68.py) simule la convention des auxiliaires
arithmétiques 32 bits. Les branches de panique pointent hors de la mémoire
émulée. Le contrôle porte sur les entrées valides, la pile, les registres
préservés et la conservation des données. La disposition de l'énumération
et le retour d'une paire sont ceux de rustc 1.85.1 pour cette cible.
Le banc inclut une table de 65 543 clés. Les tailles portent sur les
sections avant liaison et ne donnent aucune mesure de cadence.

## Reproduction

Dans une copie temporaire sur le SSD de ser5-infra, avec le verrou commun
déjà détenu, le kit m68k, llvmlite 0.44, Unicorn 2.1.4 et
`m68k-linux-gnu-ar` accessible via PATH ou `IR68_AR`. Garder les assertions
Python actives.

```bash
set -e
source ./env.sh
source port/build.sh
python3 -B -m unittest -v test_ease68
out="$PWD/build/curves"
mkdir -p "$out"
cg=port/ir68_codegen
for crate in ir68_guide ir68_race; do
    rustc "${common[@]:2}" --crate-name "$crate" "port/$crate/lib.rs" -o "$out/lib$crate.rlib"
done
python3 -B "$cg/compiler.py" --out "$out/easing.o" -- rustc "${common[@]:2}" \
    --extern "ir68_guide=$out/libir68_guide.rlib" --extern "ir68_race=$out/libir68_race.rlib" \
    "$cg/bench_ease68.rs"
python3 -B "$cg/run_ease68.py" "$out/easing.rust.o" "$out/easing.o" \
    "$out/libir68_guide.rlib" "$out/libir68_race.rlib"
```

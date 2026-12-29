# Taille du code de la scène 2D et tuiles SCB1

Le profil 2D peut raccourcir les instructions émises par rustc avec
`IR68_COMPACT=1`. Le réglage est facultatif. La correction de la
sélection par masque est indépendante de cette option.

## Tuiles partagées

Le type [ir68_3d::scb1::Tile](../ir68_3d/scb1.rs) est réexporté à l'emplacement
historique `ir68_2d::sprite::Tile`. Une colonne peut donc recevoir les tuiles
d'un producteur 3D sans conversion. La construction et la lecture sont
disponibles en contexte constant et ne nécessitent ni allocation ni accès vidéo.

```rust
use ir68_2d::sprite::Tile;

let old = Tile::from_words([0x1234, 0x0951]).unwrap();
assert_eq!(old.id(), 0x5_1234);
assert_eq!(old.palette(), 9);
assert_eq!(old.flips(), (true, false));
let new = old.with_palette(2).with_flips(false, true);
assert_eq!(new.words(), [0x1234, 0x0252]);
```

Le mot d'attributs reprend le format produit par `Tile::new`.

| Bits | Usage |
| --- | --- |
| 15 à 8 | Palette |
| 6 à 4 | Bits 18 à 16 de l'identifiant |
| 1 et 0 | Miroir vertical et miroir horizontal |
| 7, 3 et 2 | Refusés par `from_words` dans ce format de tuile statique |

Les limites ci-dessus décrivent ce sous-ensemble du moteur.
Pour modifier seulement la palette d'une tuile, `with_palette` conserve
l'identifiant et les deux miroirs. `Column::changes` peut transmettre
uniquement le mot d'attributs modifié quand le regroupement est désactivé.

## Correction d'une sélection de sentinelle

Le [banc SCB1](bench_scb1.rs) décode un identifiant ou renvoie `u32::MAX`
pour une entrée non représentable. Avec rustc 1.85.1, le code produit pour
cette sélection enchaîne CMP et SUBX. CMP définit la retenue C et conserve
X, tandis que SUBX lit X. Le contrôle CCR d'IR68 rejetait donc cette fonction.

[La correction](mask_select68.py) vérifie que le même masque constant
apparaît dans l'IR et l'assemblage. Il faut une seule comparaison à zéro,
une sélection de −1 si le masque est non nul, puis le retour du résultat.
La séquence en fin de fonction doit correspondre au schéma vérifié, y
compris le OU final. TST et SNE donnent alors un octet nul ou plein,
étendu au mot puis au long avant le OU. Le résultat ne dépend plus de X.
Les rapports CCR et 3D indiquent les sites corrigés dans `mask_selects`.
Les autres séquences CMP/SUBX restent soumises au contrôle bloquant habituel.

## Réduction facultative de l'assemblage

[La passe](compact68.py) intervient uniquement quand IR68 réassemble déjà
le code après ses protections de pile, d'adressage ou de CCR. Elle ne
modifie pas les accès aux ports ni la largeur des lectures mémoire.

| Règle | Remplacement | Sites sur scene26 |
| --- | --- | ---: |
| `stack` | Ajustement long de SP par ADDQ, SUBQ ou LEA selon le déplacement | 331 |
| `test_zero` | Comparaison immédiate à zéro sur registre de données par TST de même taille | 158 |
| `reuse_flags` | Suppression de la comparaison si le registre et les indicateurs viennent d'être établis à la même largeur | 69 |
| `zero_extend` | Copie et masque par remise à zéro, copie courte puis TST.L | 176 |

Une paire ne franchit pas d'étiquette. Une source mémoire ne peut être
qu'un accès simple à la pile déjà de la largeur voulue. Le TST.L final
rétablit en particulier le signe du résultat étendu par zéro. Pour SP,
les formes utilisées laissent les indicateurs inchangés.

Le pilote contrôle d'abord l'assemblage initial. La présence d'assembleur
intégré, d'adressage par PC ou de tables de saut reconnues désactive
l'essai de réduction. Les noyaux préservés de `batch114t` sont exclus.
Après une seconde vérification CCR et un nouvel assemblage, le pilote
contrôle les tailles par section, les données, les symboles et les cibles
des relocalisations. Il refuse les adresses intérieures vers une section
réduite. Si le contrôle échoue, il reprend l'objet protégé.

Le rapport `*.compact.json` distingue les états suivants.

- `not-reassembled` indique que le pilote n'avait pas à réassembler ce module.
- `inline-asm`, `unsupported` et `unchanged` signalent une exclusion ou l'absence de motif.
- `retained` signale un refus de la seconde version.
- `applied` donne les règles appliquées, le nombre de sections réduites et les tailles cumulées du code avant les spécialisations de fonctions.

L'option effectue un assemblage supplémentaire quand elle trouve des motifs.
Elle n'est pas activée par défaut.

## Reproduire sur SER5

Dans une copie temporaire sur le SSD de SER5, suivre le [protocole commun](../../CONTRIBUTING.md).
Le banc suivant demande GNU as pour MC68000, rustc 1.85.1, llvmlite 0.44
et Unicorn 2.1.4. Exécuter depuis la racine de la copie sous le verrou commun.

```bash
set -e
source ./env.sh
source port/build.sh
unset IR68_COMPACT
python3 -B -m unittest -v test_compact68 test_mask_select68
out="$PWD/build/compact"
cg=port/ir68_codegen
mkdir -p "$out"
args=("${common[@]:2}" -L "dependency=$out")
for name in ir68_3d ir68_portal pad68 audio68 ir68_fps ir68_2d; do
    src="port/$name/lib.rs"
    if [[ ! -f "$src" ]]; then src="port/$name/src/lib.rs"; fi
    rustc "${args[@]}" --crate-name "$name" "$src" -o "$out/lib$name.rlib"
    args+=(--extern "$name=$out/lib$name.rlib")
done
scene=(-- rustc "${args[@]}" --crate-name scene26 port/ir68_2d/examples/scene.rs)
tile=(-- rustc "${common[@]:2}" -L "dependency=$out" \
      --extern "ir68_2d=$out/libir68_2d.rlib" "$cg/bench_scb1.rs")
python3 -B "$cg/compiler.py" --out "$out/normal.o" "${scene[@]}"
python3 -B "$cg/compiler.py" --out "$out/scb-normal.o" "${tile[@]}"
IR68_COMPACT=1 python3 -B "$cg/compiler.py" --out "$out/compact.o" "${scene[@]}"
IR68_COMPACT=1 python3 -B "$cg/compiler.py" --out "$out/scb.o" "${tile[@]}"
python3 -B "$cg/run_compact68.py" "$out/normal.rust.o" "$out/compact.rust.o" \
    "$out/scb-normal.o" "$out/scb.o"
```

## Résultats et limites

Sur la scène 2D, le code exécutable passe de 47 548 à 45 720 octets,
soit 1 828 octets de moins sur 150 sections. L'assemblage des deux
fonctions SCB1 passe de 166 à 140 octets. Les mesures portent sur les
sections avant liaison, sans estimation de cadence ni de taille de ROM.

Le [banc machine](run_compact68.py) compare 44 séquences sur 14 valeurs
et les 32 états initiaux du CCR, soit 19 712 comparaisons. Il effectue
aussi 200 appels des routines de remplissage et d'égalité de scene26 et
393 216 appels SCB1 sur les deux objets. Chaque mot d'attributs est
présenté au décodeur avec X à zéro et à un.

La routine interne d'égalité entre deux blocs de huit octets de cette
version de rustc renvoie 255 pour vrai et 0 pour faux. Le banc contrôle
ces valeurs exactes dans les deux objets. Une conversion vers un indice
0 ou 1 demanderait une normalisation séparée. Le banc dépend des formes
LLVM de cette version et des deux instanciations présentes dans scene26.
Il ne simule ni un jeu complet ni les périphériques vidéo.

# Produits signés, registres et cycles du MC68000

## Choisir une fonction Rust

[ir68_3d::fixed](../ir68_3d/fixed.rs) est également disponible sous `ir68_2d::fixed`. Ces fonctions travaillent sans allocation et peuvent être évaluées dans une constante.

| Fonction | Résultat et domaine |
| --- | --- |
| `squared_len(x,y)` | Somme exacte des carrés de deux i16 dans un u32. Le maximum 2³¹ impose un retour non signé. |
| `squared_balance(x,y)` | Carré de x moins carré de y dans un i32. Le signe indique la composante de plus forte amplitude. |
| `mul_high(x,y)` | Seize bits hauts du produit signé, étendus sur i32. L'arrondi va vers moins l'infini. |
| `mul_shift::<N>(x,y)` | Fonction existante. Décalage de 0 à 31, puis conservation du mot bas signé. Le résultat reboucle sur 16 bits. |

Le [corps mobile 2D](../ir68_2d/src/platform.rs) utilise deux composantes Q8. Leurs carrés sont en Q16. Un seuil de cinq pixels par pas vaut donc `25u32 << 16` après mise au carré.

```rust
use ir68_2d::platform::Body;

fn fast_horizontal(body: &Body<'_>) -> bool {
    body.speed_squared() >= (25u32 << 16) && body.axis_balance() > 0
}
```

La bibliothèque ne modifie pas le mouvement. Les deux méthodes lisent la vitesse déjà calculée. Un solde nul peut indiquer une diagonale ou l'arrêt. Tester la vitesse au carré pour les distinguer.

## Quand le compilateur intervient

Le [pilote](compiler.py) active cette sélection avec le cache de registres habituel. Pour retrouver le chemin antérieur des produits et désactiver aussi le cache des autres passes, utiliser `--no-register-cache`. Le pilote ne transforme que les fonctions reconnues. L'appel d'une fonction Rust intégrée dans un bloc plus complexe ne garantit pas sa spécialisation.

[lower.py](lower.py) reconnaît une fonction C à bloc unique, de un à quatre mots signés passés sur pile, renvoyant i32 ou un i16 tronqué avec extension de signe. Les mots des arguments se trouvent à 6, 10, 14 et 18 octets de SP. Le résultat va dans D0. Le calcul se limite à un ou deux produits, à leur somme ou différence et à un décalage constant admissible. Les entrées non signées, les décalages variables et les expressions non reconnues ne sont pas assimilés à ce modèle.

LLVM peut produire `(x+y)*(x-y)` pour `x*x-y*y`. Les facteurs intermédiaires peuvent dépasser 16 bits. La passe distribue les produits dans l'arithmétique modulo 2³² et élimine les termes opposés avant sélection. Elle refuse les développements qui ne se réduisent pas à un ou deux termes pris en charge. Tronquer d'abord la somme aurait donné un résultat faux pour certaines grandes amplitudes.

[products68.py](products68.py) effectue ensuite les choix suivants.

- Pour un carré, charger le mot une seule fois et utiliser le même registre comme source et destination de MULS.W.
- Pour un facteur partagé, réserver D0 et D1 et calculer en dernier le produit qui écrase le facteur. Conserver l'ordre des termes dans SUB.L. Aucun registre supplémentaire à sauvegarder.
- Pour les extractions Q9 à Q11 sur mot, décaler à gauche puis échanger les deux mots et étendre le signe. Pour un décalage arithmétique de 16 à 31 sur résultat long, extraire le mot haut, compléter le décalage sur mot et étendre le signe.
- Conserver la séquence simple si le candidat augmente la taille ou l'une des deux bornes de cycles. Vérifier les octets assemblés avant de publier le rapport. Une divergence d'encodage interrompt la compilation.

## Interpréter le rapport

Chaque spécialisation de type `integer` dispose d'un champ `timing` dans le JSON du pilote. `selected` décrit la séquence retenue. `plain` décrit la traduction directe des mêmes termes après reconnaissance. Pour les expressions nouvellement reconnues, cette traduction n'est pas le code précédemment produit par rustc. `rules` énumère les choix locaux, par exemple `square`, `shared-factor`, `extract-word` ou `signed-high`.

Le modèle couvre uniquement les instructions émises par cette passe. Il inclut RTS et les accès d16(SP), sans l'appel, l'attente du bus, les interruptions, la contention ou le placement de l'appelant. `argument_reads` compte les lectures de mots des arguments. `local_stack_bytes` exclut les paramètres et l'adresse de retour. Les autres familles de fonctions ne reçoivent pas d'estimation inventée.

La table de référence est celle du [manuel Motorola MC68000, chapitre 7](https://www.bitsavers.org/components/motorola/68000/68000/MC68000_16-Bit_Microprocessor_Apr83.pdf#page=74), également présentée dans le [tableau NeoGeoDev](https://wiki.neogeodev.org/index.php/68k_instructions_timings). Une multiplication signée coûte nominalement 38 à 70 cycles hors adressage, selon les transitions de bits du multiplicateur. Le mode d16(SP) ajoute huit cycles. Le changement de l'ordre des facteurs peut modifier le coût d'un appel particulier. Les bornes ne constituent ni un chronométrage ni une garantie individuelle de gain.

## Résultats ciblés sur SER5

Le [banc Rust](products.rs) contient sept fonctions. La colonne de référence provient du compilateur du commit `78a72ca` appliqué aux mêmes sources. Les tailles sont les sommes des sections ELF de fonctions, sans métadonnées, remplissage, routines partagées ni cartouche. Les bornes de cycles concernent le code sélectionné.

| Fonction | Référence, octets | Lot 2, octets | Cycles estimés | Lectures des arguments |
| --- | ---: | ---: | ---: | ---: |
| square | 32 | 8 | 66–98 | 1 |
| speed2 | 20 | 16 | 124–188 | 2 |
| balance | 56 | 16 | 124–188 | 2 |
| common | 46 | 18 | 132–196 | 3 |
| high | 14 | 14 | 82–114 | 2 |
| q10 | 16 | 16 | 102–134 | 2 |
| q15 | 16 | 16 | 90–122 | 2 |
| **Total** | **200** | **104** | | |

Sur cet échantillon, quatre fonctions étaient spécialisées avant le lot 2 et sept le sont après. L'objet construit avec `--no-register-cache` est identique à la référence sur ce cas. Le gain de 96 octets ne se transpose pas directement à un jeu.

## Reproduire sur SER5

Suivre le [protocole commun](../../CONTRIBUTING.md) et inspecter les scripts avant exécution. Le banc rapide comprend les tests unitaires de sélection. Le banc supplémentaire nécessite vasm, les six bibliothèques de la scène, le module Python Unicorn 2.1.4 et le cœur M68000. Utiliser une copie temporaire sur le SSD de SER5 sous le verrou commun, à la racine du dépôt. Les métadonnées core et compiler_builtins doivent conserver le MIR optimisé et correspondre à rustc. La série publiée utilise rustc 1.85.1, llvmlite Debian 0.44.0 et vasm 2.0f.

```bash
source ./env.sh
source port/build.sh
bash tools/compile_scene.sh
args=(rustc "${common[@]:2}" -L "dependency=$PWD/build/scene"
      --extern "ir68_2d=$PWD/build/scene/libir68_2d.rlib"
      port/ir68_codegen/products.rs)
python3 -B port/ir68_codegen/compiler.py --no-register-cache --out build/plain.o -- "${args[@]}"
python3 -B port/ir68_codegen/compiler.py --out build/opt.o -- "${args[@]}"
python3 -B port/ir68_codegen/run_products68.py build/opt.o build/plain.o
```

Le [banc différentiel](run_products68.py) contrôle D0, le retour, le pointeur de pile et les données de l'appelant. Il vérifie 4 727 cas tirés des sections de l'objet optimisé et 15 552 cas synthétiques. Ces derniers couvrent les 32 décalages pour deux largeurs de sortie et 162 combinaisons de facteurs et de signes assemblées avec vasm. Aucun test de rendu ou de cadence n'est effectué.

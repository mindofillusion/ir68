# Lecture volatile de 16 bits avant BTST sur MC68000

[Chaîne Neo Geo](README.md) · [Autres lectures volatiles](NEOGEO-LECTURES.md) · [Banc SER5](VALIDATION-SER5.md)

## Symptôme et périmètre

Pendant les essais des jets de combat de Pixel Dungeon, la lecture d’un masque de 16 bits suivie du test d’un bit variable consultait le mot voisin. Le [cas Rust minimal](tools/volatile_bit.rs) permet de reproduire le défaut sur le profil LLVM 19. L’IR conserve `load volatile i16`, puis limite l’indice à 0…15 et teste le masque. Pourtant l’assembleur émis contient `move.l $107004,%d1` puis `btst %d0,%d1`. Sur le 68000, les 16 bits faibles de ce registre viennent alors de $107006. Même en cas de valeurs identiques, le bus lit un mot supplémentaire.

Avec `--word-guards`, [word_btst](port/ir68_codegen/width68.py) remplace uniquement ce MOVE.L par MOVE.W. Le test utilise les 16 bits bas. Les bits hauts conservent leur ancienne valeur et la branche immédiate exploite Z produit par BTST. L’option reste désactivable.

Le profil exige dans la même fonction une adresse absolue unique alignée sur quatre octets, la chaîne LLVM de lecture et de décalage sur 16 bits avec test contre zéro, un indice masqué par 15 dans le même registre, une destination distincte et une branche BEQ ou BNE. Il accepte aussi le masque en deux instructions AND.W puis AND.L. Les adresses calculées, les occurrences multiples, l’assembleur intégré, les usages supplémentaires du résultat et les séquences ambiguës restent hors du profil. Ce filtre local ne certifie pas toutes les lectures volatiles possibles.

## Reproduction du code machine

Depuis `neogeo/` avec le kit configuré et les outils GNU m68k. Les deux variantes utilisent explicitement le profil de scène 2D du jeu. Sans le paramètre `--extern ir68_2d`, le témoin peut suivre le chemin objet direct de LLVM, qui encode aussi la branche différemment. Examiner l’objet final.

```bash
set -eo pipefail
source env.sh
source port/build.sh
bash tools/compile_scene.sh
D=$(mktemp -d)
for mode in control guarded; do
    flags=()
    if [ "$mode" = guarded ]; then flags+=(--word-guards); fi
    python3 -B port/ir68_codegen/compiler.py "${flags[@]}" --out "$D/$mode.o" -- \
        rustc "${common[@]:2}" -L "dependency=$PWD/build/scene" \
        --extern ir68_2d="$PWD/build/scene/libir68_2d.rlib" --crate-name ir68demo tools/volatile_bit.rs
    m68k-linux-gnu-objdump -d "$D/$mode.o"
    m68k-linux-gnu-objcopy -j .text.test_bit -O binary "$D/$mode.o" "$D/$mode.bin"
done
(cd port/ir68_codegen && python3 -B -m unittest test_word_btst test_display_words)
```

Dans la fonction de 36 octets, le mot à l’offset 14 passe de `2239` à `3239`. Les autres octets restent identiques. La [suite ciblée](port/ir68_codegen/test_word_btst.py) exerce les deux formes, les registres, les changements d’adresse, l’idempotence et les refus.

## Mesures du 31 décembre 2026

La branche de travail issue de `51491c8` a été compilée sous Debian 13 amd64. Sur le SER5, le [lanceur](tools/essais_ser5.py) a réussi 764 tests Rust dans 61 exécutables et 214 tests Python, soit **978 tests réussis**. Les quatre nouveaux tests BTST sont inclus. La [campagne historique de 952 tests](VALIDATION-SER5.md) reste attachée à son commit.

Une cartouche temporaire sous Geolith appelle le code extrait ci-dessus pour les 65 536 mots et les 16 indices. Elle place le complément du masque dans le mot voisin et contrôle la valeur écrite par le code Rust. L’inversion est volontaire pour rendre chaque lecture incorrecte observable. Le [banc complémentaire du jeu](https://github.com/mindofillusion/pixel-dungeon-neogeo/tree/M206/tools/parity) explique la reproduction avec les BIOS de l’utilisateur.

| Système | Essais par variante | Écarts sans option | Écarts avec option | Images par variante |
|---|---:|---:|---:|---:|
| AES | 1 048 576 | 1 048 576 | 0 | 4 106 |
| MVS | 1 048 576 | 1 048 576 | 0 | 4 380 |

Le test porte sur le profil précis décrit ci-dessus et s’exécute en émulation. La ROM jouable M206 reste compilable avec son IR68 épinglé grâce à une lecture explicite de la paire de mots dans le jeu.

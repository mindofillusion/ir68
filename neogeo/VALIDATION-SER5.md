# Validation du dépôt public sur SER5 · 31 décembre 2026

Une [campagne complémentaire de 978 tests](BTST-SER5.md) couvre la correction BTST sur la branche issue de `51491c8`. Les résultats ci-dessous concernent la révision antérieure.

**952 tests réussis sur 952, aucun échec et aucun test ignoré.** Le [commit public 2c82dcf](https://github.com/mindofillusion/ir68/tree/2c82dcf53a40c86b938e9ea56697a7883978d80e) a été cloné dans un dossier neuf. Le répertoire de travail était propre avant et après la compilation. Les sources du banc proviennent exclusivement du sous-arbre `neogeo/` de ce commit. Le kit de compilation et les dépendances d’exécution sont externes.

| Suite | Exécution | Tests réussis |
|---|---|---:|
| Rust | 60 exécutables x86_64 distincts | 746 |
| Python | Tests du compilateur, du conditionnement des cartouches et de l’audio | 206 |
| **Total** | **Sortie du lanceur avec le code 0** | **952** |

Le décompte indépendant des 60 lignes de résultats Rust donne 746 succès. Chaque ligne indique zéro échec, zéro test ignoré et zéro test filtré. La suite Python a terminé avec `OK`. Le résultat reproduit les effectifs du [banc de développement du 30 décembre](NEOGEO-LECTURES.md#validation-du-30-décembre-2026).

## Vérification complémentaire avec Pixel Dungeon M200

Le 31 décembre 2026, deux reconstructions depuis les dépôts publics ont chacune réussi 281 scénarios Geolith sur le SER5, dont 16 parcours complets. Ces essais s’ajoutent au banc rapide de 952 tests. Les 1 834 captures de chaque série correspondent à celles de M200.

La révision 73d962b reproduit les trois ROM publiées à l’octet près. Avec 4eab496, deux octets par ROM changent dans les masques de la file Z80. Reprendre uniquement le pilote d’origine rétablit les trois empreintes. La compilation supplémentaire de 7ea45fa conserve les empreintes obtenues avec 4eab496.

Voir le [rapport de comparaison et les empreintes](https://github.com/mindofillusion/pixel-dungeon-neogeo/blob/c23bad5d473fb37107883aa354b1ffab2edb9f1f/Validation/Reconstruction-M200.md) et le [script de reconstruction](https://github.com/mindofillusion/pixel-dungeon-neogeo/blob/c23bad5d473fb37107883aa354b1ffab2edb9f1f/rebuild-public.sh).

Pour rejouer les 281 scénarios, suivre le [guide du banc public](https://github.com/mindofillusion/pixel-dungeon-neogeo/blob/main/GEOLITH.md). La commande `bash test-geolith.sh "$HOME/bios"` se lance depuis le dépôt du jeu avec aes.zip et neogeo.zip. Le [rapport sur SER5](https://github.com/mindofillusion/pixel-dungeon-neogeo/blob/main/Validation/Geolith-public.md) détaille les comparaisons des parcours et des captures.

## Reproduire la préparation

Sur le poste de compilation Linux x86_64, avec le [kit externe](README.md#préparer-une-scène) configuré dans `IR68_KIT`, utiliser Rust 1.85.1 et LLVM 19. Les commandes suivantes isolent les fichiers suivis par Git des fichiers produits par les scripts.

```bash
set -euo pipefail
git clone https://github.com/mindofillusion/ir68.git ir68-verification
cd ir68-verification
git checkout --detach 2c82dcf53a40c86b938e9ea56697a7883978d80e
git status --porcelain
work=$(mktemp -d)
git archive HEAD:neogeo | tar -xf - -C "$work"
cd "$work"
source env.sh
python3 -B tools/compile_bancs.py
bash tools/compile_scene.sh
```

Le [banc Rust](tools/compile_bancs.py) compile les exécutables hôtes. Le [script de scène](tools/compile_scene.sh) prépare l’IR LLVM et l’assembleur m68k. Transférer les répertoires `port/`, `console/`, `tools/` et les deux archives de `build/` dans une copie temporaire neuve sur le SSD du SER5. Le SHA-256 du paquet transféré a été contrôlé avant extraction.

| Archives reçues pour cette exécution | SHA-256 |
|---|---|
| `build/rust-ser5.tar.xz` | `01e4645c5d95ef8149f7257b3ba3b6cfa403ece342bdab6b45ace18be5f2386d` |
| `build/scene-ser5.tar.gz` | `da4e7b7c7dbbee72df20c9fdf4d3d2bb64b842bba5574b0c159f110d31169476` |

Ces empreintes identifient les archives de cette session. Les dates intégrées aux archives peuvent varier entre deux compilations.

## Exécution sur le SER5

Le [lanceur](tools/essais_ser5.py) vérifie la machine et le répertoire temporaire. Cette exécution a utilisé Python 3.13.5, llvmlite 0.44.0, les binutils GNU m68k et VASM. Dans le répertoire de la copie, les dépendances externes ont été regroupées sous `runtime/`.

```bash
export PATH="$PWD/runtime:$PATH"
export PYTHONPATH="$PWD/runtime"
export LD_LIBRARY_PATH="$PWD/runtime"
export IR68_VASM="$PWD/runtime/vasmm68k_mot"
export TMPDIR="$PWD/build" XDG_CACHE_HOME="$PWD/build/cache"
flock -w 1800 "$HOME/neo-atelier-temp/.vgr-essais.lock" python3 -B tools/essais_ser5.py
```

Extrait du résultat du lanceur, avec la ligne de progression omise.

```text
Rust, 60 exécutables, 746 tests réussis
Ran 206 tests in 0.744s

OK
```

Les 0,744 seconde concernent uniquement la suite Python. Le banc couvre notamment la [lecture volatile répétée](port/ir68_codegen/test_display_words.py), les [cartes synthétiques](port/ir68_2d/src/card.rs), les [chemins](port/ir68_2d/src/directions.rs), les [identifiants P1](console/test_packneo.py) et les [tables d’effets](port/ir68_audio/test_audio.py). Les tests Rust s’exécutent sur le processeur du SER5. Cette campagne ne couvre ni les essais Geolith des jeux, ni le banc C de rafales Z80, ni les suites différentielles de rendu 3D, ni une console physique.

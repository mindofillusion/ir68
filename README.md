# IR68 · Rust → Motorola 68000 pour Neo Geo

IR68 compile du Rust `no_std` et de l’IR LLVM pour le Motorola 68000 de la Neo Geo. Le dépôt réunit un compilateur de routines isolées et une chaîne de compilation pour les moteurs de jeu.

**Développement avec l’IA Codex, l’agent de programmation d’OpenAI.** Sous la direction de [mindofillusion](https://github.com/mindofillusion), Codex a développé le compilateur IR68 et les bibliothèques Rust pour Neo Geo. L’intégration du moteur sur grille R28 a été réalisée avec Codex basé sur GPT‑6.

## Choisir un point de départ

[Installer la chaîne Neo Geo sans kit privé sur Debian 13 amd64](neogeo/DEBIAN.md)

[Validation de la chaîne Neo Geo sur le SER5](neogeo/VALIDATION-SER5.md) · 952 tests réussis depuis un clone propre du dépôt public le 31 décembre 2026.

| Objectif | Point d’entrée | Environnement validé |
| --- | --- | --- |
| Compiler une fonction et vérifier son budget de cycles | [IR68 23](ir23c.py) et [exemples LLVM](examples/ports.ll) | Python 3.14 et llvmlite 0.50.0 |
| Compiler une scène, lier des objets MC68000 ou utiliser les 14 bibliothèques Rust | [Chaîne Neo Geo](neogeo/README.md) et [pilote du compilateur](neogeo/port/ir68_codegen/compiler.py) | Linux x86_64, Rust 1.85.1, LLVM 19 et llvmlite 0.44.0 |

Utiliser deux environnements Python distincts. Les commandes ci-dessous concernent IR68 23 à la racine du dépôt. Pour la chaîne intégrée, commencer dans [`neogeo/`](neogeo/).

Le [guide des lectures volatiles et des outils Neo Geo](neogeo/NEOGEO-LECTURES.md) présente la correction MC68000 pour LLVM 19, la lecture de cartes mémoire, les champs de directions sans allocation, les identifiants de cartouche et les tables de bruitages ADPCM-A.

## Applications sur Neo Geo

- [Pixel Dungeon M200](https://github.com/mindofillusion/pixel-dungeon-neogeo/releases/tag/M200) propose 26 étages sur AES et MVS. La [revue du portage](https://github.com/mindofillusion/pixel-dungeon-neogeo/blob/M200/Revue-IR68.md) explique l’origine des nouveaux outils et les essais sur SER5.

- [DOOM sur Neo Geo](https://github.com/mindofillusion/ir68-doom-neogeo) utilise IR68 pour le portage de Hangar (E1M1).
- [Wolf3D-NeoGeo](https://github.com/mindofillusion/Wolf3D-NeoGeo) propose les dix cartes de l’épisode shareware de Wolfenstein 3D sur Neo Geo MVS. La [version P44](https://github.com/mindofillusion/Wolf3D-NeoGeo/releases/tag/p44) contient la ROM, le kit d’importation et les [mesures de cadence](https://github.com/mindofillusion/Wolf3D-NeoGeo/blob/p44/docs/Validation.md). Le [bilan de reconstruction R28](neogeo/port/ir68_codegen/grille68.md#validation-de-la-reconstruction-sur-ser5) documente la validation du compilateur.

## IR68 23 · Compilation de routines

IR68 est un compilateur spécialisé pour des routines de jeu sur Neo Geo. Il prend du Rust `no_std` ou un module LLVM m68k, reconnaît des calculs et des boucles bornées, puis produit de l’assembleur Motorola, un contrat de registres et, pour les formes prises en charge, des bornes de temps en cycles du 68000.

**Version 23.** Le périmètre couvre des fonctions isolées. La construction d’une cartouche, l’édition de liens et l’ordonnancement vidéo du jeu restent à la charge de l’intégrateur. Aucune ROM ni aucun BIOS ne sont nécessaires pour essayer ce dépôt.

### Premier essai avec le module LLVM fourni

Depuis la racine du dépôt, utiliser un environnement Python dédié. Version testée sous Windows x64, Python 3.14 avec llvmlite 0.50.0.

```sh
python -m pip install -r requirements.txt
python ir23c.py examples/ports.ll --asm-only --profile auto --budget budgets.json
python budget23.py
python -m unittest -v
```

Ouvrir `build/export23/routines.inc` et `build/export23/abi.json`. Le premier regroupe les fonctions avec des étiquettes distinctes. Le second précise les arguments, le résultat, les registres de travail, le traitement des indicateurs et les éventuelles limites de cycles. Pour obtenir également un binaire brut par fonction, définir `VASM` sur le chemin absolu de vasm en syntaxe Motorola et retirer `--asm-only`.

### Partir du Rust

`examples/ports.rs` contient les huit fonctions de démonstration. `examples/ports.ll` est le module compilé correspondant. Le frontal Rust utilise Cargo nightly, le composant `rust-src`, la cible `m68k-unknown-none-elf` et le processeur M68000. La révision testée de rustc est `1.103.0-nightly (f80689d74)`. La commande Cargo fonctionne hors ligne. Les dépendances de `build-std=core` doivent déjà être en cache.

```sh
python ir23c.py examples/ports.rs --out build/rust --profile auto --budget budgets.json --asm-only
python ir23c.py examples/ports.ll --entry dial_art --profile speed --out build/speed --asm-only
python ir23c.py examples/ports.ll --entry dial_art --profile size --out build/size --asm-only
```

Une nouvelle version de LLVM peut produire des graphes différents. `--entry` permet de demander explicitement un ou plusieurs symboles. Une fonction demandée et non reconnue fait échouer la commande. Sans sélection, contrôler `skipped` dans le manifeste. Garder les assertions Python actives. Vérifier le code de retour avant de réutiliser un dossier de sortie.

### Choisir une limite de cycles

`budgets.json` déclare les budgets de l’exemple. Avec `--budget`, les clés du fichier choisissent les symboles. Une liste `--entry` explicite doit correspondre à ces clés. Le profil `auto` essaie la forme compacte puis la forme rapide. L’export échoue si le plafond reste dépassé ou si le coût de la fonction ne peut pas être borné.

| Fonction | Convention de l’exemple | Coût mesuré en cycles |
| --- | --- | ---: |
| `dial_art` en profil compact | D0.W → D0.W | 82 |
| `dial_art` en profil rapide | D0.W → D0.W | 48 |
| `dial_y` | D0.W → D0.W | 60 |
| Fenêtres de balayage | D0.W → 0 ou 1 dans D0.W | 56 à 58 |
| `visible` | 18 enregistrements, rappel en A2 | 556 à 1 096 + rappels |

Les coûts incluent le retour RTS, avec `--flags word` pour les scalaires. Ils supposent un 68000 sans attente de bus ni interruption. La sélection des instructions tient compte des coûts de multiplication par constante. La durée réelle d’une routine intégrée doit être vérifiée dans son contexte vidéo.

Pour `visible`, A0 pointe vers un tableau de rivaux aligné sur deux octets. D5.W contient l’origine, D4.W la portée. Le rappel reçoit la distance dans D0.W, l’abscisse dans D1.W et la tuile dans D2.W. Il préserve A0, A2, D4, D5 et le tableau. La soustraction de distance s’effectue modulo 65 536.

Le budget maximal de `visible` vaut 556 + 18 × (30 + coût maximal d’un rappel). La valeur de démonstration de 40 cycles correspond à trois écritures de mots par post-incrément et un RTS, soit 1 816 cycles au total dans le pire cas. Remplacer la valeur du rappel par une borne adaptée avant toute intégration.

### Contrats et tests

Les sept ports scalaires préservent X, fixent N et Z selon le mot de résultat et effacent V et C en mode `word`. Le mode `native` garde les indicateurs de la dernière instruction arithmétique ou logique. Le parcours avec rappel a son propre contrat. Lire `abi.json` avant d’appeler le code depuis une autre routine. Les registres choisis par IR68 diffèrent de l’ABI C produite par Rust.

`budget23.py` vérifie les huit plafonds et seize cas de refus. Les tests unitaires couvrent la reconnaissance des formes, les bornes, les mutations rejetées et les contrats de sortie. Ils utilisent uniquement le module LLVM fourni et Python. Les chiffres ci-dessus proviennent de contrôles séparés sur Musashi. Le dépôt ne contient pas l’émulateur ni l’assembleur tiers.

## Licence

Le compilateur, les bibliothèques, les outils et la documentation développés pour IR68 sont distribués sous [licence MIT](LICENSE). Les dépendances et outils tiers conservent leurs licences respectives.

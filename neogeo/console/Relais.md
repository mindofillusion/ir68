# Tables ROM et relais de branchement MC68000

## Choisir une représentation

Pour un groupe d'éléments déplacés ensemble, conserver la base de la banque et un déplacement signé par élément. Quatre entrées occupent alors huit octets, plus la base si elle doit être stockée. Une table de quatre adresses longues occupe seize octets. Employer une adresse longue si une cible sort de la fenêtre relative.

Les modules [ir68_3d::rom24](../port/ir68_3d/rom24.rs) et [ir68_2d::rom24](../port/ir68_2d/src/lib.rs) exposent les mêmes types, utilisables sans tas dans une bibliothèque no_std.

```rust
use ir68_2d::rom24::{Address, Table};

let bank = Address::new(0x20_000).unwrap();
let tile = Address::new(0x20_180).unwrap();
let table = Table::encode(bank, [tile, bank]).unwrap();
let moved = Address::new(0x30_000).unwrap();
assert_eq!(table.get(moved, 0).unwrap().raw(), 0x30_180);
```

- `Address::new` vérifie les 24 bits. La présence d'une ROM, la sélection de banque et l'alignement des accès relèvent du jeu.
- `absolute_word` accepte les deux fenêtres joignables par extension signée sur le bus, de 0 à 0x7FFF et de 0xFF8000 à 0xFFFFFF. Le mot 0x8000 désigne 0xFF8000. Il ne permet pas de viser 0x008000.
- `Table::encode` renvoie l'index de la première cible hors de l'intervalle de −32 768 à +32 767 octets. `get` renvoie None en cas d'index invalide ou de sortie du bus. Les calculs refusent le bouclage à zéro.
- Pour charger des données externes, décoder chaque mot avec `i16::from_be_bytes`, puis appeler `Table::from_words`. Pour exporter, parcourir `words()` et employer `to_be_bytes()`. La base est celle du format de données, sans ajout automatique de deux octets.

## Vérifier la liaison depuis le compilateur

Avec l'environnement du dépôt chargé, ajouter `--check-link` avant `--out` dans la commande de compilation d'un objet complet. Exemple après construction des six bibliothèques de la scène par `tools/compile_scene.sh`, depuis la racine de la copie Linux avec le kit disponible.

```bash
source ./env.sh
source port/build.sh
python3 -B port/ir68_codegen/compiler.py --check-link --out build/tiles.o -- \
    rustc "${common[@]:2}" -L "dependency=$PWD/build/scene" \
    --extern "ir68_2d=$PWD/build/scene/libir68_2d.rlib" \
    port/ir68_2d/examples/rom24.rs
```

Le pilote appelle [elf68.link](elf68.py) après optimisation. Il faut les entrées `ir68_init` et `ir68_frame` et tous les symboles requis par la console. Laisser cette option désactivée pour une bibliothèque partielle. L'objet reste relogeable. En cas de succès, `build/tiles.link.json` contient les sections, la taille liée, les symboles, les empreintes SHA-256 de l'objet et de l'image liée avant empaquetage. Ne retenir que la carte d'une commande réussie dont l'empreinte correspond à l'objet. Le chemin standard de `packneo.py` utilise le même éditeur de liens.

## Déclarer une branche inter-section

Le producteur d'un objet ELF32 m68k peut déclarer une instruction par une étiquette unique de préfixe `__ir68_branch_` à l'adresse de l'opcode. Conserver ce symbole jusqu'à la liaison. Exemple GNU as, options `-m68000 --pcrel`.

```asm
.section .text.head,"ax"
.global ir68_init,ir68_frame
ir68_init:
__ir68_branch_call:
    bsr.w target
ir68_frame:
    rts
.section .rodata.gap,"a"
    .space 40000
.section .text.tail,"ax"
target:
    rts
```

Une relocalisation PC8 ou PC16 doit subsister sur le déplacement. Le marqueur est réservé aux branches BRA, BSR, Bcc, ainsi qu'aux DBcc sur mot. Un branchement interne déjà résolu par l'assembleur ne doit pas être marqué. Le pilote ne crée pas ces symboles pour les instructions ordinaires de rustc. Une simple valeur relative dans une table peut ressembler à un opcode, d'où cette déclaration explicite.

Le second préfixe `__ir68_absw_` s'applique **au mot d'adresse** portant une relocalisation R_68K_16. Il impose la représentabilité par extension signée. Une donnée R_68K_16 non marquée conserve le domaine historique, y compris les motifs non signés jusqu'à 65535. Une adresse trop grande doit être réémise en mode long par son producteur. Agrandir un opérande arbitraire après assemblage fausserait les positions internes.

### Placement et diagnostic

1. Placer les sections, résoudre les symboles et tenir compte des addendes ELF. Pour PC8, la position du champ est un octet avant le PC du processeur. Un déplacement court nul est réservé à la forme sur mot.
2. En cas de dépassement marqué, ajouter à la fin de la section un JMP absolu long de six octets. Partager le relais pour une même section cible et un même décalage. Un BRA.W de quatre octets saute la réserve lors d'une exécution séquentielle. BSR conserve son adresse de retour et DBcc son compteur.
3. Replacer les sections jusqu'à stabilisation, y compris les alignements. Recalculer les références et la position des données initiales de RAM. Aucune instruction existante ne change de taille. Le rapport `placement` indique les adresses, la largeur en bits, le relais éventuel, le nombre de passes et les octets réservés hors alignement.
4. Si le relais lui-même reste inaccessible, si une cible est impaire, si le marqueur est incohérent ou si la ROM déborde, la liaison échoue. Scinder une grande section ou employer un saut long explicite. Aucun relais n'est inséré au milieu d'une section. Les références entre sections doivent être relogeables.

## Essais sur SER5

Dans le dossier temporaire du SSD de SER5, sous le verrou commun et après chargement de l'environnement du dépôt, exécuter le [banc rapide](../tools/essais_ser5.py) selon le [protocole](../CONTRIBUTING.md). Les commandes suivantes s'ajoutent à ce banc. Le deuxième essai requiert Unicorn 2.1.4 et l'objet de l'exemple déjà compilé. Pour le dernier, fournir la bibliothèque hôte construite avec le même rustc.

```bash
python3 -B console/test_elf68.py -v
IR68_ROM24_OBJECT="$PWD/build/tiles.o" python3 -B console/run_rom24.py -v
rustdoc --edition=2021 --crate-name ir68_3d --test port/ir68_3d/lib.rs \
    --test-args rom24 --extern ir68_3d="$PWD/libir68_3d.rlib"
```

Le banc ELF assemble de petits programmes originaux avec GNU as. Le contrôle d'exécution vérifie les registres, le retour sur la pile, les chemins pris et non pris, et le code Rust de lecture d'une table. Il ne simule ni les périphériques Neo Geo ni le temps de rendu. Aucun jeu ou BIOS n'est nécessaire.

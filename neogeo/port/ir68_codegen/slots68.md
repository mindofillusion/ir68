# Réservations de sprites et contrôle des bibliothèques MC68000

## Préparer une page

[SlotMap](../ir68_2d/src/sprite.rs) conserve l'occupation dans 24 mots
de 16 bits. Le bit de poids faible du premier mot correspond à la colonne
zéro, réservée au pilote. Les objets peuvent réserver les colonnes 1 à 380
incluses. `Slots::new` refuse une longueur nulle, un débordement ou une
plage en dehors de cet intervalle.

| Opération | Effet |
| --- | --- |
| `SlotMap::new()` | Carte vide de 48 octets, utilisable en constante |
| `page.conflict(slots)` | Première colonne commune ou `None`, sans écriture |
| `page.reserve(slots)` | Réserve la plage entière ou renvoie `Err(colonne)` |
| `page.clear()` | Libère la carte sans écrire dans les ports vidéo |

Un exemple complet figure dans la documentation de `SlotMap`. Si les
colonnes 16 à 18 sont déjà prises, une demande pour 14 à 17 signale 16.
Les colonnes 14 et 15 restent disponibles pour une nouvelle tentative.
Le parcours traite séparément le premier mot, les mots intermédiaires et
le dernier mot. Aucun décalage d'un mot ne dépasse quinze positions.

[Frame](../ir68_2d/src/frame.rs) utilise la même carte pour les deux
modes de préparation. Un conflit produit toujours `Error::Overlap` et
la page est abandonnée. La carte ne remplace ni le contrôle du nombre
de colonnes par ligne ni le contrôle du temps de transfert.

## Pourquoi contrôler les rlib

Le pilote reçoit une scène qui fait appel à du code déjà compilé dans
les bibliothèques Rust. Sur la base `78a72ca`, la méthode de réservation
de la rlib 2D pouvait signaler un succès sans réserver les colonnes 1 à 16.
Un MOVE effaçait la retenue entre la soustraction et BCS. Un MOVEM.L sur
la pile recouvrait aussi la sauvegarde de D2. Enfin, la recherche d'un
conflit dans les colonnes 3 à 7 avec la colonne 4 occupée dépassait la
limite de 3 000 instructions du banc.

Dans la préparation d'une colonne SCB1, une autre comparaison suivie de
MOVE et BCS faisait copier seize tuiles pour une colonne plus courte.
La destination est désormais limitée à la longueur utile avant la création
du couple d'itérateurs. Le banc contrôle les octets lus et écrits ainsi
que la longueur et le pointeur renvoyés.

Le pilote accepte l'option répétable `--audit-rlib FICHIER` avant le
séparateur de rustc. Elle produit un fichier `.rlib.json` à côté de
l'objet. Sans cette option, la compilation ne lance ni ar ni objdump
pour ce diagnostic. [audit68.py](audit68.py) permet aussi d'examiner
directement les bibliothèques sans recompiler une scène.

Chaque entrée du rapport contient le nom de la bibliothèque, le nombre de
membres objets, le nombre de symboles désassemblés et une liste `findings`.
Les positions sont en octets dans la section, en décimal. Les champs
`member` et `symbol` identifient le corps à examiner.

| `kind` | Lecture |
| --- | --- |
| `constant_branch` | Après MOVE, C et V valent zéro. La branche dépend de l'un de ces deux bits. |
| `flags_replaced` | Un MOVE remplace les indicateurs après SUB, CMP ou BTST et avant une branche conditionnelle. |
| `movem_overlap` | Deux écritures MOVEM.L sur la pile débutent à deux octets d'écart. |

Ce sont des points de revue. Un test du résultat de MOVE peut être voulu,
deux sauvegardes peuvent avoir des durées de vie distinctes et un saut
indirect peut rejoindre la séquence. Le diagnostic utilise la syntaxe du
désassembleur GNU m68k. Il coupe le suivi aux cibles locales de branchement
reconnues, ignore les métadonnées Rust et refuse les objets d'une autre
architecture. Il ne prouve pas l'absence de défaut et ne réécrit aucun objet.
Un diagnostic présent n'interrompt pas la compilation. L'impossibilité de
lancer l'analyse demandée est une erreur.

## Mesures et portée

Les cinq signalements de la réservation initiale et de la copie de tuiles
ont disparu des fonctions concernées. D'autres signalements existent dans
les deux bibliothèques. Ils demandent un essai ciblé avant toute correction.

La nouvelle API sécurise le refus par une vérification avant toute écriture.
Sur le kit du banc, ses cinq fonctions occupent ensemble 806 octets, contre
264 octets pour l'ancienne fonction privée de réservation seule. La copie
d'une colonne passe de 152 à 138 octets. Ces tailles des sections avant
liaison ne tiennent pas compte des appelants ni des routines partagées.

Le [banc machine](run_slots68.py) exécute le code de la rlib et les deux
versions de `Canvas::claim` de la scène. Les appels couvrent toutes les
72 390 plages, trois états par plage et les 65 536 motifs d'un mot.
Le banc lie les routines nécessaires des deux rlib. Il simule le contrat
de `memcpy` pour la copie de quatre octets et laisse les chemins de panique
hors mémoire. Le contrat des retours Rust et les champs de la scène sont
spécifiques au kit 1.85.1. Les 3 800 appels de la scène contrôlent le
premier conflit, le compteur de réservations, l'état de la page après refus
et les registres préservés. Ces essais ne mesurent pas la cadence vidéo.

## Reproduction sur SER5

Dans une copie temporaire sur le SSD de ser5-infra, avec le verrou commun
déjà détenu, les dépendances de l'atelier, rustc 1.85.1, llvmlite 0.44 et
Unicorn 2.1.4. Garder les assertions Python actives. Les outils GNU
`m68k-linux-gnu-ar` et `m68k-linux-gnu-objdump` sont sélectionnables via
`IR68_AR` et `IR68_OBJDUMP`.

```bash
set -e
source ./env.sh
source port/build.sh
python3 -B -m unittest -v test_audit68
out="$PWD/build/slots"
mkdir -p "$out"
cg=port/ir68_codegen
args=("${common[@]:2}" -L "dependency=$out")
for name in ir68_3d ir68_portal pad68 audio68 ir68_fps ir68_2d; do
    src="port/$name/lib.rs"
    if [[ ! -f "$src" ]]; then src="port/$name/src/lib.rs"; fi
    rustc "${args[@]}" --crate-name "$name" "$src" -o "$out/lib$name.rlib"
    args+=(--extern "$name=$out/lib$name.rlib")
done
python3 -B "$cg/compiler.py" --audit-rlib "$out/libir68_2d.rlib" \
    --audit-rlib "$out/libir68_3d.rlib" --out "$out/scene26.o" \
    -- rustc "${args[@]}" --crate-name scene26 port/ir68_2d/examples/scene.rs
python3 -B "$cg/run_slots68.py" "$out/libir68_2d.rlib" "$out/scene26.o"
python3 -B "$cg/audit68.py" --out "$out/relecture.json" "$out/libir68_2d.rlib"
```

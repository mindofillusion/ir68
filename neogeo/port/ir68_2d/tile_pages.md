# Partage de tuiles et transferts SCB1

La fonction [tile_pages::pack](src/tile_pages.rs) intervient pendant la construction de la cartouche. Elle partage des blocs strictement identiques dans une page graphique. La taille d’un bloc se choisit selon la façon dont le pilote écrit les numéros de tuiles en VRAM.

| Unité | Intérêt | Coût en ROM programme |
| --- | --- | --- |
| Tuile | Partager les portions communes de motifs différents | Deux octets par tuile source |
| Colonne | Conserver une progression linéaire à l’intérieur de la colonne | Deux octets par colonne |
| Panorama | Partager un plan entier sans changer son défilement | Deux octets par panorama |

~~~rust
use ir68_2d::assets::tile_pages::{pack, TILE, PAGE};

let mut source = [0u8; 3 * TILE];
source[TILE] = 1;
let dict = pack(&source, 1, PAGE + 10).unwrap();
assert_eq!(dict.planes.len(), 2 * TILE);
assert_eq!(dict.words, [0, 10, 0, 11, 0, 10]);
assert_eq!(dict.attribute, 0x10);
~~~

Le premier argument contient les plans C en ordre de lecture, à raison de 128 octets par tuile. Le second donne la longueur d’un bloc en tuiles. Le troisième est le numéro absolu de la première tuile physique après les autres passes de placement. La recherche compare tous les octets et conserve la première occurrence. Le résultat est déterministe même si la table de hachage change de graine.

Inscrire `planes` à l’adresse choisie, placer `words` sur une adresse paire dans P et combiner `attribute` avec la palette et les indicateurs SCB1. Chaque mot grand-boutiste donne les 16 bits bas du numéro physique de début de bloc. Tous les blocs partagent les mêmes bits hauts. Le générateur refuse les tailles incorrectes, les pages hors plage et les dépassements de page. Respecter en plus la capacité de la carte choisie. En cas de dépassement, séparer les groupes ou les déplacer, puis reconstruire la table.

## Émission sur 68000

Le [générateur tile_stream68](../ir68_codegen/tile_stream68.py) fournit les corps de routines au format GNU. Le projet qui les emploie vérifie la convention de registres et la correspondance avec son code Rust. L’incrément VRAM doit valoir 1.

~~~python
from tile_stream68 import emit, emit_runs

table = emit(3, "surface", columns=21)
linear = emit(5, "sky", pitch=7)
visible = emit_runs(0x8200, [(0, 1), (21, 22), (63, 31)])
~~~

- En lecture indexée, A0 pointe vers les mots successifs, D1 contient l’adresse VRAM et D0 l’attribut. Avec un attribut constant fourni à `emit`, D0 contient l’adresse.
- En lecture linéaire, D0 contient la première tuile, D1 l’attribut, A0 l’adresse et A1 la largeur. Le pas est mesuré entre les premiers numéros de deux colonnes. Pour deux lignes, `palette_step=(début, fin_exclue, delta)` change la palette de la seconde ligne dans la plage demandée.
- Pour les plages disjointes, A0 désigne la table des mots source et D0 le décalage initial de la destination. Les couples donnent le début et la longueur en mots. Les intervalles omis restent intacts.

Chaque étiquette doit être unique. Les émissions préservent D2 à D7 et A2 à A6. Les modes d’adressage tiennent compte des [délais d’accès à la VRAM](https://wiki.neogeodev.org/index.php/VRAM#Access_timing). Éviter de raccourcir les écritures successives en substituant un adressage indirect simple au déplacement de deux octets.

## Vérification

Les tests Rust du module couvrent les doublons, les tailles invalides et le dernier bloc d’une page. Depuis le répertoire `ir68_codegen`, lancer `python3 -B -m unittest test_tile_stream68` pour les variantes d’émission. Vérifier ensuite sur le projet les plans reconstruits, les attributs SCB1 et la cadence. Les numéros physiques de tuiles peuvent différer entre deux compilations équivalentes.

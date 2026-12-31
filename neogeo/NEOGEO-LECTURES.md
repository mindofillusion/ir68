# Lectures volatiles, cartes, chemins et cartouches Neo Geo

[Chaîne Neo Geo](README.md) · [Banc de validation](README.md#validation) · [Audio](port/ir68_audio/README.md)

Les chemins ci-dessous partent de `neogeo/`. Ces changements concernent la chaîne intégrée. Le compilateur de routines isolées IR68 23 à la racine conserve ses options et ses dépendances.

## Compilateur MC68000

Le profil `--word-guards` couvre aussi une [lecture volatile avant BTST à indice variable](BTST-SER5.md). Le rapport décrit le cas Rust minimal, les limites de la détection et les essais AES et MVS.

Avec le profil LLVM 19 et `--word-guards`, la passe [word_shift](port/ir68_codegen/width68.py) reconnaît une lecture volatile absolue i16 suivie de son extension à 32 bits puis d'un décalage gauche de 16. Le code machine d'origine pouvait lire deux mots. Sur 68000, le décalage conservait alors le mot voisin.

```rust
#[no_mangle]
pub unsafe extern "C" fn double() -> u32 {
    let a = core::ptr::read_volatile(0x100220 as *const u16);
    let b = core::ptr::read_volatile(0x100220 as *const u16);
    ((b as u32) << 16) | (a as u32)
}
```

Compiler cette sonde dans une bibliothèque no_std pour la cible du kit. Ne jamais exécuter ces accès physiques sur l'hôte. Dans l'objet vérifié sur SER5, le second accès absolu devient `3039 0010 0220` (MOVE.W) au lieu de `2039 0010 0220` (MOVE.L). La première lecture reste indépendante. Deux valeurs différentes peuvent donc être observées. Le décalage élimine la moitié haute du registre de destination.

Le filtre conserve son motif assembleur strict, avec des registres distincts pour le compte et la destination. L'extension aux lectures répétées exige que toutes les lectures de la fonction soient des lectures volatiles i16 de cette adresse et exclut l'assembleur intégré. Lorsque le motif IR et le motif machine correspondent mais que les largeurs ou les autres lectures laissent un doute, le compilateur affiche la fonction, l'adresse et le motif du refus. Examiner ces avertissements dans le journal. Le filtre ne détecte pas tous les accès indirects ou réordonnés. L'option reste explicite. Les sites corrigés figurent dans `word_guards` du rapport CCR.

## Lecture d'une carte

[ir68_2d::card](port/ir68_2d/src/card.rs) travaille sur une image linéaire stable de 2 048 octets. L'appelant extrait les octets utiles du bus si nécessaire. Pour un fichier de treize blocs, préparer un tampon de 832 octets et appeler la fonction suivante.

```rust
let [hi, lo] = game_id.to_be_bytes(); // game_id de type u16
ir68_2d::card::extract(image, [0, hi, lo], scratch)?;
```

La recherche distingue le sous-fichier et l'identifiant 16 bits. Les deux tables et leurs sommes sont contrôlées. La fonction suit toutes les chaînes actives et rejette les boucles, blocs partagés, réservés ou hors limites. Une clé cible dupliquée ou une longueur différente produit une erreur. Rien n'est copié avant la fin des contrôles. Vérifier ensuite le format et l'intégrité propres au jeu dans scratch avant de valider la reprise. Le service ne pilote pas le BIOS, ne formate rien et n'écrit pas sur la carte.

## Champ de directions

[ir68_2d::directions](port/ir68_2d/src/directions.rs) effectue un parcours en largeur à quatre voisins de coût uniforme. L'appelant fournit des tranches réutilisables. Pour une carte 32 × 32, réserver 1 024 octets de directions et 2 048 octets de file, de préférence hors pile du 68000.

```rust
let reached = ir68_2d::directions::field(32, goal, out, queue, |i| floor[i] != WALL);
```

La longueur de out détermine le nombre de cases, au plus 65 536. La file contient au minimum autant de u16. Le but doit être franchissable. Une entrée invalide donne None et préserve la sortie. Sinon, Some contient le nombre de cases atteintes, but compris. Une case indique le prochain pas vers le but. Les valeurs 1, 2, 4 et 8 indiquent respectivement haut, bas, gauche et droite. Zéro désigne le but ou une case inaccessible. Les égalités suivent l'ordre de visite haut, bas, gauche, droite. Garder la grille stable pendant l'appel.

## Cartouche et effets

[packneo.py](console/packneo.py) lit le mot big-endian à $108 dans le P1 logique, avant permutation, et écrit sa valeur en petit-boutiste dans le champ 32 bits à l'offset 40 du conteneur. Le gabarit historique conserve $0729. Pour un autre jeu, renseigner l'identifiant dans son en-tête P1. Une vérification facultative est disponible avec `python3 console/packneo.py "MON JEU" --expect-id 0x1234` depuis la copie de construction où console est présent, ou `main(title="MON JEU", expected_id=0x1234)`. Une divergence interrompt l'emballage.

`from ir68_audio import effect_bank` expose la préparation ADPCM-A. Fournir le pilote M1 avec sa table réservée et une suite de blocs déjà encodés par encode_pcm. Le couple retourné contient M1 et le début de V1. La fonction conserve les octets de M1 hors table et complète M1 à au moins $800 octets. Elle réserve 29 paires de mots à $740, initialise les entrées inutilisées à zéro et rejette une trentième commande, un bloc vide ou mal aligné et tout dépassement de $80000 octets dans V1. Les adresses de fin sont inclusives en unités de 256 octets. Le jeu doit limiter ses commandes aux entrées effectivement définies.

## Validation du 30 décembre 2026

Le [nouveau passage du 31 décembre sur le SER5](VALIDATION-SER5.md) a reproduit les 952 succès depuis un clone propre du dépôt public.

Ces résultats portent sur les essais de développement avec [Pixel Dungeon M200](https://github.com/mindofillusion/pixel-dungeon-neogeo/releases/tag/M200). Le dépôt public intègre également la [file Z80 à 31 places](port/ir68_audio/README.md#rafales-de-bruitages-sur-z80), validée séparément. La file détermine combien de commandes peuvent attendre. La table de 29 effets détermine les sons sélectionnables.

Sur le SSD du SER5 sous verrou partagé, le [banc rapide](tools/essais_ser5.py) a réussi 746 tests Rust répartis sur 60 exécutables et 206 tests Python. Compilation sur PC avec les scripts du dépôt. Le banc a utilisé Python 3.13, llvmlite 0.44, LLVM 19, vasm et les outils GNU m68k. Les premières exécutions ont révélé l'absence des assembleurs et de libsframe sur le banc temporaire. Après ajout local de ces dépendances, les suites complètes sont passées.

- Le contrôle de grille a confronté les 512 configurations de murs d'un carré 3 × 3 à une référence par relaxation pour chaque but ouvert, ainsi que des bords, des entrées invalides et une grille ouverte de 1 024 cases.
- Un exécutable Rust hôte a extrait les parties de 306 images temporaires de carte, avec égalité des octets face au lecteur Python de référence. Ces images comprennent plusieurs sauvegardes des mêmes parcours. Les tests de rejet utilisent des données synthétiques.
- Les 29 extraits déjà encodés du projet pilote ont redonné les octets M1 et V1 de référence. Les trois variantes de cartouche ont été réassemblées en réutilisant les ressources préparées, avec la vérification d'identifiant activée et sans correction manuelle du conteneur. Les trois fichiers obtenus sur PC sont identiques sur SER5 aux fichiers qualifiés sous Geolith.
- Les contrôles des objets sont statiques. Les modules Rust ont été compilés pour le 68000 et testés sur le processeur hôte du SER5. Le jeu qualifié conserve ses routines de carte et de parcours. Aucun test de lecteur physique ou de coupure de courant. Les bancs différentiels de rendu 3D et les mesures de cadence n'ont pas été relancés pour ces changements.

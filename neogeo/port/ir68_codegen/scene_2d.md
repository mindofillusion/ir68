# Protection des scènes 2D sur 68000

## Sauvegardes de registres sur la pile

LLVM peut émettre deux `MOVEM.L` à seulement deux octets d’écart. Chaque
sauvegarde occupe quatre octets. La passe [spills](flags68.py) sépare les
emplacements qui se recouvrent et ajuste les accès aux arguments sur la pile.

Certaines cases servent d’abord à stocker un octet temporaire. Si le voisin
situé deux octets plus loin doit déjà être déplacé pour une autre raison,
IR68 vérifie si la case réutilisée peut rester sur place. Il contrôle les
quatre octets, y compris les transferts de plusieurs registres. Quand une
adresse est empruntée, qu’un accès est indexé ou que la preuve est
incomplète, il conserve la séparation initiale. Deux cases réutilisées ne
peuvent pas compter chacune sur le départ de l’autre.

Dans la fonction de rendu de Lotus 0.8.21, ce contrôle évite de déplacer
l’emplacement 74 après le déplacement de son voisin 76. La fonction
réserve 224 octets de pile au lieu de 228. La règle est indépendante
des noms de fonctions, des adresses et du projet. Les
[tests](test_scene_2d.py) utilisent une pile miniature et vérifient aussi
les cas où les deux déplacements restent nécessaires.

## Sélection du profil

Le point d’entrée compiler.py produit en une compilation le fichier LLVM, l’assembleur et l’objet brut. La compilation de développement par rustc seul reste utile pour lire les boucles. Elle ne passe pas par les protections d’IR68.

La présence de la bibliothèque Rust ir68_2d est repérée dans les arguments --crate-name et --extern ou dans les noms LLVM conservés par rustc 1.85.1. Une dépendance 3D n’est plus requise pour activer le contrôle des sauvegardes et du registre d’état sur une scène 2D. Pour une invocation directe de optimize avec noms effacés ou renommés, passer uses_2d=True et fournir le .s frère du .ll. Les chemins seuls ne sélectionnent pas ce profil.

La détection des indices de pile perdus reste commune à tous les modules accompagnés de leur assembleur. Les passes suivantes conservent leur ordre. Les sélections multipliées, les retours de structures et les indices booléens sont traités avant les conflits de sauvegardes MOVEM.L. La protection des indicateurs de comparaison intervient ensuite. Le contrôle CCR et la préparation pour l’assembleur partent du même texte. Le réassemblage garde ses adaptations propres aux relocations et à la syntaxe de l’assembleur. L’entrée historique assemble_3d reste disponible. Ne jamais repasser un texte déjà traité par protect, notamment pour le BTST dynamique.

Le rapport .ccr.json d’une scène reconnue expose scene_2d, checked, stack_offsets et ccr_branches. Si une invocation directe omet l’assembleur, checked vaut false. Les décalages de pile portent sur des fonctions distinctes et peuvent se répéter. Leur somme ne représente pas une hauteur de pile. Les rapports décrivent les passes appliquées au module. Ils ne constituent pas une preuve d’exactitude de l’objet lié.

Sur SER5, commencer par le banc des sorties figées, puis soumettre au compilateur complet un module ne dépendant que de ir68_2d, son équivalent avec ir68_3d, et un module témoin sans dépendance graphique. Contrôler les rapports, les relocalisations puis les écritures VRAM en émulation. Examiner les extrémités X et le passage de la ligne physique 31 à 0. Mesurer la pile avec les interruptions et les appels imbriqués. Aucun seuil de cadence garanti par ces changements.

## Spécialiser une scène dans le projet

Le [générateur de Lotus 0.8.24](https://github.com/mindofillusion/lotus-esprit-neogeo/blob/v0.8.24/neo/codegen/race68.py) montre comment accélérer deux boucles après la compilation Rust. Les structures et les constantes propres au jeu restent dans son dépôt. Le profil commun conserve ainsi les mêmes conventions pour les autres projets.

- Pour le déplacement des concurrents, le programme réutilise les adresses des deux voitures voisines et consulte une table de projection latérale. La formule générale prend le relais au-delà des limites de cette table.
- Pour le dessin, un tri stable par insertion conserve l’ordre relatif des voitures à profondeur égale. Le tri intervient sur la liste de rendu et laisse les positions de simulation intactes.

### Contrôler une spécialisation

1. Conserver la fonction Rust et l’objet brut. Vérifier l’empreinte de la fonction compilée après normalisation des seuls noms d’étiquettes locales. En cas d’écart, utiliser le code générique de cette fonction.
2. Résoudre les symboles depuis la compilation courante. Vérifier les accès mémoire, les registres et les indicateurs du 68000 avant de remplacer l’objet.
3. Construire deux copies du même projet avec le même kit. Dans Lotus, la variable `IR68_GENERIC=1` désactive les spécialisations locales. Ce commutateur appartient au projet.
4. Rejouer les mêmes commandes avec les deux ROM. Vérifier à chaque rafraîchissement l’état, la mémoire vidéo et les palettes. Mesurer séparément le coût total et le pire cas.

Le [protocole complet et les résultats](https://github.com/mindofillusion/lotus-esprit-neogeo/blob/v0.8.24/neo/validation-0824.md) couvrent les 33 circuits en solo et en duo. Les mesures comparent l’ensemble des spécialisations locales de cette version, y compris les transferts de tuiles. Pour isoler une seule optimisation, conserver toutes les autres identiques dans les deux compilations.

## Lotus 0.8.29 et le rendu sur deux pages

Les [règles de préservation des indicateurs](Branches68.md) fournissent un filtre facultatif pour les séquences du MC68000 produites par LLVM 19. Le [générateur de Lotus](https://github.com/mindofillusion/lotus-esprit-neogeo/blob/v0.8.29/neo/codegen/race68.py) conserve une copie du filtre dans le projet pour pouvoir reconstruire la cartouche avec les kits précédents.

Les spécialisations de la file des concurrents, du classement et des contacts restent liées aux structures de Lotus. Sur les [66 courses rapides](https://github.com/mindofillusion/lotus-esprit-neogeo/blob/v0.8.29/mesures/0829/specialisation.csv), l’ensemble des spécialisations locales réduit le total des cycles de 20,99 % par rapport à la compilation générique de cette version. Le pic passe de 257 560 à 190 158 cycles. Ces chiffres mesurent le jeu complet sous Musashi.

Pour contrôler le rendu, vérifier aussi les limites de chaque vue. Lotus réserve 94 colonnes par pilote, dont 20 pour le capot ou les instruments. La 0.8.29 calcule le plafond de la file de voitures dans une fonction séparée. Le [test en duo](https://github.com/mindofillusion/lotus-esprit-neogeo/blob/v0.8.29/neo/test.py) lit la position du ciel de la seconde vue dans la mémoire vidéo après les 24 premiers rafraîchissements. Ce contrôle détecte un débordement même si les trajectoires restent identiques.

## Lotus 0.8.35 et les décors en perspective

Le [transfert de colonnes à pas variable](sprites68.md) permet de lire des colonnes de hauteurs différentes dans un atlas. Le [filtre des branchements](Branches68.md) traite aussi la sauvegarde sur la pile du résultat de Scc. Les cinq angles des arbres réutilisent le [module de sélection de vues](../ir68_2d/src/impostor.rs). Le dessin, les dimensions des obstacles et les règles de collision restent dans le jeu.

Les [mesures de Lotus 0.8.35](https://github.com/mindofillusion/lotus-esprit-neogeo/blob/v0.8.35/neo/validation-0835.md) distinguent le coût du calcul sur 66 courses rapides et la cadence des 792 courses complètes. La réduction de 32,63 % du nombre de cycles sur les courses rapides inclut toutes les spécialisations du jeu.

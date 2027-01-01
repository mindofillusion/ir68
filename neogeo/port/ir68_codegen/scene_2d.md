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


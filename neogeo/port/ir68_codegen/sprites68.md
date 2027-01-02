# IR68 · Découpage obligatoire des sprites

La compilation d'un module Rust par compiler.py prend en charge sa banque de poses homonyme. Pour drive.rs, enregistrer drive.sprites avec ir68_2d::assets::SpriteBank. La banque contient les poses avant placement dans la ROM. Le pilote lit les positions et les paires SCB1 émises par le compilateur. Venturi exige également la présence de la banque avec include_bytes! dans une constante anonyme. La banque source ne se retrouve pas dans le programme 68000.

Chaque banque .sprites passe obligatoirement par sprites68.rs. Aucun argument du compilateur ne désactive le découpage. Une pose entièrement transparente conserve son numéro mais ne dessine rien. Chaque colonne restante conserve toutes les lignes entre ses deux extrémités utiles. Le compilateur recale les plans de bits au pixel quand il peut gagner au moins une tuile sans mélanger les palettes. Si les tuiles non vides d’une colonne emploient plusieurs palettes, il coupe sur les frontières de tuiles et garde les attributs de chacune. Les trous intérieurs restent présents pour éviter de multiplier les sprites. Un dictionnaire dédoublonne ensuite les tuiles, même entre palettes différentes.

La convention IRSP s’applique aux métasprites déclarés comme poses. Un module sans ressources de sprites reste compilable. Un tableau arbitraire d’octets, une carte de fond à adressage direct et les écritures de registres faites à la main ne fournissent pas la géométrie des poses. Ils ne peuvent pas être réinterprétés automatiquement. Pour migrer une ancienne planche, fournir ses dimensions, son ancre et ses palettes via SpriteBank puis utiliser les descripteurs du compilateur. Utiliser les dimensions de collision initiales.

## Format binaire

Tous les entiers sont en grand-boutiste. En-tête IRSP sur quatre octets, version u16 égale à 1 et base C-ROM u32 exprimée en tuiles. Puis, pour chaque pose, largeur et hauteur en tuiles sur deux u16, ancre en pixels sur deux i16, un octet de palette pour chaque tuile et les tuiles de 128 octets dans le même ordre. Parcours par colonne du haut vers le bas. Limites de 381 colonnes, 16 tuiles de haut et 524 288 tuiles dans la ROM entière. Zoom natif, sans retournement matériel et sans chaînage. Toute transformation géométrique préalable doit être appliquée aux pixels avant cette passe.

| Sortie associée à l'objet | Contenu |
|---|---|
| .sprites.idx | Un déplacement u32 en octets vers le premier descripteur de chaque pose |
| .sprites.desc | Enregistrements de 10 octets, dx et dy en i16, déplacement u32 en octets dans .scb, hauteur u16 en tuiles. Hauteur zéro en fin de pose |
| .sprites.scb | Paires numéro de tuile et attributs SCB1. Le numéro étendu utilise les bits 4 à 6 des attributs |
| .sprites.bank | Données C-ROM entrelacées à placer à la base déclarée |
| .sprites.stats | Totaux avant découpage, après découpage et après dédoublonnage |

Additionner dx et dy au point d’ancrage du jeu. Masquer les anciens emplacements en surplus lors du changement de pose. La limite de 96 sprites par ligne doit toujours être contrôlée pour l’ensemble de la scène. Les échecs de compilation sont bloquants. L’assembleur ou l’éditeur de liens ne doit jamais poursuivre sur des fichiers d’une compilation précédente.

## Colonnes linéaires à pas variable

Dans [tile_stream68.py](tile_stream68.py), `emit(4, "sky", stack_pitch=True)` transfère quatre tuiles par colonne. Le pas est fourni à l’appel. Une même routine peut donc lire une rangée de quatre tuiles dans une colonne source de sept, ou des colonnes contiguës.

La convention vérifiée dans Lotus 0.8.30 utilise D0 pour la première tuile, D1 pour l’attribut, A0 pour la destination et le mot bas de A1 pour la largeur. Le pas en tuiles se trouve au déplacement 6 de la pile à l’entrée. La routine sauvegarde D2 à D4, puis lit le pas au déplacement 18. Elle soustrait une fois le nombre d’incréments internes. Après la dernière écriture de chaque colonne, une addition avance jusqu’à la colonne suivante. La largeur nulle quitte la routine avant la lecture du pas. Les mots de données et d’attribut restent séparés sur le bus vidéo.

Le mode à pas variable est incompatible avec un pas constant, une table, une palette par rangée ou un attribut immédiat. Le générateur refuse les combinaisons ambiguës. Il incombe à l’appelant de vérifier la convention d’appel et de conserver les tuiles sur la même page. Lotus vérifie l’empreinte de la routine 68000 compilée. Une routine différente garde son code générique.

Depuis ce répertoire, lancer `python3 -m unittest test_tile_stream68`. La comparaison des ROM générique et optimisée de Lotus vérifie ensuite les états de course, la mémoire vidéo et les palettes. En duo sur le circuit 7, le minimum observé pendant l’essai de station passe de 49 à 50 images distinctes par fenêtre glissante de 60 rafraîchissements MVS.

# Moteur sur grille et affichage MC68000

Ces interfaces s’utilisent sans allocation. Les données de niveau, l’organisation de la RAM, les entrées et les politiques de jeu restent à la charge de l’application.

## Préparer les parois sur la machine de construction

Dans [zoom5](../ir68_3d/zoom5.rs), `pair` range deux dessins indépendants de 5 × 16 pixels dans une tuile 4 bits. Avec un zoom horizontal de 4, `View::First` et `View::Second` choisissent les deux dessins via le bit 0 de SCB1. Le second dessin est fourni dans son sens de lecture. Réserver ce bit à la sélection de vue.

`centered_wall(focale, profondeur, horizon, chute)` produit les mots SCB2 et SCB3 sur l’hôte. Pour une paroi haute d’une case Q8, la demi-hauteur vaut `arrondi(128 × focale / profondeur)`, bornée à 1…255. Utiliser la profondeur perpendiculaire. Les valeurs de chute admises vont de −128 à 128, positives vers le sol. La fonction renvoie `None` si la focale ou la profondeur est nulle ou si la chute sort de cet intervalle.

```rust
use ir68_3d::zoom5::{centered_row, centered_wall};
assert_eq!(centered_wall(219, 135, 100, 0), Some((0x04cf, (412 << 7) | 32)));
assert_eq!(centered_row(511), Some(31));
assert_eq!(centered_row(0), Some(32));
assert_eq!(centered_row(255), None);
```

Écrire chaque mot en grand-boutiste avant le conditionnement de la ROM. Pour 25 phases de chute et 256 indices de profondeur, compter 25 600 octets. L’indice zéro peut dupliquer la profondeur 1. Les 512 entrées de `centered_row` servent à préparer la texture. Garder transparentes les lignes 255 et 256. Préparer la projection hors ligne laisse le choix de la paroi et de la vue au moteur pendant la partie.

## Simulation

- [Octants](../ir68_3d/octant.rs) — `facing(x, y, mul)` attend une direction non nulle en Q8. Le secteur 0 pointe vers +X, le secteur 2 vers +Y. À la limite 106/256, conserver la diagonale. Fournir un produit signé exact, sans remise à l’échelle.
- [Contacts](../ir68_fps/contact.rs) — coordonnées Q8 dans une grille de 64 × 64 cases. `slide_body` traite X puis Y et vérifie les deux extrémités du bord avant. Un déplacement supérieur à 127 par axe ou un rayon supérieur à 127 laisse la position inchangée. Limiter la somme des rayons à 127. La face sud correspond à Y négatif. `first` renvoie un indice de case ou `MISS`. Donner à la norme et aux deux composantes du tir la même unité.
- [Zones](../ir68_fps/areas.rs) — `connected` propage l’accessibilité à travers les paires de zones actives, jusqu’à stabilité. Fournir 128 octets, un compte de zones de 0 à 127 et une fonction de lecture stable pendant le calcul. La zone 0 est exclue. Seul le préfixe 0…compte est initialisé. Recalculer lors d’un changement de zone ou de l’ouverture ou fermeture d’un passage.
- [Rafales](../ir68_fps/volley.rs) — utiliser `crosses(ancien, nouveau, seuil)` sur un compteur décroissant, puis `next_shot(nouveau, période)` pour conserver le décalage. Le pas de simulation doit rester inférieur à la période pour un seul tir par mise à jour. `distance` opère en cases. `chance` donne un seuil signé qui peut être négatif.

## Interface et crédits

[FIX](../ir68_2d/src/fix.rs) adresse la zone visible par colonne. L’appelant borne X à 0…39 et Y à 0…27. `address(0, 0)` donne le mot VRAM 0x7001 et `address(39, 27)` donne 0x74fc. `phase(65530, 24, 30)` vaut vrai au retour à zéro du compteur.

[Arcade](../ir68_arcade/lib.rs) travaille en balayages modulo 65536. Échantillonner avant un tour complet. `newer` départage les séquences à moins d’un demi-tour, avec priorité au dernier emplacement en cas d’égalité. `rank` suppose les scores triés par ordre décroissant, place les ex æquo après les scores égaux et renvoie la taille si la table est pleine et le score insuffisant. `initial` utilise 0…25. `Attract` fournit les échéances du titre, de la démonstration et du classement.

## Production du code MC68000

Avec les options de [port/build.sh](../build.sh), ajouter `--word-guards` au pilote [compiler.py](compiler.py) avant `--` pour activer deux corrections du profil LLVM 19. Examiner `word_guards` dans le rapport `.ccr.json` lorsqu’il y a des correspondances.

- [width68](width68.py) reconnaît une lecture absolue volatile de 16 bits suivie d’une extension non signée puis d’un décalage de 16. Une lecture longue prendrait le mot suivant sur cette cible grand-boutiste. Laisser les autres séquences intactes, notamment si deux lectures explicites visent cette adresse.
- [logical68](logical68.py) distingue la valeur logique 1 du masque 255 produit par Scc. La correction est locale aux formes reconnues de stockage volatile ou de sélection 0/2. Elle ne constitue pas une preuve générale de la provenance des valeurs. Conserver les essais sur l’application liée.
- Lors du réassemblage, [flags68](flags68.py) remplace les extensions longues invalides sur A0…A6 par `movea.w An,An` puis `cmpa.l #0,An`. La comparaison rétablit les indicateurs de signe et de zéro, efface C et V et laisse X intact.

### Deux pages SCB3

La déclaration externe `extern "C" { fn ir68_scb3_100400_96_100800_32(); }` utilisée dans le programme demande une routine dans le fichier voisin `<nom>.scb3.s`. Inclure celui-ci une fois dans le pont assembleur. L’émission dépend de la déclaration LLVM, indépendamment de `--word-guards`. Le pilote refuse d’écraser un fichier manuel. Les anciens fichiers générés sans en-tête doivent être écartés lors de la migration.

[Le générateur](present68.py) réserve ici un sélecteur de page à 0x100400, puis 96 mots de positions à 0x100402, et 32 autres à 0x100800. Initialiser le sélecteur à zéro. Sa valeur alterne entre 0 et 96. Les deux blocs doivent être pairs, disjoints et tenir sous 0x10f300. Chaque largeur va de 1 à 127. Les deux pages de chaque groupe occupent ensemble au plus 380 entrées. Le code commence à 0x8200, masque les pages précédentes et copie les mots de position. Préparer SCB1, SCB2 et SCB4 au préalable, régler le pas VRAM à 1 et appeler pendant la fenêtre vidéo réservée au transfert. La routine utilise D0, D1, A0 et A1.

## Validation de la reconstruction sur SER5

Le banc rapide couvre 715 tests Rust et 158 tests Python du compilateur. Sur les copies des objets de rendu recompilés, l’audit de [rendu68](rendu68.md) passe respectivement de 15 et 159 signalements à zéro. Sur la scène de bibliothèque, 24 retours indirects sont restaurés sans rejet. Sur le programme du jeu, le contrôle strict ne relève aucun retour à restaurer ou à écarter. Ne pas attribuer les 24 restaurations au jeu.

La reconstruction de [Wolf3D-NeoGeo](https://github.com/mindofillusion/Wolf3D-NeoGeo) en révision R28 utilise les archives de scène recompilées, les copies 2D et 3D préparées et la bibliothèque d’arcade. Les routines Rust génériques peuvent être intégrées au code appelant. La liaison élimine les sections inutilisées. Les noyaux et le pont assembleur, l’adaptateur du jeu et les ressources privées restent nécessaires. Le démarrage et le programme MC68000 sont remplacés dans une copie de la cartouche. La table des angles et la projection régénérées sont identiques aux originales. Les réglages MVS, les niveaux, les graphismes et le son de la cartouche sont conservés.

Les chiffres de cette section concernent la R28. La [publication R31](https://github.com/mindofillusion/Wolf3D-NeoGeo/releases/tag/r31) fournit la cartouche et le kit. Les [mesures de la R31](https://github.com/mindofillusion/Wolf3D-NeoGeo/blob/r31-ir68/docs/Validation.md) couvrent aussi les couloirs et la visibilité des objets.

| Mesure | R28 de référence | Reconstruction |
| --- | ---: | ---: |
| Programme lié, octets | 37 656 | 37 624 |
| Démarrage, octets | 1 208 | 1 208 |
| Cartouche, octets | 70 651 904 | 70 651 904 |

Sous Geolith MVS instrumenté, un pilote a choisi les entrées en lisant l’état du jeu. Une deuxième partie a utilisé les commandes de la R28 de référence. Les deux parties ont traversé les cartes 1, 10, 2, 3, 4, 5, 6, 7, 8 et 9 jusqu’à la victoire. Les 67 761 pas après démarrage donnent 29 800 points, deux continuations et trois vies. Les 45 transitions et les 26 435 relevés de simulation correspondent à la référence. Les 43 captures sont identiques entre les deux parties de la reconstruction. Les compteurs d’erreur et de débordement sont restés à zéro. Lors de la première partie, la saisie des initiales et la conservation du classement après réinitialisation de la borne émulée ont également été vérifiées.

Cette campagne couvre une trajectoire avec les réglages de départ. Le test ne mesure ni les performances du matériel réel, ni la marge maximale de pile, ni la persistance après fermeture de l’émulateur. La diminution de taille du programme ne permet pas de déduire un gain de cadence.

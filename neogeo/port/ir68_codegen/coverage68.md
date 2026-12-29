# Couverture par colonne et projection sur 68000

Dans ir68_portal::coverage, cell_16 renvoie la case de 1 024 unités dans une grille de 16 × 16 centrée sur zéro. En dehors de la grille, parcourir tous les candidats. L'index de proximité doit inclure les objets des cellules voisines pouvant toucher la zone de requête et préserver leur ordre.

DepthColumns::<80>::empty() crée 80 octets nuls. Avant le rendu, appeler include(gauche, droite) pour chaque rectangle susceptible de lire le tampon de profondeur, borne droite exclue. Ajouter également les rayons de tir et les éventuels autres lecteurs. Réinitialiser ce masque à chaque image. La profondeur d'une colonne non marquée est indéfinie. Le tampon couleur reste complet. En cas de consommateur inconnu, marquer toute la largeur.

Le générateur ir68_codegen/raytree68.py 80 --stride 8 émet une routine GNU as à inclure une fois, sous une étiquette choisie par l'appelant. Le point relatif est dans d0.w et d1.w. a1 pointe sur les directions entières successives. d6.l vaut 0 (inclus) ou 1 (strict). Le code trouve dans d2.l la première colonne vérifiant dx*y - dy*x >= seuil. Il détruit d3 et les indicateurs. Avant l'appel, encadrer la transition par deux tests, garantir des directions ordonnées sur moins d'un demi-tour et des produits signés sur 32 bits. Les branches sont générées à la compilation. Chaque décision dépend des données de l'image en cours.

Dans la passe surveillée par le contrôle CCR, address68.py traite les deux formes LLVM illégales AND.L #65535,An et EXT.L An suivi directement d'une comparaison. La première forme utilise quatre octets temporaires sur la pile du 68000. La seconde étend le signe par MOVEA.W. Le journal JSON address_words indique les sites effectivement reformulés. Les autres formes sont laissées aux contrôles existants.

Les options de [profilage et de spécialisation](lekktor68.md) permettent d’instrumenter les feuilles puis de générer un arbre pondéré à profondeur bornée.

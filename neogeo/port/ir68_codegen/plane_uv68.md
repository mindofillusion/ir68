# Plans UV64 et symétrie des rayons

Le module `ir68_3d::plane_uv` s'utilise avec des textures de 64 × 64 texels. Les rayons sont en Q12, les distances en quarts d'unité. Le calcul entier arrondit vers le bas avant d'inverser V. Le choix du nombre de colonnes, des hauteurs, des banques et des seuils reste à la charge de la scène.

## Préparer les coefficients

`project` calcule le déplacement signé de référence. `direct` fournit un décalage sur des lignes de 128 octets dont chaque moitié contient les mêmes 64 texels. `Pair::pack` prend le rayon réel et son reflet quantifié. Deux corrections non signées de deux bits complètent les deux coordonnées de six bits. Si une correction ne tient pas, le résultat vaut `None`. Utiliser alors la voie directe ou le calcul entier de référence. Ne jamais saturer une correction.

`Pair::index` donne l'indice dans une texture de 4 096 octets pour une position quelconque. `Origin::new` prépare les deux composantes de cette position une fois par repère. L'assemblage en octets réserve assez de place pour additionner la coordonnée, sa correction et l'origine sans propager une retenue d'un axe à l'autre.

Le filtre hôte partage le code Rust de la bibliothèque.

```bash
rustc --edition 2021 -O port/ir68_codegen/plane_uv68.rs -o build/uv64
```

Le flux d'entrée commence par le nombre non nul de distances sur un mot, puis les distances en mots non signés. Les enregistrements suivants contiennent quatre mots signés par paire de rayons, dans l'ordre X, Y, X réfléchi, Y réfléchi. Avec `--direct`, fournir uniquement X et Y. Tous les mots sont de 16 bits, octet fort en tête. La sortie suit l'ordre rayon puis distance. Attendre la réussite du processus avant d'utiliser sa sortie. Une erreur peut survenir après une première écriture.

## Générer les lectures MC68000

Ajouter `--uv64` avant le séparateur `--` de compiler.py. Pour un objet `view.o`, l'option génère `view.uv64.inc`. Inclure ce fichier GNU as une seule fois dans le noyau de rendu.

Une compilation sans cette option retire l’inclusion générée du même nom. Le compilateur reconnaît son en-tête ou le contenu exact des anciennes macros. Un fichier manuel sans cette signature, un lien symbolique ou un répertoire est conservé. Si la génération est demandée à cet emplacement, elle échoue. Placer les adaptations manuelles dans une autre inclusion.

- `ir68_uv64_origin` prend Y dans D0.W et X dans D1.W. Permuter les deux entrées pour le reflet. D0.W contient le résultat, D1.W est modifié.
- `ir68_uv64_00` et `ir68_uv64_01` lisent la paire dans le sens direct. `ir68_uv64_10` et `ir68_uv64_11` traitent le reflet. Le dernier chiffre active la copie de profondeur.
- Charger D3.W avec 0x3f3f et D4.W avec l'origine. A3 parcourt les mots de coefficients, A1 pointe sur la texture et A0 sur les octets de destination. A5 et A2 avancent d'un octet de profondeur uniquement si cette copie est active. D1 et les conditions sont modifiés, D0 sert de temporaire pour le reflet.
- A4 pointe sur la table d'indices du sens choisi. À l'adresse relative `2 * (u + 256*v)`, écrire le mot `u + 64*v` en direct ou `(-v & 63) + 64 * (-u & 63)` en reflet. Chaque table tient dans 32 Kio. Les adresses de mots doivent être paires.

Ces opérations n'enregistrent ni teintes ni vues. Mesurer séparément le coût des lectures indirectes et du calcul direct avant de choisir quelles plages mutualiser.

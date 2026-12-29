# Rendu 2D et 3D sur le MC68000

Le profil de rendu prépare deux copies de bibliothèques pour un banc de validation. Il est **expérimental et facultatif**. Le résultat de l’audit concerne les motifs reconnus dans ces objets précis. D’autres spécialisations génériques, des appels indirects ou un changement de kit demandent de nouveaux essais.

- [Placement, grille et navettes](../ir68_2d/README.md#placer-un-corps-sur-la-grille)
- [Segments, paires de plans et couverture](../ir68_3d/README.md)

## Profil des bibliothèques consolidées

Avec les solides, les fenêtres de portail et le placement sur grille, recompiler ensemble les bibliothèques de la scène. L’objet 2D dépend aussi des autres bibliothèques. Le contrôle utilise l’empreinte complète du membre objet de chaque archive, avant correction. Les préfixes ci-dessous servent à reconnaître le profil.

| Bibliothèque | SHA-256 initial, préfixe | Symboles | Signaux avant puis après | Augmentation du code | Maximum par cadre |
| --- | --- | ---: | ---: | ---: | ---: |
| 2D | `d125d1d7f7ac` | 117 | 15 → 0 | 358 octets | 4 octets |
| 3D | `8ee4f45b1576` | 389 | 162 → 0 | 2 272 octets | 28 octets |

Le banc de rendu sur SER5 vérifie le refus d’une deuxième application. Il restaure 24 retours indirects sur la scène, sans appel écarté. Le contrôle complémentaire sur le cœur MC68000 de Geolith couvre 28 appels. Les chiffres par cadre ne donnent pas la consommation maximale de pile du jeu. Les résultats des sections historiques ci-dessous concernent les profils antérieurs.

### Campagne R31 avec les bibliothèques consolidées

L’objet 2D contient deux chemins de diagnostic provenant de `core`. Le script [metadata.sh de la R31](https://github.com/mindofillusion/Wolf3D-NeoGeo/blob/r31-ir68/metadata.sh) utilise `--remap-path-prefix` avec `IR68_ROOT` pour retrouver des chemins fixes sous `/ir68/kit/usr`, indépendamment du dossier de construction. Aucun accès à ce répertoire virtuel n’est nécessaire. Le membre objet 2D ainsi produit porte le préfixe `6b1f035099dc`. Son désassemblage avec les relocations concorde avec celui de `d125d1d7f7ac`. Le membre 3D reste identique. Le garde vérifie dans chaque cas l’empreinte SHA-256 entière avant transformation. Conserver les sources Rust, les options et l’ordre de compilation du profil. Une autre empreinte interrompt la construction.

Pour [Wolf3D-NeoGeo R31](https://github.com/mindofillusion/Wolf3D-NeoGeo/blob/r31-ir68/docs/Validation.md#variante-r31-ir68), le pilote utilise les copies protégées 2D et 3D, la relaxation des branches et le contrôle strict des retours indirects sur les sept bibliothèques. Pour cet objet de jeu, huit fonctions ont été spécialisées. Aucun retour indirect n’a nécessité de restauration et aucun n’a été écarté. La taille du programme lié passe de 38 792 à 38 760 octets. Les augmentations par bibliothèque du tableau portent sur leurs objets entiers, avant élimination des sections inutilisées.

Sur SER5, le rejeu sous Geolith MVS couvre les dix cartes, dont l’étage secret. L’original et la reconstruction donnent les mêmes 45 transitions et les mêmes 26 179 relevés sur 67 145 pas. Le score de 29 900 points reste inscrit après réinitialisation. La cadence moyenne reste de 23,676 images/s. Le contrôle distinct de la grille et des objets reproduit les 130 angles des couloirs et les 760 balayages en rotation sans trou. Ces observations portent sur les entrées rejouées et les poses mesurées. Voir [le déplacement Q8](../ir68_fps/README.md#déplacer-un-joueur-sur-une-grille-q8) pour les contraintes de collision.

### Comparaison du parcours R28

Sur le SSD de SER5, la reconstruction avec ce profil donne le même fichier que la reconstruction R28 de référence (SHA-256 `c16764213562e9beb87331f36b9fafb31d900a1e277ddfca46ff921e7ad5bda9`). La cartouche initiale et celle reconstruite ont été lancées avec le même [cœur Geolith](https://github.com/libretro/geolith-libretro/tree/b165a0dfbfcb3b048f6da3f61cbeab2cc57f9a43), recompilé pour ce contrôle MVS.

Les dix niveaux ont été parcourus dans l’ordre 1, 10, 2, 3, 4, 5, 6, 7, 8, 9. Sur 67 761 pas, les 45 transitions concordent. Les entrées, 26 435 relevés et 43 captures sont identiques octet par octet. Le score de 29 800 points reste inscrit après réinitialisation. La fermeture de l’émulateur et le matériel physique ne sont pas couverts.

Le compteur vidéo relève les lignes qui atteignent un 97ᵉ sprite, y compris pendant le démarrage du système. Sur les deux cartouches, il compte 36 193 occurrences jusqu’au titre puis 36 112 lors de la réinitialisation. Entre le titre et la vérification du classement, il n’en relève aucune. Le cœur ne signale aucune erreur pendant le parcours. La comparaison porte sur ces commandes et réglages. Elle ne mesure pas la cadence sur borne.

## Reproduire sur SER5

Dans une copie temporaire sur le SSD de `ser5-infra`, renseigner `IR68_KIT` et charger les dépendances Python de l’atelier. Le banc utilise rustc 1.85.1, le cœur Rust m68k du kit, les binutils GNU m68k, Python 3.13, llvmlite 0.44 et Unicorn 2.1.4. Depuis la racine, lancer la commande suivante. Le script prend lui-même le verrou commun.

```bash
bash tools/essais_rendu_ser5.sh
```

Le script recompile les six archives du profil de scène. Il garde les originales dans `build/scene` et affiche son répertoire de résultats. Les rapports `avant.json` et `apres.json` contiennent les symboles et positions. Les archives dans `copies` sont celles fournies à la compilation de la scène et au contrôle des retours indirects. Le banc refuse une seconde application. Aucune modification du kit ou des options par défaut de `compiler.py` n’est nécessaire.

Pour préparer uniquement les deux copies après compilation, dans le même environnement et sous le verrou de SER5, choisir un dossier de sortie neuf.

```bash
python3 -B port/ir68_codegen/guard_rlib68.py --out build/rendu-manuel \
    build/scene/libir68_2d.rlib build/scene/libir68_3d.rlib
```

### Règles de transformation

Le générateur d’assembleur de LLVM 19 peut s’interrompre lors de l’émission intégrale d’une bibliothèque. La passe intervient donc après la production de l’objet ELF32 gros-boutiste dans chaque rlib. Elle accepte une seule unité de code par archive, identifiée par son empreinte SHA-256. En cas de refus, conserver le diagnostic et reprendre l’audit et les essais sur la nouvelle version du kit avant d’admettre une autre empreinte.

1. Un `MOVE` entre la comparaison et le saut conditionnel peut remplacer N et Z et annuler C et V. La passe prend la décision avant les copies, puis exécute celles-ci dans l’ordre sur chaque chemin. Elle recalcule les sauts locaux, les positions de relocation et les entrées de la table de branchement de la grille.
2. Lorsque deux sauvegardes `MOVEM.L` ne sont espacées que de deux octets, la passe réserve un emplacement de quatre octets dans le cadre. Elle tient aussi compte des locaux voisins dans les fonctions traitées et sépare les restaurations groupées concernées. Les arguments sont décalés de la croissance du cadre.
3. Le symbole garde son nom et son indice. La section de code pointe vers le corps ajouté au fichier. Le contrôle final relit chaque copie avec le même `audit68.py`. Un échec empêche la livraison du dossier.

Cette transformation repose sur les conventions observées du kit. Elle ne modélise pas toute la vivacité des registres, les indicateurs réutilisés à une jonction ou tous les alias de pile. Les empreintes limitent sa portée. L’audit n’a reçu aucune exception pour le rendu.

## Résultats sur SER5

Le point de départ est le commit `798023ad` de la consolidation. Les colonnes de taille indiquent l’augmentation des sections de code et le maximum ajouté à **un** cadre par la passe. Ce sont des différences d’objets. La consommation maximale de pile d’une partie complète, la taille de la ROM et la cadence restent à mesurer.

| Bibliothèque | Signaux au départ | Après corrections Rust | Sur la copie | Code ajouté | Cadre maximal ajouté |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2D | 18 | 15 | 0 | 358 octets | 4 octets |
| 3D | 184 | 159 | 0 | 2 198 octets | 28 octets |

Sur les archives de départ, le banc reproduit un rejet de corps de 1 × 1 sur une grille vide et une lecture hors mémoire pendant le remplissage de la ligne entière. Les corrections Rust séparent les deux axes, les bords des segments et les deux moitiés d’un triangle. Le retour indirect de `Body::resolve` déplaçait aussi la pile de quatre octets dans `Body::step`. Le résultat intermédiaire passe maintenant par une référence mutable dans `write_ride`, sans changer l’interface publique. Les essais sur les copies comparent les données en mémoire avec une référence calculée indépendamment, surveillent les sentinelles, la pile et les registres préservés.

| Parcours machine | Cas |
| --- | ---: |
| Placement et cases solides | 2 240 |
| Déplacements, contacts et limites de grille | 1 244 |
| Sens et limites des navettes | 300 |
| Segments sur quatre plans | 4 192 |
| Paires de plans | 378 |
| Triangles avant et après occultation | 522 |

Pour les triangles, la référence calcule directement les intersections au centre de chaque ligne. Le banc compare les 8 000 octets du masque avant et après le dessin. Il vérifie 517 triangles acceptés et cinq refusés. Les appels à `__mulsi3`, `__divsi3` et `memcpy` sont simulés par le banc Python. Les registres et la disposition des structures sont ceux du kit testé. Le banc recompilé de la scène contrôle aussi 24 retours indirects. Les essais de projection emploient séparément le cœur CPU de Geolith.

## Contrôle complémentaire sur le cœur CPU de Geolith

Avec le kit différentiel de `verify68.py` disponible sur SER5, renseigner `IR68_M68K_INCLUDE`, `IR68_M68K_CPU` et `IR68_M68K_OPS` si les fichiers ne sont pas dans les emplacements habituels. Le cœur doit avoir le crochet d’instruction actif. Pour cet essai, les sources [m68k de Geolith](https://github.com/libretro/geolith-libretro/tree/b165a0dfbfcb3b048f6da3f61cbeab2cc57f9a43/src/m68k) ont été compilées en objets indépendants de la position. `CC` désigne le compilateur C du kit. Fournir dans `resultat` le répertoire affiché par le banc de rendu.

```bash
flock -w 1800 "$HOME/neo-atelier-temp/.vgr-essais.lock" \
    python3 -B port/ir68_codegen/run_raster_cpu68.py "$resultat/copies"
```

Le chargeur résout les références. Le cœur CPU exécute ensuite le code des copies et les opérations arithmétiques du banc sans interception Python des produits ni des divisions. Les trois triangles choisis admettent une division signée sur seize bits. Les 28 appels couvrent trois mouvements, les seize couleurs d’une ligne complète et trois séquences d’occultation. Le contrôle porte sur les tampons, les écritures autorisées, les registres et la pile. L’édition de liens partielle GNU des deux objets avec la scène a également réussi.

## Partie complète sous Geolith

Sur SER5, la cartouche **[Wolf3D-NeoGeo](https://github.com/mindofillusion/Wolf3D-NeoGeo) R28** a démarré avec le BIOS MVS et ses réglages d’origine. Un pilote a lu l’état de jeu pour choisir les commandes. Une seconde exécution a relu uniquement les entrées enregistrées. Les dix cartes ont été franchies dans l’ordre 1, 10, 2, 3, 4, 5, 6, 7, 8 et 9. La victoire a été atteinte avec 29 800 points et deux continuations.

Les chiffres de cette section concernent la R28. La [publication R31](https://github.com/mindofillusion/Wolf3D-NeoGeo/releases/tag/r31) fournit la cartouche et le kit. Les [mesures de la R31](https://github.com/mindofillusion/Wolf3D-NeoGeo/blob/r31-ir68/docs/Validation.md) couvrent aussi les couloirs et la visibilité des objets.

La séquence de 67 761 pas après démarrage a donné 45 transitions identiques, 26 435 relevés identiques et 43 captures identiques octet par octet. Les compteurs d’erreur et de débordement du cœur instrumenté sont restés à zéro. Une troisième exécution a prolongé la victoire jusqu’à la saisie des initiales et au classement. Après une réinitialisation de la borne émulée, le score et les initiales étaient conservés. Le test ne couvre pas une fermeture de l’émulateur ni la restauration d’une sauvegarde depuis le disque.

Le moteur de cette cartouche était déjà compilé. Cette partie valide la campagne de la version R28. La validation des bibliothèques modifiées repose sur les bancs distincts ci-dessus. La cartouche, les données du jeu, le BIOS et les sorties du banc restent hors du dépôt.

### Reconstruction avec les archives actualisées

Le parcours ci-dessus sert de témoin à la [reconstruction du moteur sur grille](grille68.md). Les empreintes admises dans `guard_rlib68.py` ont changé après l’ajout des interfaces FIX, contacts et projection. Recompiler les dépendances ensemble avant de préparer les copies. Les objets des deux profils ne sont pas interchangeables.

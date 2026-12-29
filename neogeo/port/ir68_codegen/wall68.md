# IR68 · sélection du code des murs sur MC68000

La source de référence est la fonction Rust `ir68_fps_wall64` du [module FPS](../ir68_fps/README.md). Tout projet qui utilise cette fonction et passe par le compilateur IR68 bénéficie de la même sélection. Aucun nom de carte, de jeu ou de parcours n'intervient dans le choix.

## Quand la spécialisation intervient

`compiler.py` délègue à `wall68.py` le traitement de la section unique `.text.ir68_fps_wall64`. L'empreinte doit correspondre aux octets connus et la section doit être libre de relocalisations. Une autre version de Rust, une autre implémentation ou `IR68_FPS_GENERIC=1` peuvent laisser le code Rust générique en place. Ce dernier réglage désactive aussi d'autres optimisations FPS. Le comparatif global avec ce réglage ne mesure donc pas le seul gain des murs.

`wall68.s` cible le 68000 de base. La boucle maintient les adresses des tables vidéo et le thème dans les registres. Les 16 paires tuile/attribut sont émises sans branchement interne. L'addition de la palette doit conserver la retenue lorsque le matériau change de banque. Une hauteur nulle saute toute écriture vidéo. Chaque autre colonne exige exactement trois opérations de préparation puis 32 mots pour SCB1.

## Critères d'acceptation

Sur 96 lots de 64 impacts déterministes, exécuter la référence et la proposition dans le cœur 68000. Un calcul indépendant construit la suite attendue des écritures 16 bits à `0x3c0000` et `0x3c0002`, dans l'ordre et en distinguant adresse et donnée. `verify68.c` ne collecte ces accès que pendant ce contrôle. La collecte est désarmée même si l'essai échoue.

Les contrôles portent sur les registres préservés, la pile, les 128 octets de hauteurs, les transferts et le coût cumulé. Ils couvrent les bornes, les changements de palettes, les thèmes, les pages et les murs absents. Une divergence pendant l'audit interrompt la compilation. L'objet n'est modifié qu'après l'audit, sur une copie de travail. Une section impossible à remplacer conserve son code. Le contrôle final de la construction Citadel vérifie aussi le bloc lié dans P1.

Pour qualifier un changement du générateur ou de Rust, examiner le désassemblage et le contrat de la fonction avant toute mise à jour de l'empreinte. Relancer `bash port/citadel/check_suite.sh` après une construction propre dans l'atelier. Vérifier `tmp/ir68_fps/tests/wall68.log` puis rechercher `verified-wall64` dans `tmp/ir68_fps/ir68demo.json`. Les tests de mutation doivent échouer sur le code volontairement altéré. Rejouer enfin les mêmes commandes avec la ROM dans Geo-Lith.

## Résultat de référence de la version 18

| Mesure | Rust générique | Sélection IR68 |
| --- | ---: | ---: |
| Taille de la fonction en octets | 618 | 412 |
| Mots remis aux ports sur le banc | 173 285 | 173 285 |
| Cycles du cœur sur les 96 lots | 7 121 632 | 4 647 678 |

Ces 34,74 % de cycles économisés concernent cette seule fonction sur ces données. La fréquence visible dépend aussi de la logique, des autres transferts et du moment où la page peut être présentée. Le banc ne modélise pas tous les délais électriques d'une carte physique. Les tests de sortie sur AES et MVS émulées complètent ce contrôle.

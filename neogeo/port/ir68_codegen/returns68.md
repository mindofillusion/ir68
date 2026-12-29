# Agrégats Rust sur le 68000

Sur la cible MC68000 avec rustc 1.85.1, une fonction interne qui renvoie un agrégat peut recevoir en A0 l'adresse d'une zone locale de l'appelant. Un épilogue qui remonte en plus SP de quatre octets déplace alors le retour et corrompt la pile au premier appel. Symptôme observé dans la ROM d'essai de Citadel, retour au démarrage lors de l'ouverture d'un lien du plan.

`compiler.py` exécute `returns68.aggregate_returns` au passage assembleur. L'analyse confronte l'IR LLVM et l'assembleur. Elle ne s'applique qu'au motif reconnu de fonction `internal fastcc` avec `sret([N x i8])` et deux arguments i16, un seul site d'appel direct, une zone locale contenue dans le cadre de l'appelant et placée par LEA dans A0, et un épilogue unique avec restauration du cadre et retour du pointeur dans D0. Seules les trois instructions qui recopient l'adresse de retour quatre octets plus haut sont retirées. RTS demeure. Les appels C et les formes ambiguës restent inchangés.

Le tableau `aggregate_returns` du fichier `.ccr.json` contient la fonction, la taille de l'agrégat et la ligne de l'assembleur d'entrée. Avec Citadel 15 on attend un seul site de huit octets dans `preview`. Contrôler ce rapport lors d'un changement de version de LLVM. Le détecteur ne prouve pas l'absence de défaut dans les formes qu'il ne reconnaît pas.

Lancer `python3 port/ir68_codegen/test_returns68.py -v`. Les tests couvrent la réapplication, la version de rustc, les signatures, les bornes, les appels multiples et la restauration de pile. Le rejeu du plan dans Geo-Lith teste les accès réels lors de la navigation.

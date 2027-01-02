# Branches et opérandes du MC68000

## Périmètre du lot 1

Le pilote accepte `--branches legacy` (par défaut), `--branches strict` ou `--branches relax` avant le séparateur `--` de rustc. Seuls les noyaux locaux assemblés par le chemin générique de `compiler.optimize` passent par cette option. Les autres spécialisations, l'assembleur de rustc, les routines conservées et le lien final restent inchangés.

| Mode | Décision |
| --- | --- |
| legacy | Conserve la commande vasm historique et son rapport. |
| strict | Désactive les optimisations de vasm, impose les suffixes des branches, choisit le mot en leur absence et refuse les dépassements. |
| relax | Part du format court, élargit les branches hors portée, puis vérifie leurs octets. |

Le mode strict ne garantit pas à lui seul l'identité avec un assembleur qui optimisait implicitement les instructions. Comparer les objets à la référence sur SER5. Le champ `layout` du rapport JSON des noyaux traités contient le mode, le nombre de passes de placement, les positions et tailles des sauts et les corrections d'immédiats.

## Règles

Les entrées sont les listes d'instructions des générateurs IR68, mnémoniques et registres minuscules, étiquettes locales distinctes, sans macros, alignement, changement d'origine ni symboles externes. Les positions sont mesurées par vasm avec des réservations de taille fixe et une table temporaire des adresses. Cette table disparaît au dernier assemblage. Chaque promotion est définitive. Une passe supplémentaire tient compte du déplacement des autres branches.

- Calculer la distance depuis l'adresse de l'opcode plus deux. Refuser les adresses impaires. Le déplacement court nul indique un mot d'extension. DBRA reste sur mot signé.
- Refuser un saut hors portée 16 bits dans un bloc ELF déplaçable. L'API Python `assemble(code, folder, "relax", origin=...)` accepte une adresse fixe sur 24 bits pour BRA, BSR et Bcc. Elle produit JMP, JSR ou condition inverse suivie de JMP. Le pilote ELF ne lui fournit jamais cette adresse. Aucune conversion absolue de DBRA.
- Vérifier les immédiats entiers B/W/L, MOVEQ, opérations rapides, décalages et numéros de bit. Contrôler les déplacements numériques décimaux ou en notation dollar sur An, SP et PC, indexés ou non. Refuser les opérations octet sur An et les multiplications ou divisions de largeur incompatible.
- En mode relax, remplacer MOVEQ hors domaine par MOVE.L sur Dn et ADDQ/SUBQ hors domaine par ADDI/SUBI sur Dn à largeur constante. Exiger que la nouvelle valeur soit représentable. Ne pas élargir automatiquement un accès mémoire ni changer la largeur logique d'une opération. Les autres contraintes d'adressage relèvent de vasm.
- Vérifier individuellement les opcodes, les déplacements et les adresses absolues émis. Ces contrôles ne prouvent pas le comportement du jeu à l'exécution.

## Ce que les documents de SIMS permettent de vérifier

Les fiches [Compilation](https://hiddenpalace.org/Assets/Sonic_Compilation/Source_Code), [premier épisode](https://hiddenpalace.org/Assets/Sonic_the_Hedgehog/Source_Code) et [second épisode](https://hiddenpalace.org/Assets/Sonic_the_Hedgehog_2/Source_Code) partagent [une seule archive](https://hiddenpalace.org/File:Sonic_Source_Code.zip). Le 28 décembre 2026, les lectures HTTP partielles du ZIP de 43 742 523 octets ont donné accès au répertoire central malgré le message d'erreur du wiki. L'index recense 5 280 fichiers hors dossiers, dont 3 425 dans SONIC3in1, 1 134 dans SONIC1 et 721 dans SONIC2. Seuls les documents et échantillons utiles ont été lus, sans exécuter les outils historiques. Aucun fichier Sega n'est embarqué.

Chemins relatifs à `SONIC3in1/3IN1_SON/`. Les noms japonais sont en UTF-8 dans l'index, les documents de travail ont été lus en CP932. Les CRC32 du ZIP servent à retrouver les deux documents clés.

| Document | Constat et conséquence |
| --- | --- |
| `TXT/経緯書SN.TXT` (348169e3) | Journal du 3 juillet 1995. Le 14 juin, l'assemblage et le lien aboutissent sans produire un jeu fonctionnel. Le 22, SIMS change de jeu de sources. Le 24, l'équipe corrige une erreur de conversion en fin de jeu. Le 26, elle corrige encore un écart entre assembleurs. Le succès de l'assemblage laisse donc ouverte la validation en exécution. |
| `SONIC2/!READ_ME.DOC` (8b5b96ef) | La note décrit un relais JMP en fin de fichier pour certaines destinations inaccessibles depuis BSR, une correction de suffixe MOVEQ.B et le choix automatique d'un nom voisin. Ce témoignage ne précise pas les octets générés. IR68 exige une cible exacte et ne crée aucun relais implicite. |
| `SONIC2/BAT/!SED_.SED` | Le filtre transforme les étiquettes locales, puis rétablit certains suffixes et extensions. Il neutralise aussi des directives d'alignement. Le calcul de portée doit se faire après ces transformations. |
| `SONIC2/LINK/SONIC.LNK`, `SONIC/LINK/AC.LNK`, `ROBO/LINK/ROBO.LNK` | Respectivement 134, 113 et 78 chemins d'objets distincts dans le répertoire `obj`. Ce décompte concerne les listes de liaison de la compilation. |
| `TXT/ＲＯＭ.TXT` | Le relevé du 21 juin exclut encore le deuxième jeu. Les trois livraisons du 23, du 24 et du 26 sont notées complètes. Un nom de projet commun ne suffit pas à identifier le binaire de référence. |
| `TXT/修正内容.TXT` | Document daté du 9 mai et intitulé « 6 in 1 ». Il mentionne des adresses sur mot devenues inutilisables après déplacement. Ces exemples concernent un autre projet. Ils ne décrivent pas des défauts prouvés de Sonic 2. |

Selon le [manuel du 68000, MOVEQ](https://www.nxp.com/docs/en/reference-manual/M68000PRM.pdf#page=238), l'immédiat signé de huit bits est étendu sur les 32 bits du registre. En strict et relax, IR68 diagnostique donc directement `moveq.b` et `moveq.w`. Effacer le suffixe pourrait masquer l'intention de préserver le reste du registre. La forme explicite `moveq.l` suit les mêmes règles que `moveq`, y compris la conversion d'un littéral hors domaine en `move.l` en mode relax.

### Échantillon de conversion

Dans `SONIC2/`, comparaison des versions du sous-répertoire `SRC/` avec les fichiers de même nom à la racine. L'échantillon comprend MAIN, GAME, ACTSET, PLAYER, INT et IO, tous en .ASM. Comptage lexical hors commentaires après point-virgule et hors lignes commençant par une étoile. Les nombres ne dépendent pas de l'exécution, ne tiennent pas compte des conditions d'assemblage et ne mesurent pas la taille du binaire.

| Occurrences | SRC | Racine |
| --- | ---: | ---: |
| BRA et Bcc avec suffixe .b, y compris les alias HS et LO | 671 | 669 |
| BSR avec suffixe .b | 8 | 8 |
| BSR avec suffixe .w | 195 | 186 |
| JSR sans suffixe | 66 | 75 |
| JMP sans suffixe | 17 | 23 |

Sur ces six paires, aucun MOVEQ.B n'a été relevé. L'exemple du suffixe incorrect vient du document de portage. À l'inverse, les formes courtes de branche avec suffixe `.b` sont fréquentes. IR68 les reconnaît comme `.s` pour BRA, BSR et Bcc et conserve la forme d'entrée dans le rapport. La distinction reste propre au mnémonique. Elle ne constitue pas un importateur du dialecte Amiga.

En ne retenant que les appels directs BSR/JSR vers un identifiant simple, GAME.ASM conserve la même suite de 77 cibles et INT.ASM la même suite de 42 cibles. Six appels du premier et trois du second passent de BSR à JSR. Ces observations suffisent pour constituer des cas de régression. Elles ne prouvent pas que chaque changement était imposé par la portée. Il faudrait connaître les adresses après liaison pour trancher. Dans MAIN.ASM, les suites divergent. Il faut donc éviter de déduire une correspondance instruction par instruction des seuls totaux.

## Reproduction sur SER5

Dans le dossier temporaire de la tâche sur le SSD, définir TMPDIR dans la copie, IR68_VASM vers le chemin absolu de vasmm68k_mot et PYTHONPATH vers les dépendances. Depuis port/ir68_codegen, si le verrou n'est pas déjà détenu par le lanceur, exécuter

```sh
flock -w 1800 "$HOME/neo-atelier-temp/.vgr-essais.lock" python3 -B -m unittest -v test_branches68
```

Essais ciblés avec Python 3.13.5, llvmlite 0.44.0 et vasm 2.0f. La projection `emit_view(0x100000)` occupe 164 octets en assemblage historique et strict, identiques sur ce cas, et 156 en relax. Quatre passages de mot à court expliquent les huit octets. Le test du pilote associe un IR synthétique à une section ELF de réserve produite par vasm. Aucun gain de cycles ou de taille de cartouche n'est déduit de ces mesures.

## Préserver les indicateurs du 68000 dans les séquences LLVM 19

Le module [ccr_scc68.py](ccr_scc68.py) expose `preserve(asm)`. L’intégration est volontaire et réservée aux fonctions pour lesquelles on a vérifié le lien entre le calcul et le saut. L’appel se place après la préparation de l’assembleur et avant `assemble_prepared`. La compilation ordinaire des autres cartouches reste inchangée.

Dans le rendu à deux pilotes de Lotus, la valeur 2 est soustraite du nombre de joueurs. SEQ matérialise le résultat et laisse les indicateurs intacts. Une copie MOVE vers un registre de données avant BEQ écrasait Z. Avec une hauteur de 112 non nulle, la branche choisissait systématiquement la hauteur de 224. Le filtre avance la copie indépendante avant la soustraction. Un stockage MOVEM optionnel reste sur place. Si les registres se recouvrent, le filtre laisse le code intact.

Un second cas porte sur OR.B suivi de la sauvegarde d’un octet indépendant sur la pile avant le saut. Le filtre déplace la sauvegarde avant le calcul. Les deux règles gardent exactement les mêmes instructions. Elles ne s’appliquent pas à de l’assembleur arbitraire où la copie pourrait elle-même être le test voulu.

Exécuter `python3 ccr_scc68.py` pour contrôler les motifs acceptés, refusés et l’idempotence. Une relecture générique et une optimisée peuvent partager une erreur de sélection de caméra. Vérifier également la hauteur du ciel et les coordonnées finales des sprites sur les deux pages vidéo. La 0.8.27 inclut ces contrôles dans `neo/bench/station27.py`.

## Sélection de la profondeur dans Lotus 0.8.28

Sur une construction intermédiaire, le 68000 sélectionnait 40 lignes de profondeur pour les concurrents en vue arrière solo, alors que le sol en utilisait 124. Une copie MOVE.L entre OR.W et BEQ écrasait Z après deux sauvegardes MOVEM.L. Le filtre reconnaît la sélection précise des constantes 40 et 124 et déplace la copie devant le test uniquement si ses registres sont indépendants. Cette spécialisation reste facultative. Elle ne s’applique pas aux autres constantes. Le code final du jeu ne nécessite pas cette réécriture avec le kit de référence.

Le test autonome vérifie les alias des registres, les constantes, le saut et la stabilité d’un second passage. Pour valider le rendu du portage, comparer également une grille comportant des concurrents à plusieurs distances en solo et en écran partagé.

## Conservation du résultat de Scc sur la pile · Lotus 0.8.35

Dans une première compilation du décor, les objets disparaissaient malgré la place disponible dans la liste des sprites. LLVM 19 pouvait produire cette suite pour tester la capacité restante.

~~~asm
    sub.w   %d2, %d1
    scc     %d1
    move.b  %d1, (80,%sp)
    bcs     .LBB70_3
~~~

Sur 68000, MOVE.B met C à zéro. Le test doit encore porter sur l’emprunt de SUB. L’octet sauvegardé par Scc vaut 0 ou 255. Son écriture fixe Z, qui permet de retrouver la décision. Le filtre conserve la sauvegarde et remplace ici BCS par BEQ. Quand le saut demande la même condition que Scc, il utilise BNE.

Le motif exige quatre instructions contiguës, un SUB vers un registre de données, puis SCC ou SCS sur ce même registre, une sauvegarde de son octet sur la pile et un saut local BCC ou BCS. Il laisse les autres cas au compilateur. Les tests parcourent les deux valeurs de C et les quatre combinaisons de conditions. Ils couvrent également les mauvais registres, tailles et destinations et un second passage du filtre.

Exécuter `python3 ccr_scc68.py` puis `python3 -m unittest test_tile_stream68` dans ce répertoire. Dans Lotus, la comparaison de la mémoire vidéo entre la compilation générique et la compilation optimisée complète les contrôles du filtre.

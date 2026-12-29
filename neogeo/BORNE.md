# Borne Neo Geo et défilement en vue subjective

Les bibliothèques Rust fonctionnent sans allocation sur la cible. Les outils Python et l’assembleur Z80 interviennent à la construction. Les fichiers d’entrée, les choix artistiques et la logique de partie restent chez l’utilisateur.

## Commandes de borne

`ir68_arcade` utilise une horloge en balayages modulo 65536. Pour éviter une ambiguïté au retour à zéro, consulter le compteur avant qu’un tour complet ne se soit écoulé. Les durées, montants et scores sont fournis par le jeu. Les trois seuils de `Attract` doivent être compris entre 1 et 65535.

```rust
use ir68_arcade::{Attract, credit, elapsed, rank};

let cycle = Attract { title: 3548, demo: 1776, scores: 592 };
let next = cycle.title_done(elapsed(3540, 65520));
let total = credit(98, 3, 99);
let scores = [750, 510, 510, 280];
let position = rank(4, 510, |i| scores[i as usize]);
```

Le rang vaut 3 dans cet exemple. La table est triée par ordre décroissant. Les égalités restent dans leur ordre d’arrivée. Un rang égal au nombre de lignes indique un score hors tableau. Le programme conserve le contrôle des lectures volatiles, de la saisie des initiales et de la sauvegarde. Appeler `credit` une fois par front. `newer` sélectionne la génération la plus récente sur une plage de moins de 32768 incréments, avec priorité au dernier emplacement en cas d’égalité.

## Rendu, déplacements et IA

- `ir68_2d::fix` fournit l’adresse d’une case visible de la couche FIX et le test périodique de clignotement. Colonnes de 0 à 39 et lignes de 0 à 27.
- `ir68_3d::octant::facing` convertit un vecteur non nul signé Q8 en secteur de 0 à 7. Le paramètre de multiplication accepte le noyau entier de la cible. Les vérifications de portée de `placement` se font avant projection.
- `ir68_fps::areas::connected` propage l’audibilité à travers les portes ouvertes. Le numéro 0 est réservé, les zones vont de 1 à 127. Ne consulter que le préfixe 0 à count après le calcul. Recalculer lors d’un changement de zone ou d’une connexion. Le moteur conserve la responsabilité des tests de visibilité et des obstacles.
- `ir68_fps::volley` sépare distance sur une grille 64 × 64, précision, puissance et cadence. L’appelant fournit la période en tics. Utiliser `crosses` puis `next_shot` pour conserver le dépassement de l’échéance. Le pas de simulation doit rester inférieur à la période.
- Pour les contacts au sol, la visée et les attaches sol/plafond, consulter le [guide FPS](port/ir68_fps/README.md).

## Pilote de compilation

Une déclaration externe Rust de forme `ir68_scb3_100400_96_100800_32()` à retour vide demande la production de `<objet>.scb3.s` à côté de l’objet compilé. Inclure ce fichier une fois à l’assemblage. Le premier tableau RAM contient le sélecteur de page puis les hauteurs de la première série. Le second contient celles de la seconde série. Les adresses sont hexadécimales et les deux longueurs décimales. Le générateur contrôle la capacité des deux pages, les limites RAM, les alignements et les recouvrements.

L’option `--word-guards` active les corrections ciblées des lectures volatiles i16 suivies d’un décalage de 16 et des résultats logiques positifs de Scc pour LLVM 19. Le profil s’appuie sur la forme de l’IR et de l’assembleur. Inspecter les sites signalés par « IR68 i16 » si le backend change. Les extensions de signe sur registres d’adresse sont traitées pendant le réassemblage, avec restauration des indicateurs de comparaison. Le jeu peut garder ses propres conventions dans un adaptateur local.

## Construction et vérification

Le [module audio](port/ir68_audio/README.md) décrit le contrat entre les banques et le pilote Z80. La [préparation des bancs Rust](tools/compile_bancs.py) inclut `ir68_arcade`. Le [banc rapide sur SER5](tools/essais_ser5.py) vérifie la projection et la conversion audio avec des événements synthétiques. Ces tests unitaires ne nécessitent aucune ROM de jeu.

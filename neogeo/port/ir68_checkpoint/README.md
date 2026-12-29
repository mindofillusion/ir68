# ir68_checkpoint • Chronométrage d’une course

La bibliothèque Rust `no_std` sépare la progression du pilote, les gains et la présentation. Le même tableau pilote la préparation des images et le jeu 68000. Un `Gate` occupe 18 octets, un `Cursor` 2 octets. Aucun calcul flottant ni allocation. Le curseur consomme les balises dans l’ordre et ne balaie pas toute la piste à chaque image.

## Intégration

1. Définir les balises dans l’ordre croissant des distances. Appeler `validate` à la compilation de la piste. L’erreur indique l’indice refusé, à partir de zéro. La première balise doit être après le départ et la dernière avant l’arrivée. Le préavis ne peut pas commencer avant la balise précédente.
2. Conserver un curseur par joueur. Appeler `reset` au départ ou lors d’une reprise. Une ligne déjà atteinte ne rapporte rien. Pour plusieurs tours, utiliser une distance cumulée ou réinitialiser explicitement le curseur à chaque tour.
3. Mettre à jour la distance en unités de 1/64 m puis consommer toutes les lignes atteintes avec `take`. Appliquer `credit` une seule fois par événement. Vérifier l’expiration du chrono ensuite, afin que le dernier tick puisse sauver le joueur. Les additions saturent à 65 535 et la coque est plafonnée par le dernier argument.
4. Lire la prochaine balise avec `course.get(cursor.0 as usize)`. La fonction `warned` accepte le seuil d’annonce et exclut la ligne. Le moteur décide où placer le message et comment représenter le portique.

```rust
use ir68_checkpoint::{validate, Cursor, Gate};

let poste = Gate {
    metres: 1_200, warning_m: 300, seconds: 8, points: 50,
    repair: 2, charges: 1, hold_ticks: 0, flash_ticks: 90, voice: 1,
};
let course = [poste, Gate { metres: 2_500, seconds: 5, ..poste }];
assert_eq!(validate(&course, 3_000), Ok(()));
let mut pilote = Cursor::default();
pilote.reset(&course, 0);
let (mut temps, mut score, mut coque, mut charges) = (0, 100, 5, 0);
assert!(poste.warned(900 * 64));
let distance = 1_201 * 64;
while let Some(g) = pilote.take(&course, distance) {
    g.credit(&mut temps, &mut score, &mut coque, &mut charges, 6);
}
assert_eq!((temps, score, coque, charges), (8, 150, 6, 1));
assert!(pilote.take(&course, distance).is_none());
pilote.reset(&course, 2_500 * 64);
assert_eq!(pilote.0, 2);
```

## Adaptateur Ion Rift 08

Modifier `port/ionrift8/gates.rs` puis reconstruire la ROM depuis la racine d’IR68-PC avec `bash port/ionrift8/build.sh`. Si le nombre de postes change, modifier aussi la taille du tableau. Les paramètres sont compilés. Les distances sont absolues et indépendantes des quatre secteurs de caméra.

| Champ | Unité | Valeur standard | Effet |
| --- | --- | --- | --- |
| `metres` | m | 4 096, 8 192, 12 288 | Déclenchement dès que la distance atteint ou dépasse la ligne |
| `warning_m` | m | 420 | Annonce avant la ligne. Zéro la coupe. Le bandeau s’efface à un quart du préavis restant, plafonné à 42 m, pour dégager le linteau |
| `seconds` | s | 11 | Prolongation du compte à rebours |
| `points` | points | 75 | Gain fixe |
| `repair` | points de coque | 2 | Réparation jusqu’à 6, le bilan indique le gain effectif |
| `charges` | unités | 1 | Réserve d’ondes de choc |
| `hold_ticks` | rafraîchissements | 144 | Durée du bilan avec Start. Zéro désactive la pause. A saute toujours cette pause |
| `flash_ticks` | ticks de conduite | 94 | Durée du bandeau de gain, zéro le désactive. Un nouveau préavis a priorité |
| `voice` | identifiant | 2, 3, 4 | 0 silence, 1 temps prolongé, 2 à 4 fin des secteurs 1 à 3, 5 arrivée, 6 checkpoint générique |

Les paramètres visuels et sonores sont des métadonnées pour l’application. `credit` ne joue aucun son. Pour un poste déplacé, préférer les voix 1 ou 6. Les annonces se partagent un canal ADPCM-A. Une nouvelle annonce peut interrompre la précédente. Le signal et les voix de synthèse locales sont compilés par `announcer.rs` avec `audio68`, sans extrait du jeu d’arcade. Les six sources PCM sont mono, signées 16 bits little-endian, à 18 519 Hz. Les effets PSG gardent leur boîte de commandes. Les commandes vocales 65 à 70 passent par une seconde boîte à l’adresse Z80 `F801`.

**Contraintes de cette cartouche.** `gantry.rs` refuse des portiques distants de moins de 231 m, arrivée comprise. Une vue ne peut représenter qu’une station. Au maximum 99 postes, 99 secondes, 999 points, 6 réparations et 9 charges par poste, 65 000 ticks de bilan. Les sommes maximales des bonus sur la piste sont 64 secondes, 5 000 points et 64 charges. Le banc graphique 5 est partagé avec la chaussée. Le générateur échoue en cas de dépassement. La ligne est évaluée en distance continue, l’image est quantifiée à 832 vues par secteur. Un portique est un repère de piste, sans collision avec les montants.

`station.rs` gère la pause, les messages et le bilan dans 13 mots de RAM plus un mot de suivi vidéo. Pendant une pause, le compteur de pause et la barre progressent. La conduite, le trafic, les projectiles et le chrono restent figés. La couche FIX reçoit le nouveau message avant le transfert du décor pour éviter une modification en cours de balayage. Le cache de tuiles compare aussi l’attribut de palette et le banc.

## Vérification

`bash port/ionrift8/variant.sh` construit et joue un second profil de quatre postes en AES. Le script reconstruit le profil de livraison avant la partie de contrôle. Les distances de 1 930, 3 570, 8 050 et 12 420 m donnent respectivement 6, 5, 13 et 9 secondes. La première ligne ne fournit aucune charge et la dernière reste silencieuse.

`bash port/ionrift8/check.sh` exécute aussi les tests unitaires, l’exemple, les contrôles AES et MVS, le rejeu de la 07 et la comparaison des pixels avec et sans cache. La trace `gates` dans chaque JSON contient dans l’ordre le tick, la distance en 1/64 m, le nombre de lignes consommées, le mode station, les ticks restants du bilan et du bandeau, l’état du bandeau, la commande vocale en attente, les secondes, les points, la réparation effective, les charges, la durée de pause, les deux compteurs de la barre, le temps et le score courants.

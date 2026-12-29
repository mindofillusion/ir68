## Bruitages de jeu sur six voies ADPCM-A

`audio68::voices::Voices` organise les commandes du 68000 pour le pilote prioritaire à une boîte aux lettres. Une demande par voie reste en attente. Un nouvel événement sur la même voie remplace le précédent s'il n'est pas encore parti. Les autres voies gardent leur tour. Le 68000 n'attend pas l'achèvement d'un son pour envoyer le suivant. Cette file ne lit pas d'accusé de réception. Le compteur `sent` mesure les envois au port, pas la bonne exécution du Z80. Vérifier celle-ci par capture audio.

```rust
use audio68::voices::Voices;
let mut fx = Voices::default();
assert!(fx.schedule(0, 7));
assert!(fx.schedule(1, 13));
assert!(fx.schedule(0, 25));
assert_eq!(fx.take(), 25);
assert_eq!(fx.take(), 13);
assert_eq!(fx.take(), 0);
```

Utiliser des numéros de voie de 0 à 5 et des identifiants locaux de 1 à 31. Établir au moment de la compilation une table de correspondance unique entre ces numéros de voie et le générateur. Appeler `take` une fois au plus par rafraîchissement. Ajouter 64 au numéro non nul avant écriture à `0x320000`. Pour six demandes simultanées sur six voies distinctes, le dernier départ arrive cinq appels après le premier. Un effet peut être interrompu par un autre départ sur la même voie. Les compteurs sur 16 bits rebouclent. À l'arrêt de la simulation, contrôler que `submitted` est égal à `sent + replaced + used` modulo 65 536. L'état occupe 16 octets initialement nuls.

### Construire les banques sur le PC

`resample::paula` convertit les échantillons mono signés 8 bits en PCM 16 bits avec interpolation linéaire et horloge PAL à 3 546 895 Hz. Fournir uniquement le corps de l'échantillon, sa période, la fréquence de sortie et un gain de 1 à 255. La durée est arrondie à l'échantillon le plus proche. La fonction est conçue pour la préparation hors ligne. Elle ne filtre pas les fréquences au-dessus de Nyquist lors d'une réduction de fréquence.

Inclure `priority_rom.rs` depuis le générateur comme dans `citadel/bake.rs`. La fonction `pack_routed` prend les PCM mono à 18 519 Hz et un couple (voie, niveau) par commande. Le niveau du YM2610 va de 0 à 31. Garder une réserve pour les sons superposés. Les flux ADPCM-A identiques réutilisent les mêmes pages de 256 octets via `samples::Samples`. Le pilote accepte une banque de 1 Mio. Il coupe uniquement la voie demandée, met à jour son niveau et ses pages de début et fin inclusives, puis la relance au centre. Les deux sorties reçoivent le même signal. L'ancienne entrée `pack` conserve le mode sur une voie et sa disposition séquentielle des données.

### Vérification indépendante

Le banc `citadel/audio_probe.sh` construit dans un répertoire neuf un programme de diagnostic distinct de la ROM jouable. Il réutilise `mixer.rs`, les bibliothèques et les options de compilation de la cible 3D. Sur les deux BIOS, `audio_check.py` demande toutes les commandes une par une puis six ensemble. Un dernier essai envoie trois commandes sur la même voie. La dernière doit être la seule à partir. La référence est le signal mono de la disquette, converti séparément sur PC. `audio_result.py` recherche le décalage temporel de chaque prise et vérifie la corrélation des bruits isolés, de la somme des six prises et du signal de chaque voie après retrait des cinq autres. Les résultats caractérisent ces signaux dans Geo-Lith. Ils ne constituent pas une mesure de la sortie analogique d'une borne.

### Distance et variantes de volume

`audio68::distance::Curve<N>` prépare N seuils au moment de la compilation. L'appelant fournit les positions horizontales Q8 de l'écouteur et de la source, soit 256 unités par case. La portée `range` et la limite exclusive `cutoff` sont en unités 1/1024 de case. Pour une distance entière d dans ces unités, le volume de référence vaut `63 - floor(64 × d / range)`, ou zéro à partir de la limite. La sortie `band` est le premier indice dont le seuil est atteint, ou N pour le silence. Le calcul embarqué compare des carrés, sans racine ni division. Les débordements de la distance totale produisent le silence.

```rust
use audio68::distance::{Curve, level63};
use audio68::voices::Voices;
const SHOT: Curve<6> = Curve::linear63(8000, 7990, [54,39,27,18,10,1]);
let band = SHOT.band((0,0), (1000,0));
assert_eq!(band, 2);
assert_eq!(SHOT.band((0,0), (2000,0)), 6);
let level = level63(23, 32);
assert_eq!(level, 15);
let mut queue = Voices::default();
assert!(queue.schedule_bank::<86>(5, 48));
assert_eq!(queue.take(), 48);
```

`level63` choisit le niveau individuel ADPCM-A dont l'amplitude est la plus proche du rapport demandé pour un volume général à 63. Le modèle relatif utilisé par le générateur est `(8 + (niveau & 7)) << (niveau >> 3)`. La plus petite valeur individuelle joue encore du son. Pour couper, ne rien mettre dans la file. Le niveau d'un son lancé reste constant jusqu'à son terme.

Le point d'entrée historique `schedule` garde sa limite de 31. Coupler `schedule_bank::<LAST>` au générateur `priority_rom::pack_bank`, limité à 127 commandes par la taille retenue pour cette banque. La commande écrite est `64 + id`. Associer à chaque variante son niveau et la même voie que le bruit original. Une variante ajoute une entrée dans M1. Les blocs ADPCM identiques restent partagés dans V1. La recherche du pilote dans la table est linéaire. Tester les derniers numéros et la polyphonie dans l'émulateur avec chaque nouvelle banque.

Citadel utilise 31 commandes de base et cinq variantes de onze effets. Les volumes représentatifs sont 63, 45, 32, 22, 13 et 7. La formule d'origine définit les trois portées distinctes des explosions (10 000), des tirs adverses (8 000) et des morts (7 000). La coupure de chaque catégorie correspond à sa portée moins dix. Les portes restent à leur niveau de proximité. Pas de panoramique, de réverbération ou d'occlusion acoustique.

# IR68 FPS · vue subjective sur grille

Ce module Rust `no_std` partage les produits entiers et la projection groupée de `ir68_3d`. Le contexte de jeu, les scripts, les palettes, les règles de tir et la gestion de la manette restent chez l'appelant. Aucun tampon de pixels en RAM du 68000.

[Construire une vue avec les modules communs](SCENE.md) · [Exemple de couloir](examples/corridor.rs) · [Tests d’intégration](tests/pipeline.rs)

## Placement et visibilité

`ir68_fps` réexporte `DepthRange`, `Placement`, `WorldPoint` et `WorldView`. L’[exemple de projection](../ir68_3d/README.md#choisir-une-grille-et-projeter-un-objet) s’applique donc avec `use ir68_fps::{DepthRange, WorldPoint, WorldView};`. Après projection, comparer la profondeur de l’objet à celle de chaque colonne du mur. Pour des passages disjoints, `ir68_portal::coverage::visible_runs` fournit des intervalles dont la borne de droite est exclue.

## Déplacer un joueur sur une grille Q8

Dans [Wolf3D-NeoGeo R31](https://github.com/mindofillusion/Wolf3D-NeoGeo/blob/r31-ir68/src/game.rs), `motion` calcule le déplacement dans le repère du monde. Une case vaut 256 unités. Le jeu appelle ensuite [`contact::slide_body`](contact.rs) avec le centre du joueur, le déplacement signé, son rayon et deux fonctions fournies par le moteur.

- `radius` lit les huit octets de la cellule et renvoie le rayon de son obstacle central. Zéro libère le centre. La R31 emploie 40, 48 ou 64 pour un obstacle et 48 pour le joueur. La somme atteint donc au plus 112, sous la limite de 128.
- Le produit doit rester signé. Le test de distance compare des carrés en Q16. Ne pas ramener le produit en Q8. Le moteur appelle `ir68_3d::fixed::ir68_wide` avec deux composantes signées sur 16 bits.

La grille fait 64 × 64 cases. Une composante de déplacement hors de l’intervalle −127 à 127 fait rejeter tout le déplacement. Pour une grande distance, avancer par sous-pas. La fonction essaie X puis Y depuis la position retenue, ce qui permet de glisser le long d’un mur. Le jeu vérifie ensuite les acteurs mobiles avant de valider la position et de lire la case avec `index`. Ne pas déduire une collision de la visibilité à l’écran, notamment lorsque la caméra recule.

Le [profil de rendu](../ir68_codegen/rendu68.md) décrit les contrôles du code 68000 sur la campagne complète.

## Vérifier les spécialisations sur SER5

Dans une copie temporaire sur le SSD de SER5, sous le verrou commun, préparer le [kit de rendu](../ir68_codegen/rendu68.md) et le cœur MC68000 de Geolith pour `verify68.py`. Le pilote produit deux objets. Les tests de sélection demandent **`project.rust.o`**, après protection et réassemblage, avant remplacement des noyaux. L’objet brut de rustc peut avoir des empreintes différentes. L’objet final `project.o` contient déjà les spécialisations.

```bash
set -euo pipefail
source env.sh
source port/build.sh
bash tools/compile_scene.sh
d=$(mktemp -d "$PWD/build/fps.XXXXXXXX")
echo '#![no_std]' > "$d/fps.rs"
for name in basis strip ground indexed; do
    printf '#[path="%s/port/ir68_fps/%s.rs"] pub mod %s;\n' "$PWD" "$name" "$name" >> "$d/fps.rs"
done
python3 -B port/ir68_codegen/compiler.py --out "$d/project.o" -- rustc "${common[@]:2}" \
    -L "dependency=$PWD/build/scene" --extern "ir68_3d=$PWD/build/scene/libir68_3d.rlib" \
    --extern "ir68_fps=$PWD/build/scene/libir68_fps.rlib" "$d/fps.rs"
for name in fps68 ground68 wall68; do
    python3 -B "port/ir68_codegen/test_$name.py" "$d/project.rust.o" -v
done
```

Le profil consolidé sélectionne quatre fonctions. Le contrôle couvre six tests de rotation et de grille, trois tests de plans et neuf tests de murs, y compris les refus de variantes inconnues. Vérifier aussi l’absence de tests ignorés lorsque le kit change.

## Représentation

Une case vaut 256 unités. L'origine se situe au sud-ouest. L'angle sur un tour vaut 256, avec l'est à 0 et le nord à 64. `Map` contient 64 × 64 enregistrements de huit octets, rangés par lignes. Les octets 0 à 3 décrivent les faces sortantes nord, est, sud et ouest. L'octet 4 est libre pour l'application. Les octets 5, 6 (cinq bits de poids faible) et 7 signalent un objet à examiner. La convention de faces de cette première version reprend le format de la carte importée. Les codes masqués par 62 qui laissent passer sont 0, 32, 38 et 54. Le bit 0 inverse la texture. Une ouverture à sens unique est possible. Mettre à jour les deux côtés pour une porte symétrique.

## Du rayon à la bande

1. Sur le PC, produire les directions avec `bake::ray(angle, colonne, largeur, focale)`. La focale est en unités de colonne. Pour 320 pixels et des bandes de cinq pixels, employer 64 et 208/5. Stocker les quatre mots signés de chaque rayon dans l'ordre fort puis faible.
2. Sur la console, `cast` rend la profondeur perpendiculaire Q8, la coordonnée horizontale 0 à 63, l'offset de la face et le matériau. Le test traite X en premier aux coins. La recherche s'arrête après 24 traversées ou à la profondeur 4096. Le résultat sans face vaut `edge == 65535`. Ne jamais indexer une texture avec ce résultat.
3. Pour examiner les objets, utiliser `cast_visit`. Le visiteur reçoit aussi la case qui porte la face visible. `Sight::new()` donne une liste sans doublons de 128 cases au maximum, dans l'ordre de découverte. `clear` réinitialise seulement les marques utilisées. Si la liste est pleine, le calcul des murs continue. Compter 4 354 octets pour la liste, plus 512 octets pour 64 résultats.
4. Inclure `strip.rs` une fois dans la racine du programme, puis appeler `strip::ir68_fps_strip32(&map, &rays, &mut hits, &mut sight, (x as u32)<<16 | y as u32)`. Chaque appel ajoute 32 résultats dans un tableau de 32 éléments. Conserver la liste entre bandes, puis la vider entre vues. Le changement de résolution n'impose pas de changer la logique des cartes. Les largeurs qui ne sont pas multiples de 32 utilisent `cast_visit` pour le reste.
5. Pour les objets, `camera` prépare les coordonnées attendues par `ir68_3d::projection_batch::project_many::<160,112>`, avec focale 208, demi-hauteur du mur 128 et rotation Q12. Comparer les profondeurs de l'objet et des bandes au moment de tracer chaque tranche. `slide` traite X puis Y et accepte un rayon et des pas jusqu'à 127. Fractionner les déplacements supérieurs.

## Compilation et preuve

Le compilateur IR68 reconnaît la fonction Rust exportée, vérifie les octets, les références et la table de passage. Un autre profil conserve la boucle Rust. Lorsqu'il applique la spécialisation, il exécute les deux versions sur un 68000 émulé à chaque compilation. Il compare les 32 résultats, la liste complète, les marques et les registres préservés sur 88 jeux de données déterministes. Les écritures sont bornées et un surcoût ou une divergence arrête la compilation. Le rapport `ir68demo.3d.json` contient `verified-grid` et les cycles cumulés. `IR68_FPS_GENERIC=1` permet de mesurer le chemin générique. Ce test local ne remplace pas le rejeu de la ROM.

La fonction `ready` règle la présentation pour alterner deux et trois rafraîchissements sur un écran proche de 59,185 Hz. Le paramètre `elapsed` compte les interruptions vidéo depuis la présentation précédente. Ne pas attendre un rafraîchissement supplémentaire si le traitement l'a déjà consommé. La cible théorique vaut 23,67 vues/s. Mesurer les présentations terminées dans l'émulateur et contrôler les intervalles en plus de la moyenne.

## Présentation sans modification de la vue visible

`Pages` conserve deux groupes disjoints de 96 numéros SCB. L'indice zéro de chaque groupe reste vide. Préparer les tuiles, les réductions et les abscisses du groupe `back()` puis renseigner `height[1..96]`. Un zéro masque une colonne. Pendant le retour vertical, appeler `commit` avec les deux opérations d'écriture du port VRAM, adresse puis donnée. L'incrément doit valoir 1. La méthode efface les hauteurs visibles puis publie les 96 nouveaux mots. Les deux groupes ne doivent jamais être activés simultanément. Conserver un cache distinct par groupe pour toute donnée persistante, par exemple le motif de sol. Coût permanent de la structure en RAM de travail, 194 octets.

## Vérification de la géométrie

`distance` approxime la distance de contact par la grande composante plus la moitié de la petite. `chase` ralentit les diagonales et borne le pas par axe. `centered` vérifie un carré central dans une cellule. Faire le test de collision après `slide`, vérifier la nouvelle cellule puis déplacer l'occupant et ses coordonnées ensemble. Un objet masqué conserve sa position, son identifiant et sa santé. Le test `audit` du programme d'exemple compare la cellule de chaque ennemi avec les coordonnées enregistrées dans sa fiche, à chaque vue contrôlée.

## Portes et obstacles mobiles

Le type `gate::Gate` relie les deux faces d'une arête valide de la grille. Les champs `front` et `back` sont des offsets en octets, relatifs au début de la grille. `new` refuse les coins qui débouchent hors carte, ainsi que les octets réservés aux objets. Conserver un état par porte en mouvement.

```rust
use ir68_fps::gate::Gate;
let mut gate = Gate::new(0).unwrap();
assert_eq!(gate.back, 514);
let opening = [34, 56, 58, 32];
let mut front = 31u8;
let mut back = 30u8;
while let Some((frame, done)) = gate.advance(&opening, 2) {
    front = Gate::replace(front, frame);
    back = Gate::replace(back, frame);
    if done { break; }
}
assert_eq!((front, back), (33, 32));
```

En jeu, appeler `advance` une seule fois par vue simulée. La durée est un nombre de vues par image intermédiaire, avec un minimum de un. Seuls les bits 1 à 5 de chaque face sont remplacés. Vérifier les deux faces avant l'écriture si un script a pu intervenir. Les fonctions `lift_panel` et `split_panel` calculent la coordonnée de texture du panneau levé ou séparé. Pour deux vantaux symétriques, choisir une largeur paire. En dehors de l'intervalle le cadre reste fixe. Un résultat `None` désigne la partie transparente.

L'exemple `port/citadel/aperture.rs` utilise une deuxième projection de 32 rayons pairs lors d'une ouverture. Le moteur réserve les 256 octets de résultats à la suite des 512 octets de la vue principale. Après le tri des objets, il réemploie le tampon de tri pour les directions. Il rend temporairement traversable la face avant pour cette seconde projection, puis rétablit les octets avant la présentation et la prochaine simulation. Le pilote de test lit la carte une fois cette opération terminée. En présence de plusieurs lecteurs, prévoir un accès exclusif à la grille pendant ce passage.

Le second plan occupe de zéro à onze colonnes de 15 pixels. Avec des objets au premier plan, ce plafond tombe à sept. Pour une très grande ouverture, seul le centre bénéficie de cette seconde projection. Les bords peuvent laisser voir le plan de sol et de plafond. Le total de 95 colonnes est conservé en partageant les onze emplacements entre les objets et le second plan. Les tirs continuent de tester la profondeur de la première surface tant que la porte n'est pas entièrement ouverte.

Pour un corps solide, `approaching(from, to, body, clearance)` utilise les centres Q8 et la distance approchée du moteur. Il refuse de réduire la distance à l'intérieur de la marge. Un recul reste possible même après un chevauchement initial. L'appelant vérifie aussi les murs et les autres occupants, y compris les voisins proches.

## Itinéraires pondérés sur le PC

`navigation::Routes` est compilé uniquement pour l'hôte. Cette recherche de Dijkstra accepte des arêtes à sens unique, des coûts de traversée et un changement de destination lors d'une téléportation. Les tableaux et la file de priorité ne sont pas alloués sur la Neo Geo.

```rust
use ir68_fps::navigation::Routes;
let paths = Routes::explore(0, |from, side, next| {
    if from == 0 && side == 0 { return Some((500, 2)); }
    if next == 1 { return None; }
    Some((next, 1))
});
let step = paths.path(500).unwrap()[0];
assert_eq!((step.through, step.to), (64, 500));
```

Le coût d'une traversée doit être strictement positif. Les destinations hors de la grille sont ignorées. Relancer la recherche après chaque changement de carte, de serrure ou de passage. La décision sur les interrupteurs à activer reste propre au jeu. Un trajet calculé ne garantit ni la survie du joueur ni le franchissement des obstacles avec la manette.

## Combat et projectiles sur grille

`combat::FirePolicy` regroupe deux distances d'ajustement et un seuil de tir à longue distance. Les distances du jeu et ces deux réglages doivent utiliser la même unité. Le tirage est réduit à 13 bits. `combat::roll` prend une graine de 16 bits par simulation. Elle se conserve entre les appels. Un même état et les mêmes entrées donnent la même suite de décisions.

`combat::advance(pose, poses, previous, now)` fait avancer la préparation d'un tir. Numéroter les poses à partir de 1 et conserver le dernier instant de visibilité. Après une interruption ou la dernière pose, la fonction renvoie 0. Le passage du compteur de 65 535 à 0 compte pour un seul pas. Le jeu reste responsable du test de visibilité et du déclenchement de la première pose.

`combat::damage(mask, class, power)` applique un masque de vulnérabilité. `combat::remaining(hp, hit)` renvoie `Some(0)` si la réserve tombe exactement à zéro. Seul un dépassement produit `None`. `combat::loot` accepte un seuil sur 256 et une option qui exige un second succès.

`ballistic::Shot` occupe dix octets. Ses coordonnées sont en Q8, avec 256 unités par case, de 0 à 16 383. Le moteur hôte choisit la taille du tableau, la durée de vie et le sens des identifiants. `velocity` fixe le vecteur au moment de la visée, avec une limite de 64 ou 96 unités par axe. Le calcul entier arrondit vers zéro. Les points confondus ou hors grille renvoient le vecteur nul. Ignorer ces tirs au lancement.

```rust
use ir68_fps::ballistic::{velocity, Shot};
let map = [[0u8; 8]; 4096];
let (dx, dy) = velocity((128, 128), (384, 128), false);
let mut b = Shot { x: 128, y: 128, dx, dy, kind: 1, life: 4 };
for _ in 0..4 {
    assert!(b.step(&map));
}
assert!(b.overlaps(384, 128, 1));
assert!(!b.step(&map));
```

`step` fait avancer le projectile en ligne droite, sans glissement le long d'un mur. `travel` refuse les pas supérieurs à 127 par axe et les sorties de grille. Lors du franchissement de deux arêtes, les produits croisés déterminent laquelle est rencontrée en premier. Dans un coin exact, les deux chemins doivent être libres. Tester le contact après chaque pas accepté, y compris le dernier, avant de recycler la place. `overlaps` teste un carré ouvert centré sur le trait. Pour des cibles plus petites que la moitié d'un pas, subdiviser le mouvement ou ajouter une intersection sur segment. Les colonnes et les acteurs restent à la charge de l'appelant.

L'exemple Citadel réserve six places en RAM, soit 60 octets pour les trajectoires. Les tirs entrent dans le tri de profondeur et dans le budget existant des objets. Le tampon temporaire à `0x10d200` doit alors recevoir 134 entrées de 16 octets, soit 2 144 octets. Les tirs et les objets visibles peuvent se disputer la même colonne. La limite matérielle de la scène reste de 95 colonnes. Les tirs se déplacent même lorsqu'ils quittent le champ de vision.

## Sortie d'une colonne après une téléportation

Quand la cible de téléportation se trouve au centre d'un obstacle carré, un petit pas peut rester entièrement dans l'obstacle. Le refus systématique du pas y enfermerait le joueur. Après la collision avec les murs, si la nouvelle position est toujours dans le carré solide, appeler `escaping_column(from, to, half)` en Q8. La fonction autorise seulement les pas qui augmentent la distance au centre sur l'axe de dégagement, sans traverser le centre sur cet axe. Les deux positions doivent être dans la même case et l'ancienne position doit déjà se trouver dans le carré. Vérifier séparément les acteurs mobiles. Dans Citadel la demi-largeur vaut 52. Le premier pas de 32 unités peut ainsi sortir le joueur du centre. Le second le fait quitter le carré et les règles normales interdisent d'y revenir.

Après le banc des itinéraires alternatifs, lancer `python3 port/citadel/escape.py tmp/ir68_fps alternatives`. Le script identifie les téléporteurs dont la destination est occupée dans les cartes d'origine, puis vérifie la sortie dans les coordonnées de jeu effectivement observées sur la console émulée.

## Progression et reprise en RAM

`progress::Loadout<N>` regroupe l'énergie, l'arme sélectionnée, le masque des armes débloquées, le nombre de pièces de mission et les réserves. Les champs sont des mots de 16 bits. La taille est de `8 + 2*N` octets. L'emplacement zéro désigne les mains vides. Les indices d'armes vont de 1 à 15 au maximum et doivent être strictement inférieurs à `N`. L'indice est aussi le numéro du bit dans le masque. Une arme non possédée ne peut pas être activée lors du chargement.

```rust
use ir68_fps::progress::{Loadout, single_part};
let entry = Loadout::enter(505, 500, 2, 0b110, 1, [0, 4, 12]);
assert_eq!(entry.health, 500);
assert_eq!(entry.ammo(), 12);
let pieces = single_part(entry.parts, 6);
assert_eq!(pieces, 2);
```

Créer une copie à l'arrivée, avant la première interaction. Utiliser une seconde copie pour la partie en cours. Si le joueur recommence, recharger la carte et restaurer l'entrée par valeur. Recalculer l'affichage des munitions depuis `ammo()`. Les clés locales, portes, dégâts des objets, projectiles et adversaires ne sont pas inclus. Au passage au niveau suivant, construire une nouvelle entrée avec les réserves restantes et le plafond d'énergie choisi. La sauvegarde en RAM disparaît à l'extinction.

`single_part(entry.parts, required)` borne l'incrément à une seule pièce par niveau lorsque le paramètre est la valeur enregistrée à l'entrée. L'importeur doit vérifier l'hypothèse d'une pièce au maximum par carte. Les niveaux à plusieurs objectifs indépendants nécessitent une autre représentation.

## Sélection stable des objets proches

`rank::retain` maintient un tableau trié de taille fixe. L'appelant initialise le compteur à zéro à chaque nouvelle vue, puis présente les candidats dans leur ordre naturel. Un identifiant peut être un indice dans une réserve de points projetés. Le tri déplace seulement des entrées de quatre octets. La profondeur non signée occupe le mot haut et l'identifiant le mot bas. En cas d'égalité, le premier candidat conserve sa priorité, quel que soit son identifiant.

```rust
use ir68_fps::rank::{Ranked, retain};
let mut slots = [Ranked::default(); 2];
let mut count = 0;
for (distance, id) in [(7, 9), (7, 2), (4, 3)] {
    retain(&mut slots, &mut count, distance, id);
}
assert_eq!(count, 2);
assert_eq!((slots[0].id(), slots[1].id()), (3, 9));
```

Le retour indique que le candidat a été retenu à cet instant. Un candidat plus proche peut ensuite l'évincer. Parcourir uniquement les entrées avant le compteur. Le contenu résiduel au-delà du compteur n'a pas de sens. Une capacité nulle refuse tous les candidats.

## Rotation Q12 et préparation des sprites

La grille et la base de caméra sont des modules Rust à inclure une fois dans l'unité finale afin que le compilateur voie leur corps. Depuis un programme dans un sous-dossier de `port`, déclarer par exemple

```rust
#[path = "../ir68_fps/basis.rs"]
mod basis;
#[path = "../ir68_fps/strip.rs"]
mod strip;

fn project(dx: i16, dy: i16, cos_q12: i16, sin_q12: i16) -> Option<[i32; 3]> {
    let v = basis::rotate(dx, dy, cos_q12, sin_q12);
    if v.depth <= 40 { return None; }
    Some(v.projection())
}
```

`dx` et `dy` sont des écarts en Q8. Les coefficients sont des sinus et cosinus signés en Q12, de −4 096 à 4 096. Le seuil 40 est celui de l'exemple. `rotate` rend une profondeur et une coordonnée latérale signées de 16 bits. Chaque produit est décalé séparément de douze bits avant la somme ou la différence. Les deux mots rebouclent modulo 65 536. `projection` prépare les trois composantes pour `ir68_3d::projection_batch::project_many::<160,112>`, avec focale 208 et demi-hauteur de référence 128. Si l'application ne demande que la profondeur d'une entrée, `camera_depth` reste disponible.

`basis68.py` sélectionne la routine MC68000 de 62 octets uniquement si le corps Rust, les quatre références à `__mulsi3` et leurs positions sont reconnus. Une forme inconnue conserve le code Rust. Avant remplacement, le compilateur exécute les deux variantes sur 550 cas, contrôle le résultat entier indépendant, les registres préservés, la pile et le gain de cycles. `ir68_fps_strip32` calcule la case de départ une fois pour 32 rayons. Les registres de direction contiennent l'index de face et le déplacement signé sur deux demi-mots distincts. Un test rapide traite les arêtes nulles. Les autres codes gardent le contrôle complet du passage. Les 2 816 rayons de compilation incluent des positions hors carte. `IR68_FPS_GENERIC=1` désactive les deux optimisations pour le banc de référence.

### Calculer les indices à la compilation

```rust
use ir68_fps::lookup::{atlas, bands, Frame, SIZES};
static VARIANTS: [Frame; 129] = atlas(&SIZES);
static COLUMN: [u8; 320] = bands(64);
let requested = 22usize;
let sprite = VARIANTS[requested.min(128)];
assert_eq!(sprite.pixels, 24);
assert_eq!(COLUMN[319], 63);
```

Le générateur d'images et le moteur doivent utiliser la même liste de tailles strictement croissantes de 1 à 255 pixels. Le choix au milieu de deux tailles privilégie la plus grande. Chaque `Frame` indique le premier numéro de tuile relatif, la taille en pixels et le nombre de tuiles de 16 par côté. Les tuiles d'une variante carrée doivent rester contiguës. Pour une table complète, prévoir une entrée pour la taille zéro puis une par pixel jusqu'à la plus grande taille. Dans cet exemple, les tables occupent 516 et 320 octets de données. Le code de la ROM peut diminuer en contrepartie. `bands` exige une largeur de 1 à 65 535 pixels et 1 à 256 bandes. Vérifier les coordonnées avant d'indexer.

### Détours pour ramasser un objet

`navigation::round_trip(origin, limit, edge, target)` sert au développement sur PC. Il recherche en largeur une cible à une distance maximale de `limit` pas à l'aller. Pour chaque traversée, il valide l'aller et le retour avec le prédicat `edge(départ, face, arrivée)`. La fonction renvoie les pas aller puis retour, ou `None`. Écarter les interrupteurs, téléporteurs et actions qui modifient l'état sur le trajet. L'exemple `citadel/explore.rs` relit les changements de murs, limite l'excursion à trois cases et rejoue la totalité des commandes après chaque planification. Un itinéraire ainsi validé ne prédit pas les déplacements des adversaires.

## Rotation et sélection groupées sur 68000

Pour un jeu utilisant la projection de `basis::View`, le module `nearest.rs` combine le calcul de profondeur, le contrôle du champ et le classement stable. Il exploite `rank::retain` et les produits signés de `ir68_3d`. Dans le module qui porte les appels, rendre `rank` visible puis inclure le point d'entrée une fois dans le programme, afin que le compilateur voie son corps et ses relocalisations.

```rust
use ir68_fps::rank;
#[path = "../ir68_fps/nearest.rs"]
mod nearest;

let mut points = [[0i16; 2]; 134];
points[0] = [768, 64];
points[1] = [256, 0];
let mut xs = [0i32; 134];
let mut order = [rank::Ranked::default(); 12];
let n = nearest::ir68_fps_nearest(&points, &mut order, &mut xs, 2, 4096, 0);
assert_eq!(n, 2);
assert_eq!(order[0].id(), 1);
for r in &order[..n as usize] {
    let point = [xs[r.id() as usize], 26624, (r.depth() as i32) << 8];
    // Écrire point dans le lot de project_many.
}
```

Les entrées sont les déplacements signés en Q8 par rapport au joueur. Les deux derniers paramètres sont le cosinus et le sinus en Q12. Initialiser les tampons avant le premier appel. Leur contenu peut être réutilisé sans remise à zéro. Réserver 536 octets pour les couples, 536 pour les abscisses et 48 pour le classement. Sur une cible à faible pile, placer ces tableaux dans une zone de travail dédiée. Seuls les `n` premiers rangs et les abscisses désignées par leurs indices font foi. Le compte d'entrée est plafonné à 134. En cas d'égalité, l'ordre initial tranche, même au dernier rang. Conserver les références aux entités séparément jusqu'à cette étape.

Chaque produit Q12 est décalé avant l'addition ou la soustraction. Pour reproduire la caméra de ce profil, écarter les profondeurs inférieures ou égales à 40, puis appliquer `abs((latéral × 208) >> 7) < profondeur + 96`. L'arithmétique sur les mots est enveloppante. Limiter les déplacements au domaine d'une carte 64 × 64 et les coefficients aux valeurs trigonométriques Q12. Pour une autre focale, un autre plan proche ou une autre capacité, employer `basis::rotate` et `rank::retain` séparément.

Le compilateur vérifie le corps Rust et les cinq appels de multiplication avant de sélectionner la spécialisation. Sur 216 lots déterministes, il compare le code Rust 68000 et sa version accélérée à un tri complet indépendant. Le contrôle porte aussi sur les abscisses écrites avant éviction, les sentinelles mémoire, le retour et les registres préservés. `IR68_FPS_GENERIC=1` conserve le corps Rust pour les essais différentiels.

## Classer des détours sur le poste de développement

`navigation::best_round_trip(origin, limit, edge, score)` reprend les conditions de retour de `round_trip`. La fonction `score(case, distance_aller) -> u16` compare les gains de toutes les cases accessibles dans le rayon. Renvoyer zéro pour ignorer une destination et `u16::MAX` pour arrêter la recherche. À score égal, la première case atteinte en largeur est retenue. Un exemple de score est `gain.saturating_sub(steps.saturating_mul(2))`. Le double du nombre de pas représente l'aller et le retour. Le jeu reste responsable des règles de franchissement dans les deux sens et des effets des objets collectés.

## Choisir une arme dans un équipement

`progress::cycle::<N>(selected, unlocked, reverse)` fait défiler les emplacements du joueur. Le bit `i` du masque correspond à l'arme `i`. Les mains vides occupent la position 0 et restent accessibles. Le nombre d'emplacements comprend cette position. Un indice hors plage ramène à zéro. Le masque limite le total à 16. L'appelant lit ensuite le stock à l'indice retourné, même si ce stock est nul. La fonction ne prélève aucune munition.

```rust
let mask = (1 << 2) | (1 << 5);
assert_eq!(ir68_fps::progress::cycle::<7>(2, mask, false), 5);
assert_eq!(ir68_fps::progress::cycle::<7>(0, mask, true), 5);
```

## Anticiper un tir rectiligne

`dodge::choose` simule plusieurs mouvements candidats en coordonnées Q8. La fonction conserve la première proposition tant qu'elle est sûre. Elle renvoie `None` quand la liste est vide ou que l'origine sort de la carte. Pour chaque commande, la fonction de rappel reçoit l'indice, le numéro du pas à partir de 1 et la position précédente. Elle doit rendre une position déjà corrigée pour la collision du personnage. Utiliser `slide` puis vérifier les obstacles propres au jeu. Les menaces utilisent `ballistic::Shot::step`, avec le même arrêt aux murs et aux angles que dans le moteur. `delay` diffère le premier déplacement du tir du nombre de pas indiqué. Une distance strictement inférieure au rayon sur les deux axes déclenche un contact. Une valeur `impact` nulle indique que la trajectoire est libre sur l'horizon demandé.

```rust
use ir68_fps::{ballistic::Shot, dodge::{Threat, choose}, slide};
let map = [[0u8; 8]; 4096];
let danger = [Threat {
    shot: Shot { x: 640, y: 384, dx: -64, dy: 0, life: 4, kind: 132 },
    delay: 0,
}];
let moves = [(0, 0), (0, 32), (0, -32)];
let plan = choose(&map, (384, 384), &danger, moves.len(), 5, 62,
    |i, _, (x, y)| slide(&map, x, y, moves[i].0, moves[i].1, 55)).unwrap();
assert_eq!(plan.index, 1);
assert_eq!(plan.impact, 0);
```

Si aucun mouvement n'évite toutes les menaces, la fonction retarde le premier contact puis favorise la plus grande marge. Les égalités conservent l'ordre des commandes. Elle ne modifie ni la carte ni les tirs. Son coût maximal est proportionnel au produit du nombre de décisions, de la durée et du nombre de menaces. Une copie de la liste de menaces est conservée pendant chaque simulation. Garder ces bornes petites sur 68000. L'exemple Citadel exécute la recherche sur le poste de test, en dehors du budget de la console.

## Reprendre un niveau sans écriture sur la carte mémoire

`resume.rs` est un format de reprise manuel pour `progress::Loadout<7>`. Il fonctionne en `no_std`. Il réserve l'emplacement zéro aux mains vides et les six suivants aux armes. La mémoire d'entrée du niveau suffit. Les coordonnées, les clés de la carte courante et les événements de la partie restent en dehors du code.

```rust
use ir68_fps::{progress::Loadout, resume};

let equipment = Loadout::enter(220, 500, 6, 126, 5, [0,20,31,33,0,0,7]);
let mut code = [0u8;20];
assert!(resume::write(19, &equipment, &mut code));
let mut level = 0;
let mut copy = Loadout::enter(1, 500, 0, 0, 0, [0;7]);
assert!(resume::read(&code, &mut level, &mut copy));
assert_eq!(level, 19);
assert_eq!(copy, equipment);
assert_eq!(&code.map(|i| resume::ALPHABET[i as usize]), b"M8WGFZ2N2Z33222229D2");
```

Pour afficher un code valide, traduire les indices de `Code` dans `ALPHABET`. Les chiffres 0 et 1 et les lettres I et O sont exclus. L'interface peut utiliser `Editor`, 24 octets en RAM. `move_by(dx,dy)` déplace le curseur sur huit colonnes et quatre lignes avec retour circulaire. `add` écrit la sélection tant que moins de vingt cases sont occupées. `back` efface le dernier symbole et replace le curseur dessus. La saisie se termine lorsque `used == 20`. Les boutons restent au choix du jeu. Avant de redémarrer, décoder dans des variables temporaires et contrôler les règles du scénario. `read` laisse les sorties intactes en cas d'erreur. Si `write` échoue, ignorer le contenu du tampon de sortie.

| Indices à partir de zéro | Signification |
| --- | --- |
| 0 | Indice de carte, 0 à 31 |
| 1 et 2 | Santé, 1 à 1 023 |
| 3 | Marque de format 8 plus arme sélectionnée, 0 à 6 |
| 4 | 0 à 7 objets de mission et bit de possession de la sixième arme au poids 8 |
| 5 | Cinq autres droits de possession |
| 6 à 17 | Six quantités de 0 à 1 023, poids fort en premier |
| 18 et 19 | Somme et somme cumulée des dix-huit premiers symboles, chacune modulo 32 |

Les sommes détectent toute substitution isolée et toute permutation de deux symboles adjacents différents. Plusieurs erreurs simultanées peuvent se compenser. Cette vérification sert à la saisie manuelle. Les limites de stock et le nombre possible de pièces dans chaque carte restent à la charge du jeu. Le format ne sauvegarde aucun état de niveau en cours et ne fournit aucune garantie d'authenticité.

Les six lectures de réserves utilisent des paires d'indices constants. Sur le backend m68k de l'atelier, la boucle sur une destination locale n'émettait qu'une écriture au même emplacement de pile à chaque itération. Un essai réel du niveau 20 a révélé six réserves fausses malgré les tests hôtes. Le nouveau contrôle sur console compare tous les champs de l'entrée, puis le texte rendu par le FIX sur chacune des 21 cartes. Toute extension du format doit conserver ces deux contrôles.

## Salves sur une vue déjà projetée

Le module Rust `burst` sépare la répartition des trajectoires, l'occultation par le mur et la conséquence d'un impact. Le jeu reste maître de la quantité de munitions consommées et du tirage aléatoire. Le coût de collision est au plus le nombre de candidats multiplié par trois comparaisons de voies, sans division ni calcul de perspective supplémentaire.

```rust
use ir68_fps::burst::{Burst, Lane, count};

let mut b = Burst::default();
b.reset(3, 2500);
b.rays = [Lane { x: 140, wall: 401 }, Lane { x: 160, wall: 2800 },
          Lane { x: 175, wall: 300 }];
assert_eq!(count(b.take(160,20,300)), 1);
assert_eq!(count(b.take(141,20,400)), 1);
assert_eq!(b.take(175,4,500), 0);
```

`reset` active de zéro à trois voies. L'appelant renseigne chaque voie active à chaque nouveau tir. La position horizontale est donnée en pixels et la distance du mur dans la même unité que la profondeur de la cible. Parcourir les objets **du plus proche au plus éloigné**. Les coordonnées du tir et des objets et la profondeur des murs doivent provenir de la même vue. Le rayon d'une cible est exclusif. Le mur est prioritaire à profondeur égale. La portée maximale est incluse. `take` renvoie les bits des voies qui s'arrêtent ici, y compris si l'obstacle ne peut pas subir de dégâts. `count` donne le nombre d'impacts de ce masque. Le parcours peut s'arrêter dès que `free == 0`.

`angle8` interprète les trois bits hauts de l'octet bas du tirage comme un décalage signé de −4 à +3 pas sur un tour de 256. Ce choix reproduit la distribution lue dans la routine de tir Amiga. Il reste possible de donner directement les abscisses des voies pour d'autres jeux. Un jeu dont la focale est de 208 pixels peut approximer l'abscisse par `centre + 5 × angle8(tirage)` dans ce petit intervalle. Si la focale change, recalculer la table des abscisses.

L'algorithme de collision utilise une approximation en espace écran. Il dépend des objets déjà retenus pour la vue, des dimensions de leurs zones de collision et de l'échantillonnage des murs. Il ne couvre ni les objets hors champ ni les candidats rejetés par le budget de projection. Le tirage peut provenir de `combat::roll` avec un état indépendant de celui des ennemis, pour que le nombre de rayons n'influence pas les décisions d'IA.

## Sol et plafond en perspective sur Neo Geo

Le module `ir68_fps::planes` sépare trois opérations. Le générateur prépare les tuiles d'une vue. Le jeu sélectionne la vue à partir de l'angle et du déplacement. Le pilote écrit les numéros de tuiles dans les colonnes de sprites de la page masquée. Aucun tampon de pixels n'est nécessaire sur la console.

```rust
use ir68_fps::planes::{Layout, shared_banks};

// 8 thèmes, 16 directions, 4 phases, 20 colonnes de 14 tuiles visibles.
const P: Layout = Layout::new(360448, 8, 16, 4, 20, 14);
const OBJECTS: [[u16; 64]; 8] = shared_banks(24, 44);
assert_eq!(P.end(), 524288);
assert_eq!(P.pitch(), 16);
let key = P.key(16, 64);
let first = P.start(2, key);
assert_eq!(first + 7 * P.pitch(), P.column(2, 1, 1, 7));
assert_eq!(OBJECTS[0][24], OBJECTS[7][24]);
assert_ne!(OBJECTS[0][23], OBJECTS[7][23]);
```

### Choisir une disposition

- `Layout::new(base, thèmes, azimuts, phases, colonnes, hauteur)` prend l'adresse de départ en **tuiles de 128 octets**, une hauteur en tuiles et deux nombres de variantes en puissances de deux. Une direction et une phase sont autorisées. Le produit des deux doit tenir sur 16 bits. Le constructeur refuse une adresse non alignée, un domaine vide, une hauteur supérieure à 32 ou un dépassement de la C-ROM de 524 288 tuiles. Déclarer une constante pour faire remonter les erreurs à la compilation.
- `pitch()` arrondit la hauteur à la puissance de deux supérieure. Dans l'exemple, deux tuiles restent libres après les quatorze lignes de chaque colonne. Aucune colonne ne peut franchir une frontière de 65 536 tuiles. Le pilote peut calculer l'attribut haut une seule fois par colonne. Le début de la colonne suivante peut changer de banque.
- Le constructeur ne réserve pas de sprites pour le reste de la scène. Additionner les colonnes des plans, des parois et des objets et vérifier le budget par ligne dans le moteur. `end()` est la première tuile libre, borne exclusive, à comparer avec la région graphique suivante.
- Au chargement, invalider une clé pour **chaque page vidéo**. Pendant la partie, appeler `key(angle, progression)`. Un tour et un cycle de texture font chacun 256 pas. La direction est arrondie au secteur le plus proche, vers le suivant en cas d'égalité. La phase est tronquée. Le retour de 255 à zéro est circulaire. Le jeu décide si la progression représente une distance effectivement parcourue, un déplacement signé ou un compteur d'animation.
- Côté PC, `column(thème, azimut, phase, colonne)` vérifie chaque indice. Côté console, `start(thème, clé)` est le chemin court. L'appelant doit avoir validé le thème et produit la clé avec la même disposition. L'adresse du bandeau suivant s'obtient en ajoutant `pitch()`. Les formes sont stockées dans l'ordre thème, direction, phase, colonne, ligne.
- Changer de thème impose d'invalider les clés même si l'angle ne change pas. Un déplacement latéral et une rotation ne sont pas équivalents. Pour un sol fixé au monde, définir les phases à partir des deux coordonnées de la caméra dans le générateur et dans le jeu. Le modèle à un seul axe de Citadel économise de la ROM et accepte du glissement en pas de côté.

### Mutualiser les graphismes identiques

`shared_banks::<T,N>(premier, après)` prépare les numéros de blocs de N objets sur T thèmes. La plage commune est semi-ouverte. Les objets variables sont rangés par thème puis viennent les objets partagés. Chaque objet conserve sa palette locale. Pour 64 objets dont 20 communs sur huit thèmes, il reste 372 blocs au lieu de 512. À 256 tuiles par bloc, cela libère **35 840 tuiles, soit 4,375 Mio**.

Le choix d'une plage est un engagement du générateur de données. Le module ne lit pas les pixels. Pour chaque thème après le premier, encoder les dessins **avec la palette de ce thème** et comparer les 128 octets de chaque tuile commune avec le bloc existant. Refuser la construction dès le premier écart. Vérifier aussi les tuiles transparentes et les marges si les dimensions sont variables. Le banc de Citadel relit les 512 blocs d'origine et toutes les variantes de sol communes aux deux formats.

## Instruments animés avec les tuiles FIX

Le module `ir68_fps::dial` prépare un cadran à plusieurs orientations. Une aiguille calculée sur le PC pendant la création de la ROM libère le 68000 des opérations de tracé. En jeu, seules les références de tuiles d'une orientation nouvelle sont écrites. Le cadran ne consomme aucun sprite de la scène.

```rust
use ir68_fps::dial::{Dial, needle};
const D: Dial = Dial::new(256, 64, 4, 4);
let mut image = [0u8; 32*32];
assert!(needle(&mut image, 32, (16,14), (16,3), 1));
assert_eq!(D.tile(64), 256 + 16*16);
assert_eq!(D.end(), 1280);
```

`Dial::new` reçoit la première tuile, le nombre d'images, la largeur puis la hauteur en tuiles de 8 × 8 pixels. La disposition est contiguë, par image puis par colonne puis par ligne. Le constructeur impose une puissance de deux entre 1 et 256 et une fin exclusive comprise dans les 4 096 tuiles adressables. Il appartient au jeu de vérifier la capacité réelle de sa banque FIX et les autres réservations. Une image de 32 × 32 occupe 16 tuiles, soit 512 octets. Soixante-quatre orientations occupent 32 Kio.

La fonction `needle` écrit dans une image linéaire d'indices de couleur et inclut les deux extrémités. Elle refuse les points hors champ et les dimensions incohérentes, sans modifier l'image. Le choix de l'angle zéro, du sens positif, de la longueur et de la couleur appartient au jeu. Une image FIX admet des indices de 0 à 15, zéro étant transparent. Convertir ensuite les tuiles avec `ir68_3d::tiles::fix`.

`tile(angle)` prend l'angle sur un tour de 256 pas, arrondit à l'image la plus proche et renvoie la première tuile, sans le numéro de palette. Mémoriser cette valeur pour ne pas réécrire un cadran immobile. Invalider cette mémoire après effacement du plan FIX, retour de pause, changement de niveau ou de banque, même si le cap est inchangé. Pour conserver les détails du décor autour de l'aiguille, intégrer ce décor au générateur d'images.

## Explorer une grille sans déplacer le joueur

Les modules `survey` et `triggers` n'utilisent ni allocation dynamique ni accès aux registres vidéo. Ils fonctionnent indépendamment du moteur de projection. Le premier sert aux plans de donjon et aux écrans de choix de position. Le second permet de chercher les actions associées à une case ou à une face.

### Pointeur et fenêtre

`Cursor` conserve les coordonnées entières du pointeur et la répétition de la manette dans huit octets. L'origine de la fenêtre tient dans deux autres mots. À l'ouverture du plan, convertir la position Q8 en cases puis utiliser `u16::MAX` pour demander le centrage initial. L'axe Y croît vers le nord.

```rust
use ir68_fps::survey::{Cursor, window};
let mut c = Cursor::center(7, 3);
let mut west = window(c.x, u16::MAX, 35, 64);
let mut south = window(c.y, u16::MAX, 21, 64);
assert!(c.move_by(1, 0, true, 600, [63, 63], [15, 5]));
west = window(c.x, west, 35, 64);
south = window(c.y, south, 21, 64);
assert_eq!((c.x, c.y, west, south), (8, 3, 0, 0));
```

Passer les déplacements signés demandés à chaque appel, y compris au repos. `pressed` correspond à un nouveau front. Une direction déjà maintenue en ouvrant le plan ne lance donc aucun déplacement. Le quatrième argument est la date en rafraîchissements sur 16 bits, avec retour à zéro. Le premier couple contient les coordonnées maximales incluses. Le second règle le délai initial puis la répétition en rafraîchissements, avec des valeurs non nulles. La prise en compte du maintien est limitée à un mouvement par appel.

`window(position, origine, largeur, taille)` demande des dimensions positives et une position dans la carte. Tant que la case reste visible, conserver l'origine et redessiner uniquement les deux cases concernées. Après franchissement du bord, recopier toute la fenêtre. Si la fenêtre dépasse le monde, le programme appelant doit masquer les cases hors grille. Pour un plan de 21 lignes, convertir une ordonnée en ligne par `20 + south - y`. `octant` arrondit une direction en 256 unités par tour vers huit directions, zéro à l'est, sens antihoraire.

### Index des commandes

`triggers::find(entries, key, reverse)` fait une recherche dichotomique dans une tranche de `[u16; 4]` triée par clé croissante. Enregistrer pour chaque clé le début du bloc aller, le début du bloc retour et la fin exclusive dans la même unité. La valeur zéro signale une action absente. La fin doit tenir sur 16 bits. L'appelant contrôle les adresses du conteneur et les longueurs des commandes lors de l'import. Un début égal ou postérieur à la fin donne zéro. Pour plusieurs listes de même clé, le producteur choisit explicitement laquelle conserver.

```rust
use ir68_fps::triggers::find;
let actions = [[12, 40, 0, 48], [31, 52, 60, 68]];
assert_eq!(find(&actions, 31, true), 60);
assert_eq!(find(&actions, 12, true), 0);
assert_eq!(find(&actions, 18, false), 0);
```

Un enregistrement occupe huit octets de ROM. Il faut au plus sept comparaisons de clés pour 98 enregistrements. Ce nombre ne tient pas compte du coût de lecture de la commande et de son exécution. Le code de préparation spécifique dans `citadel/triggers.rs` fournit un exemple avec vérification exhaustive aller et retour. Ne jamais appeler une action pour en lire l'intitulé. Le jeu sépare la lecture des métadonnées et la modification de la carte.

## Visée et provenance d'un impact

`reticle::Bearing` garde quatre octets de direction dans le repère du monde. Lorsqu'un dégât est confirmé, utiliser `from_points` avec deux positions sur la grille Q8, ou `incoming` avec la vitesse d'un projectile rectiligne. L'appelant détermine la durée et les priorités. Il reste responsable de désactiver l'indication quand cette durée est écoulée.

```rust
use ir68_fps::reticle::{Bearing, shape};
let shooter = Bearing::from_points((512,512), (768,512));
assert_eq!(shooter.sector(4096,0),1); // devant, regard est
assert_eq!(shooter.sector(0,4096),3); // à droite, regard nord
let missile = Bearing::incoming(-64,0);
assert_eq!(missile.sector(4096,0),1);
assert_eq!(shape(true, false, true, false),2);
```

Le sinus et le cosinus utilisent 4096 pour l'unité, le nord est dans les Y positifs. Le secteur 0 signifie qu'il n'y a pas de direction. Les secteurs 1 à 8 commencent devant le joueur et tournent dans le sens horaire. La comparaison entre les composantes utilise 106/256 pour approcher la tangente de 22,5 degrés. Une égalité va à la diagonale. Le calcul reprend les produits signés de `ir68_3d::fixed`. Une composante négative est arrondie vers le bas. Pour une vitesse de module inférieur à 256 sur chaque axe, une multiplication préalable par 64 limite la perte de précision. Les positions des points doivent rester dans la grille de 64 × 64 cases.

`shape(hit, kill, fired, empty)` renvoie les indices 0 repos, 1 tir, 2 impact, 3 élimination, 4 vide. L'ordre de priorité est élimination, impact, tir, réserve vide, repos. L'appelant peut changer le dessin et la palette associés à chaque indice. `RING` expose les douze coordonnées `(colonne, ligne, secteur)` du pourtour d'un carré de quatre tuiles de côté. Le centre de deux tuiles de côté est libre. Une transition efface l'ancien secteur et allume le nouveau. Citadel utilise les tuiles 4032 à 4051 pour le centre, 4052 à 4063 pour les bords. Réserver d'autres indices dans un projet qui les utilise déjà.

Le module ne choisit aucun adversaire, ne lit pas la carte et ne change aucun état du jeu. L'indice est relatif à la provenance du dommage au moment de la blessure. Il ne prédit pas la position actuelle du tireur. Pour un projectile dévié, la vitesse indique uniquement la direction du dernier tronçon.

## Parcourir les destinations d'un mécanisme

Le module `ir68_fps::links` sert au jeu et aux outils de diagnostic. Il n'alloue rien. On lui fournit des offsets en octets, relatifs au début du tableau de données. Le jeu reste responsable de la lecture des mots et de l'ordre des octets.

1. Trier les `triggers::Entry` par clé, résoudre les doublons et renseigner les quatre mots `[clé, aller, retour, fin_exclusive]`. L'offset zéro désigne une branche absente. La fin exclut le marqueur terminal. Le séparateur avant une branche retour occupe deux octets.
2. Chercher la clé avec `triggers::lookup`. Passer à `Span::from_entry` la branche choisie, la taille en octets de son en-tête et la longueur réelle des données. Dans Citadel un lecteur a deux octets d'en-tête. Le téléporteur, dont le bloc ne contient qu'un pointeur, se lit séparément.
3. Chaque commande occupe quatre octets. Vérifier `address(i) != 0` avant lecture. `Effect::decode` rejette un code dont l'octet bas a le bit de signe et une cible supérieure ou égale à la limite du terrain. Le programme appelant filtre ensuite les codes reconnus et valide la largeur de l'accès à la cible.
4. `span.cycle(i, true)` recule, `false` avance. Vérifier `is_empty` avant d'utiliser l'indice zéro. La recherche d'une clé coûte un nombre logarithmique de comparaisons. Une fois la branche connue, le passage à une autre commande se fait à coût constant.

```rust
use ir68_fps::{links::{Effect, Span}, triggers::lookup};

let index = [[50, 100, 110, 122]];
let e = lookup(&index, 50).unwrap();
let page = Span::from_entry(e, false, 0, 124);
assert_eq!(page.len(), 2);
assert_eq!(page.address(1), 104);
assert_eq!(page.address(page.cycle(1, false)), 100);
assert_eq!(page.address(2), 0);
assert_eq!(Effect::decode(0x0304, 99, 100).unwrap().value, 3);
assert!(Effect::decode(0x4a92, 0, 100).is_none());
```

Le générateur `port/citadel/triggers.rs` compare les deux branches de toutes les clés au parcours linéaire et exporte `links.csv`. Il vérifie la longueur de chaque séquence et borne le compteur du plan à deux chiffres. Au niveau 17, la clé 20097 se termine par le mot 0x4a92 avant 0xffff. Son octet bas est négatif selon la convention de la boucle de commandes Amiga. Garder ce mot comme destination produirait une action fantôme.

## Choisir une arme prête à tirer

`ir68_fps::progress::cycle_ready(selected, unlocked, &stock, reverse)` parcourt les emplacements 1 à 15 au maximum. La taille du tableau fixe également la borne. Chaque bit de `unlocked` indique une arme effectivement acquise. Posséder des munitions ne suffit pas. Le choix courant est examiné en dernier, après un tour complet. Une sélection invalide repart de zéro.

```rust
use ir68_fps::progress::cycle_ready;
let stock = [0u16, 0, 9, 0, 5, 0, 12];
let owned = (1 << 1) | (1 << 3) | (1 << 4) | (1 << 6);
assert_eq!(cycle_ready(1, owned, &stock, false), 4);
assert_eq!(cycle_ready(4, owned, &stock, true), 6);
assert_eq!(cycle_ready(6, owned, &[0; 7], false), 0);
```

Le résultat zéro signale une recherche infructueuse. Le code appelant décide s'il faut conserver la sélection, afficher une indication ou utiliser la mêlée. Dans Citadel l'arsenal garde la sélection actuelle et la commande de tir conserve la mêlée de secours. `cycle_ready` ne modifie ni le masque, ni les réserves, ni la sélection. `cycle` reste disponible pour accéder aux mains vides et aux armes déchargées.

Le test `ready_masks` compare le résultat à un parcours de référence pour les 128 masques de possession, 128 masques de disponibilité, sept positions et deux sens. Les tests de bord contrôlent aussi les tableaux vides, les indices invalides et le plafond de seize emplacements avec la mêlée.

## Répartir deux pages entre les retours verticaux

Le module [cadence](cadence.rs) est optionnel. Il sert aux moteurs qui alternent des pas de simulation de deux et trois retours verticaux. Le profil de référence utilise 264 lignes et 64 rayons. Il faut mesurer la marge du moteur avant de réutiliser son seuil de 189 lignes sur une autre scène.

Au premier retour vertical, si la page principale est prête, appeler `cadence::schedule(previous, presented, line)`. Passer la durée du **pas précédent**, 0 si sa dernière bascule a été annulée ou 1 si elle a eu lieu, puis la ligne où le calcul principal s'est terminé.

| Résultat | Action du moteur |
|---|---|
| `NOW` | Présenter la page prête. Une bascule annulée au pas précédent rend cette action prioritaire. |
| `IRQ` | Confier la bascule au retour vertical prévu et préparer les intersections en RAM. |
| `WAIT` | Conserver la principale prête et renoncer à la vue intermédiaire tardive du pas court. |

`cadence::release_tick(previous)` donne le retour vertical prévu pour la libération de la page, compté depuis le début du pas. Le moteur doit attendre la confirmation effective de la bascule avant toute écriture dans cette page en VRAM. Il doit aussi vérifier les axes avant de présenter une vue anticipée. Une vue devenue fausse peut être recalculée si le budget restant le permet. Cette opération ne doit jamais rejouer la simulation, les collisions ou les actions.

### Repérer les à-coups

Sur l'hôte, `Intervals` dans [frame_pacing.rs](tools/frame_pacing.rs) complète `Window`. Utiliser une instance par signal, par exemple une pour les pages présentées et une pour les changements de pixels. Appeler `observe` à chaque intervalle vidéo et `interrupt` lors d'une pause, d'une coupure ou d'un chargement. Les totaux sont conservés entre segments. L'intervalle incomplet est abandonné.

~~~rust
mod frame_pacing;
use frame_pacing::Intervals;

fn main() {
    let mut gaps = Intervals::default();
    for flip in [true, false, false, true] {
        gaps.observe(flip);
    }
    assert_eq!((gaps.samples, gaps.max_gap, gaps.over_two), (1, 3, 1));
    gaps.interrupt();
    assert_eq!(gaps.observe(true), None);
}
~~~

À 15 625 / 264 Hz, une image tous les deux balayages donne 29,59 images/s. Une fenêtre de 59 intervalles contenant 30 présentations satisfait le seuil moyen et peut encore contenir une attente de trois balayages, soit 50,69 ms. Rapporter séparément les fenêtres sous le seuil, les intervalles longs et les changements visibles. Une page identique peut être présentée pendant une immobilité.

Le seuil de 189 lignes est un réglage du profil P43. Pour un autre jeu, mesurer séparément le temps de préparation des intersections, le délai de libération de la page et la fin des écritures. Les fonctions de planification ne pilotent ni les interruptions ni la VRAM.

## Analyser la cadence sur hôte

`tools/frame_pacing.rs` est un module Rust pour les tests sur l'hôte. Il se compile séparément, sans coût dans la cartouche. La méthode `Window::push` reçoit une observation par intervalle vidéo. On lui indique si le compteur de simulation a progressé, si la position ou l'orientation a changé et si au moins un pixel affiché a changé. Elle renvoie les trois comptes dès que la fenêtre est pleine. Utiliser une nouvelle fenêtre à chaque coupure, changement de niveau ou chargement.

`Clock::NEO_GEO` représente la fréquence vidéo du banc sous forme d'une fraction exacte. `rate` calcule la moyenne sur une durée en rafraîchissements. `below` compare une cadence à un seuil entier en images par seconde sans arrondir. Les deux supposent une durée positive. Pour une console ayant une autre fréquence, renseigner `numerator` et `denominator`.

```rust
mod frame_pacing;
use frame_pacing::{Clock, Window};

fn main() {
    let mut window = Window::new(60);
    for i in 0..60 {
        let next = i % 3 == 0;
        if let Some(sample) = window.push(next, next, next) {
            assert_eq!(sample.changes, 20);
            assert!(Clock::NEO_GEO.below(sample.changes, 60, 20));
        }
    }
}
```

Vingt présentations sur 60 rafraîchissements durent 1,01376 seconde, soit 19,73 images/s. Le seuil strict de 20 images/s demande donc 21 changements sur cette fenêtre. Observer les deux valeurs évite de confondre régularité des calculs et animation à l'écran. Une scène immobile peut garder les mêmes pixels pendant plusieurs calculs.

### Lire une capture

Le programme `tools/pacing_csv.rs` lit sur son entrée standard une ligne par observation. L'en-tête est `level;refresh;tick;x;y;angle;changed`. Les sept colonnes sont des entiers non signés. La première vue de chaque segment est une référence avec `changed=0`. Les numéros de segment augmentent, les rafraîchissements sont consécutifs dans un segment et le compteur de pas reste constant ou avance de un. Dérouler les compteurs avant de les transmettre si leur largeur est limitée. Le programme s'arrête sur une discontinuité ou si le segment ne contient aucune fenêtre complète.

```sh
rustc --edition 2021 --test port/ir68_fps/tools/frame_pacing.rs -o "$TMPDIR/pacing-tests"
"$TMPDIR/pacing-tests"
rustc --edition 2021 -O port/ir68_fps/tools/pacing_csv.rs -o "$TMPDIR/pacing"
"$TMPDIR/pacing" 60 20 20 < trace.frames.csv > fenetres.csv
```

Les arguments sont la largeur de la fenêtre en rafraîchissements, le seuil en images/s et le nombre minimal de changements de pose pour classer une fenêtre comme mobile. Une rotation compte, tout comme un changement de coordonnées. Ce dernier critère n'impose aucune condition aux pixels. À zéro, toutes les fenêtres sont dans la catégorie mobile.

| Colonne | Lecture |
| --- | --- |
| `span`, `changes`, `rgb_fps` | Durée du segment, nombre de transitions visibles et moyenne pondérée par sa durée |
| `windows` | Nombre de fenêtres glissantes, recalculées à chaque rafraîchissement |
| `slow_ticks`, `slow_rgb` | Fenêtres où le moteur ou l'image passent sous le seuil |
| `moving`, `slow_moving` | Fenêtres classées mobiles et sous-ensemble passant sous le seuil de changements visibles |
| `min_moving`, `first_worst` | Plus petit nombre de changements dans une fenêtre mobile et premier intervalle de la première occurrence |
| `min_ticks` | Nombre minimal de pas du moteur dans toutes les fenêtres |
| `max_gap` | Plus grand intervalle entre changements, en tenant aussi compte des deux bords du segment |

Les fenêtres se recouvrent. Leur proportion ne donne ni un nombre d'arrêts, ni un taux de trames perdues. Pour retrouver un passage depuis `first_worst`, conserver aussi le rafraîchissement précédent afin de pouvoir comparer la première paire. Pour agréger plusieurs niveaux, appliquer `rate` aux sommes des changements et des durées.

## Envoyer 64 colonnes de mur à la Neo Geo

`wall64.rs` est un module de cartouche autonome, sans allocation. Il prend les 64 impacts déjà calculés par la grille et prépare 64 sprites consécutifs sur la page arrière. L'appelant garde le contrôle du lancer de rayons, de la caméra, des objets et de la permutation des pages. La routine n'utilise aucune donnée propre à Citadel.

Dans une cartouche voisine de `ir68_fps`, ajouter le module une seule fois à la racine. Le jeu doit lier `ir68_fps`. Voici un exemple avec vérification des données externes.

```rust
#[path = "../ir68_fps/wall64.rs"]
mod wall64;

use ir68_fps::Hit;
use wall64::{BandError, WallBand};

/// Réserver les emplacements 21 à 84 sur la page cachée.
/// Prendre le contrôle exclusif du port vidéo, pas VRAM à 1.
unsafe fn ecrire_murs(
    hits: &[Hit; 64],
    hauteurs: &mut [u16; 64],
    tailles: &[u8; 4097],
) -> Result<(), BandError> {
    let bande = WallBand::new(21, 3, 375, 1050)?;
    bande.validate(hits, tailles)?;
    unsafe { bande.draw(hits, hauteurs, tailles) };
    Ok(())
}
```

1. Passer le numéro **absolu** du premier sprite de la page invisible, entre 1 et 317 inclus. Ajouter le décalage de page une seule fois. Préparer séparément les X avec un pas de cinq pixels. Réserver les 64 cases correspondantes dans la table de hauteurs de cette page.
2. Choisir le thème entre 0 et 7. Chaque thème réserve 32 blocs de 1 024 tuiles dans la ROM C. L'identifiant de face `(face & 62) >> 1` va de 1 à 31 pour un mur visible. L'indice du bloc vaut cet identifiant moins un. Chaque bloc contient 64 bandes de 16 tuiles consécutives. `u` va de 0 à 63.
3. Fournir une table de hauteurs de 4 097 octets, indexée par `depth` de 0 à 4 096. Réserver la valeur 0 aux tranches invisibles, en particulier aux rayons manqués. Ces tranches ont une hauteur de sortie nulle et n'écrivent rien sur le port vidéo. Le maximum visible est 255.
4. Choisir les seuils dans l'unité de `depth` avec `0 ≤ near ≤ far ≤ 4097`. Le retournement horizontal est activé pour `depth < near` ou une face impaire. À partir de `far` inclus, ou si `edge` est impair, prendre la palette 48 + indice du bloc. Sinon prendre 16 + indice du bloc. Le couple 0, 4097 neutralise les effets de distance.
5. Conserver l'accès exclusif aux registres vidéo pendant `draw`. Chaque bande visible envoie 35 mots aux ports d'adresse et de données. Le tableau de sortie contient des mots SCB3 prêts à publier. Terminer le dessin des autres objets puis rendre la page visible avec `Pages::commit`. Ne jamais exécuter ces écritures depuis un test hôte.

`WallBand::new` est `const`. `validate` renvoie la première colonne fautive avec `Depth`, `Material` ou `Texture`. Un producteur qui garantit déjà ces bornes peut éviter ce second parcours. Dans ce cas, il reste responsable de leur respect. Aucun contrôle logiciel ne garantit que les sprites de la page arrière sont libres. Réserver aussi le budget des autres couches sur chaque ligne. Dans Citadel les plans, les murs et les objets occupent au plus 20 + 64 + 11 = 95 sprites. Le tableau de bord utilise FIX.

L'entrée bas niveau `ir68_fps_wall64` reçoit le thème dans le mot haut et le premier sprite dans le mot bas du quatrième argument. Le dernier argument contient `near` puis `far`. Utiliser de préférence `WallBand` pour éviter les erreurs d'empaquetage. Les conditions de sélection de code et le banc de comparaison sont décrits dans [le guide du compilateur](../ir68_codegen/wall68.md).

### Localiser les ralentissements

`tools/pacing_csv.rs` mesure les pas de simulation, les changements de pixels et les mouvements de la caméra dans des fenêtres glissantes. Pour le diagnostic hors console, `tools/slow_sections.py` refait les calculs de cadence visible avec NumPy. Il rejette un désaccord sur les totaux ou le minimum mobile. Il réunit les fenêtres lentes qui se chevauchent ou se touchent. Les colonnes de coordonnées décrivent le milieu de la première fenêtre la plus lente du groupe. Elles ne désignent pas nécessairement la cause du ralentissement.

```sh
rustc --edition 2021 -O port/ir68_fps/tools/pacing_csv.rs -o /tmp/pacing
/tmp/pacing 60 20 20 < display.frames.csv > windows.csv
python3 port/ir68_fps/tools/slow_sections.py windows.csv 60 20 20 \
    < display.frames.csv > sections.csv
```

Passer les mêmes paramètres aux deux outils, dans l'ordre durée en rafraîchissements, cible en images par seconde et nombre minimal de changements de pose. Une ligne d'entrée représente un rafraîchissement. Les champs séparés par des points-virgules sont `level;refresh;tick;x;y;angle;changed`. Les niveaux sont croissants, les coordonnées sont en Q8 et `changed` est à zéro sur la première vue de chaque niveau. Le compteur de pas doit avancer de zéro ou un par rafraîchissement. Les calculs utilisent la fréquence rationnelle `15625/264` Hz. Vingt changements sur 60 rafraîchissements représentent 19,73 ips.

## Objets ancrés et convois

`ir68_3d::placement::DepthRange` borne la profondeur dans les unités du jeu. La plage inclut les deux extrémités. La vue subjective et la course peuvent employer le même test. Le choix de la profondeur se fait en amont.

* Sur route, calculer la profondeur périodique avec `ir68_traffic::gap` et placer la navette sur son axe de voie. Par exemple, `DepthRange::new(37, 885).contains(z)` conserve la fenêtre du convoi.
* Sur la carte, utiliser `WorldView` et `WorldPoint`. Le plan perpendiculaire à la visée passe par le joueur. Tout centre sur ce plan ou derrière est écarté, même si l’œil de la caméra est en retrait. La projection utilise ensuite cet œil, la rotation Q12 et la focale des murs. Aucune coordonnée écran ne survit à la vue courante.

```rust
use ir68_fps::{WorldView, WorldPoint, DepthRange};
let view = WorldView {
    player: WorldPoint { x: 7552, y: 1664 },
    eye: WorldPoint { x: 7465, y: 1664 },
    cos: 4096, sin: 0,
};
let object = WorldPoint::cell(6 * 64 + 31);
let p = view.project(object, DepthRange::new(16, 2999), 219, 160,
                     |a,b| a*b, |a,b| a/b).unwrap();
assert_eq!((p.center, p.depth), (160, 599));
```

La focale et le centre de cet exemple sont en pixels. Employer les opérations signées 16 × 16 et la division positive du pilote sur MC68000. Garder les coordonnées Q8 dans la grille, l'indice de cellule dans 0..4096, les entrées Q12 normalisées et une focale de 1 à 512. La projection vise un champ où la valeur absolue de la distance latérale ne dépasse pas la profondeur majorée de 64 unités. Le résultat horizontal est signé. Découper chaque bande contre la fenêtre et les murs, puis affecter les emplacements vidéo. Les motifs de sol ou de plafond doivent être projetés depuis le même point de carte que leur support. La bibliothèque n'impose ni taille de sprite, ni budget de bandes, ni comportement de combat.

## Contacts et tir instantané

Le module `contact` reçoit le rayon des objets par une fonction du jeu. Renvoyer 0 pour les cases franchissables, les objets ramassables et les restes au sol. Les centres des corps sont ceux des cellules. Une case mesure 256 unités. Le rayon du joueur et celui d’un obstacle doivent totaliser au plus 127. Fournir un produit signé 16 × 16 vers 32 bits.

`slide_body` balaie le bord avant sur chaque axe et teste les deux extrémités contre les faces. La seconde composante reste libre après un refus sur la première. Un corps apparu en chevauchement peut s’écarter. Le déplacement par axe doit rester inférieur à 128, les grands mouvements sont à fractionner.

`first` part du joueur et suit les franchissements de la grille par produits croisés. Au passage exact d’un coin, les deux chemins doivent être libres. Fournir la norme du vecteur dans les unités de la direction, par exemple 4096 pour une visée Q12. La limite est un nombre de franchissements, une diagonale exacte en consomme un. La fonction renvoie le premier indice ou `contact::MISS` si le rayon atteint une paroi, sort de la grille ou épuise sa portée. L’appelant décide si l’objet intercepté reçoit des dégâts. Une origine sur le centre ne se touche pas elle-même. La liste vidéo et le recul de caméra ne participent à aucun test.

Pour les projectiles qui se déplacent pendant plusieurs tours de simulation, utiliser `ballistic::travel`. Pour les déplacements sans corps, `slide` reste disponible.

## Sol et plafond vus à mi-hauteur

L’outil Python `tools/fixture.py` produit les paramètres de zoom hors ligne. À chaque profondeur positive, `view` calcule le facteur de perspective et les deux attaches verticales. Donner la hauteur de l’œil depuis le sol, la hauteur de la pièce et la profondeur dans la même unité. La focale et l’horizon sont en pixels. Si deux fois la hauteur de l’œil vaut la hauteur de la pièce, un seul décalage arrondi est utilisé des deux côtés de l’horizon. Sinon chaque côté emploie la distance propre à son plan.

`Surface` indique l’attache, la largeur, la longueur verticale et la profondeur du motif à plat. Un élément suspendu commence en haut, un élément debout s’achève au sol, un motif horizontal est centré sur l’attache. Pour ce dernier, la variation de la projection est approchée au centre du motif. Les limites de la banque de tuiles bornent sa taille. Le tableau `tiles` associe à chaque nombre de bandes le premier numéro de tuile disponible ou zéro. Prévoir une marge transparente si la dernière ligne est répétée après réduction.

`bake` encode huit mots de 16 bits en ordre fort par profondeur et par profil. Ils contiennent le nombre de bandes actives, la base graphique, le nombre de rangées de tuiles, SCB3, le zoom vertical, la largeur, le pas horizontal en Q8 et la hauteur utile. Le compte zéro indique une surface hors cadre. Le pilote reste responsable des emplacements disponibles et de l’occultation. Vérifier la fenêtre, la marge au-dessus de l’écran et les conventions de coordonnées en cas de changement de pilote. Aucune vue du jeu ne figure dans les tables.

Les tests du module se trouvent dans `tools/test_fixture.py`. Ils couvrent les caméras centrée et décentrée, les attaches et l’échelle des deux axes.

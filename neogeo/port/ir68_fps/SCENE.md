# Construire une vue subjective avec IR68

Le [couloir de quatre rayons](examples/corridor.rs) fonctionne sans ROM, sans table de jeu et sans allocation dynamique. Les [tests du parcours complet](tests/pipeline.rs) montrent comment intégrer séparément les sept mécanismes. Les dimensions dépendent du moteur, sauf celles des types existants `Map`, `Sight` et `Pages`.

## À chaque pas de simulation

1. Résoudre le mouvement et les contacts avec `slide`, `contact::slide_body` ou les collisions du jeu. Conserver la pose obtenue. La position du corps commande les interactions.
2. Appeler `Candidates::<V,S,T>::rebuild`. Chaque acteur reçoit trois décisions indépendantes dans `Roles`. Un ennemi hors champ peut continuer sa recherche, un décor peut être visible sans être une cible. Pour les cibles, vérifier encore portée et obstacles avant d'appliquer les dégâts.
3. Utiliser `complete()` pour chaque liste. `Some(&[])` signifie qu'aucun acteur ne convient. `None` impose un nouveau parcours complet pour ce rôle avec le même prédicat. La taille de la liste d'affichage ne limite jamais le tir. Pour retenir les éléments les plus proches après projection, utiliser `rank::retain`.

## À chaque vue

| Étape | Interface | Convention |
| --- | --- | --- |
| Demi-pas facultatif | [Pose::midpoint](view.rs) | Coordonnées Q8, arrondi inférieur. Le cap passe par le chemin court sur 256 valeurs. Un demi-tour exact prend le sens négatif. |
| Caméra | [Pose::camera et camera_with](view.rs) | Vecteur avant unitaire Q12 du cap choisi. Recul de 0 à 127 unités Q8. Le premier essai vise le recul maximal. |
| Intersections | [RayCache](intersections.rs) | Les rayons et la clé partent de `camera.optical()`. Les sprites sont projetés avec `camera.view`. |
| Acteurs | [Candidates::preview](candidates.rs) | Refaire uniquement la sélection visuelle pour la pose affichée. Ne jamais avancer le monde pour une vue supplémentaire. |
| Bords | [WorldView::project_sprite](../ir68_3d/placement.rs) puis [visible_runs](view.rs) | Découper la silhouette projetée avant d'allouer les bandes visibles. |
| Transfert | [Column::write](attributes.rs) | Une entrée par page physique et par colonne SCB1. |
| Présentation | [Publication](publication.rs) et [cadence](cadence.rs) | Préparer la page cachée, armer le transfert, puis laisser le VBlank décider. |

Le demi-pas doit relier deux positions autorisées. Après téléportation, changement de niveau ou franchissement discontinu, repartir de la nouvelle pose. Si le segment intermédiaire n'est pas libre, résoudre son contact ou supprimer le demi-pas. Recalculer le recul après interpolation. La caméra ne déplace jamais le joueur.

Pour une carte avec portes mobiles ou volumes particuliers, `camera_with` reçoit un prédicat sur le trajet entier depuis le joueur. Celui-ci doit refuser tout trajet qui traverse un obstacle, même si son extrémité est libre. La recherche dichotomique suppose ce refus monotone. Une grille orientée Nord en Y croissant peut utiliser directement `camera`. Pour d'autres axes, convertir les coordonnées et le vecteur dans le même repère.

## Conserver une silhouette partiellement visible

`WorldView::project` garde son rejet latéral pour les points. `project_sprite` accepte un pivot hors champ et conserve les tests de profondeur et de dépassement du joueur. Sur 68000, la multiplication prend deux mots signés, la division renvoie un quotient non signé étendu sur 32 bits. Fournir une focale de 1 à 512, une origine en pixels écran et une plage de profondeur incluse dans 16 à 4095. Un quotient hors de la plage de DIVU est rejeté avant l'instruction.

```rust
use ir68_fps::{Placement, view::visible_runs};

let p = Placement { center: -5, depth: 128 };
let mut pixels = 0;
visible_runs(p, 20, 20, 320, |x| if x == 3 { 100 } else { 200 },
             |start, end| pixels += end - start);
assert_eq!(pixels, 14);
```

Le dessin couvre l'intervalle semi-ouvert de `center - left` à `center + right`. Chaque colonne à l'écran est sondée une seule fois. À profondeur égale le sprite passe. Pour 64 bandes de cinq pixels, le callback de profondeur peut lire `hits[(x / 5) as usize].depth`. Conserver le pivot d'origine pour choisir les texels des fragments visibles. Pour des silhouettes ajourées, appliquer ensuite la transparence du dessin.

## Dimensionner et invalider le cache

`RayCache::<R,C,A,B>::new(mask)` réserve R intersections et au plus C indices de cellules par entrée. Le cap va dans la première banque lorsque `angle & mask == 0`. Avec le masque 2, un pas angulaire de quatre et ses demi-pas occupent deux banques distinctes, quel que soit leur ordre d'arrivée. Utiliser le masque 0 et B égal à 0 pour une seule banque. Le remplacement suit un ordre circulaire.

Chaque entrée contient deux coordonnées, un cap, un compteur, R résultats `Hit` de huit octets et C mots de cellules. Pour `<64,20,7,6>`, les treize entrées occupent 7 280 octets, auxquels s'ajoutent les curseurs, le masque, la génération et l'alignement. Mesurer `core::mem::size_of` sur la cible. Réserver le cache et `Sight` en RAM persistante.

- Incrémenter la génération dès qu'une porte, une paroi, un marquage influençant `Sight` ou la table des rayons change. Invalider explicitement les deux banques avant de réutiliser un numéro de génération, par exemple au chargement d'une sauvegarde.
- Un rappel réussi rend les intersections par référence et rétablit cellules et marques dans `Sight`. Les acteurs mobiles sont reprojetés séparément. Un échec laisse `Sight` intact, il faut donc le vider avant les nouveaux rayons.
- Si `store` renvoie `false`, afficher le résultat déjà calculé. Une liste de 128 cellules est considérée comme potentiellement saturée. Si le jeu exige davantage de cellules, prévoir une sélection de secours pour les objets. Aucune image n'est stockée.

## Installer la publication vidéo

`Publication` s'appuie sur les deux groupes de 96 sprites de `Pages`. Le moteur fournit le gestionnaire d'interruption, la protection des accès concurrents et les écritures matérielles. Les opérations sur l'état partagé doivent être sérialisées. Ne conserver aucune référence mutable Rust dans la boucle principale lorsque l'IRQ accède au même état.

1. Réserver le groupe caché avec `begin()`. Un retour `None` signale une réservation ou une publication en attente. Préparer les SCB hors de l'interruption et rétablir l'adresse et l'incrément VRAM si une autre routine utilise le port.
2. Lorsque toute la page est terminée, appeler `arm(&heights, start, delay, axes)`. Le premier mot reste nul. Le délai doit être positif. La copie des 96 mots rend le tableau source réutilisable. Pour abandonner une réservation, appeler `cancel()`.
3. À chaque VBlank, passer le compteur 16 bits et l'échantillon de commande à `vblank`, avec l'incrément vidéo à 1. `None` dans `arm` désigne une vue inconditionnelle. `Some(axes)` exige une correspondance exacte des axes masqués à l'échéance. Utiliser le même échantillon pour la simulation suivante.
4. `Published` désactive l'ancienne page et publie la nouvelle une seule fois. `Waiting` conserve la demande. `Expired` et `Changed` libèrent la réservation sans toucher à la page active. Le compteur peut franchir zéro. Annuler les demandes lors d'une suspension prolongée ou d'une remise à zéro.

`cadence::schedule` conserve le seuil historique de 189 lignes. `schedule_with_limit` permet d'employer le seuil mesuré pour un autre moteur. Le protocole de publication fonctionne aussi avec un délai choisi indépendamment de l'alternance de deux et trois balayages.

## Réduire les transferts SCB1

Positionner le port sur le début de la colonne. `Column::write` prend de 1 à 32 lignes, une fonction de numéro de tuile et deux opérations pour l'incrément et les mots de données. Le premier attribut, celui du corps et le dernier décrivent tous les mots effectifs de la bande. Pour une seule ligne, le premier attribut prévaut. Si cette représentation ne suffit pas, écrire la colonne complète et invalider le cache.

Un changement du nombre de lignes ou de l'un des trois mots impose la réécriture complète. À attributs identiques, seuls les numéros de tuiles changent. L'incrément repasse à 1. Sur 16 lignes, cela représente 16 mots de données au lieu de 32, hors registres de commande. Les bits hauts de tuile, le retournement et la palette font partie de la comparaison. Invalider après toute écriture extérieure ou interrompue. Le cache reflète le contenu physique, même si une page terminée est ensuite annulée.

## Reprise dans un moteur existant

Pour un moteur comme Citadel, commencer par enregistrer les résultats du parcours de grille et les profondeurs visibles avec puis sans cache. Raccorder ensuite les listes à ses propres zones d'activation et à ses règles de tir. Garder la projection verticale, les portes et les formats de bande du moteur. Vérifier la répartition des groupes SCB avant d'utiliser `Publication`. La cadence et la marge VRAM restent à mesurer par scène sur la cible.

Le banc `tools/compile_bancs.py` découvre `ir68_fps/tests/pipeline.rs` automatiquement. Il prépare les exécutables hôtes. Le scénario vérifie le recul, une porte mobile, les deux banques, les trois listes, les bords, les 65 536 couples de caps, les publications et les mots SCB1 sur deux pages. Les tests fonctionnels ne fixent aucune cadence de jeu.

## Compiler une scène pour le 68000

Avec le kit Rust 1.85.1 utilisé par IR68, activer les options suivantes sur la commande de compilation de la scène, avant le séparateur `-- rustc`.

```sh
--word-guards --branches relax --sret-local --require-sret \
  --sret-rlib "$out/libir68_3d.rlib" --sret-rlib "$out/libir68_fps.rlib"
```

Indiquer également les autres rlib réellement liées. Les trois contrôles sont indépendants.

- [Retours indirects](../ir68_codegen/sret68.md). L'exemple du couloir retourne la vue et un booléen dans un agrégat de 14 octets. L'option `--sret-local` contrôle les appels directs de fonctions Rust du même objet. Sans elle, ce cas peut déplacer la pile de quatre octets. Vérifier le fichier `.sret.json` et les sites écartés.
- [Sauvegardes de registres](../ir68_codegen/flags68.py). La préparation de l'assembleur sépare les sauvegardes longues en conflit, y compris si un octet a occupé la case avant la sauvegarde ou si le mot voisin est passé par adresse. Les offsets déplacés figurent dans `.ccr.json`.
- [Tableaux locaux](../ir68_codegen/stack_words.md). Avec `--word-guards`, le compilateur rétablit l'indice perdu dans le motif reconnu d'initialisation répétée de quatre mots. Le rapport `word_guards` précise le tableau, le registre et la taille. Pour une table de rayons immuable, le moteur peut également fournir une référence en ROM.

### Portée des vérifications

Sur SER5, les deux compilations ont passé les neuf scénarios Rust d'intégration et 73 tests ciblés du compilateur par dépôt. Une sonde liée au même exemple a exécuté 256 pas par compilation sur le cœur MC68000, avec un mur derrière la caméra et une porte dont l'état change toutes les 64 itérations. Les quatre rayons parallèles sont construits sur la pile. Les contrôles portent notamment sur les résultats des quatre intersections, les cellules, les trois sélections, l'alternance de page, la sortie SCB1 et les registres préservés.

| Chemin de la sonde | Appels par compilation | Cycles extrêmes observés |
| --- | ---: | ---: |
| Calcul puis mise en cache | 34 | 29 848 à 41 100 |
| Rappel des intersections | 222 | 19 746 à 29 260 |

Les durées incluent les vérifications, la simulation du VBlank par un appel direct et les opérations sur les listes. Les poses et les distances ne sont pas toutes identiques entre les deux séries. Le banc ne mesure ni le port VRAM réel, ni une scène de 64 rayons, ni le débit d'une ROM.

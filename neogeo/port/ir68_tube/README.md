# IR68 · Module Rust de course en tube

Le module sans allocation se compile en bibliothèque Rust séparée. Son ajout ne change ni les options par défaut du compilateur, ni les autres projets. Il repose sur une vue de tube de rayon 46 unités avec un méplat, un axe courbe et une ouverture progressive. Une unité représente 0,5 mètre.

## Utilisation

```rust
use ir68_tube::{View, roll, scale};
use ir68_3d::projection_batch::project_many;
let phase = 156u16;
let vue = View::at(phase);
let a = -12i16;
let z = 240u16;
let points = [vue.point(a,z,42), vue.point(0,96,39)];
let mut ecran = [0u32;2];
assert!(project_many::<160,100>(&points,&mut ecran));
let position = ((ecran[0]>>16) as i16,ecran[0] as i16);
let pose = roll(a,vue.flat);
let taille = scale(z);
```

* `View::at(p)` sélectionne la vue de parcours. Le jeu emploie la plage 0 à 255 et la variante en miroir 256 à 511. Une phase vaut 16 mètres. `axis` fournit le décalage central en virgule fixe Q9. `point` ajoute le déplacement angulaire depuis le bas du tube. Un tour vaut 64 pas. Rester entre −16 et +16 pour la conduite, entre 0 et 46 pour le rayon et entre 32 et 2 047 pour la profondeur.
* `roll` donne un indice signé de pose qui tient compte du méplat et du retour à l'horizontale en extérieur. `scale` choisit une des douze tailles d'objet. Le jeu utilise des dessins orientés préparés par Rust. Pour vérifier le repère, le mur gauche est à −16 et le centre du sol à 0.
* `traffic` est le profil de convoi de cette démonstration, exprimé en 1/64 m. Le déplacement relatif ralentit puis reprend. Utiliser cette même distance pour sélectionner les obstacles et faire avancer leurs masques de collision. Ne pas l'utiliser pour le chronomètre ou la distance du joueur.
* Les lois de pente, les angles et le profil de convoi sont des choix de simulation ajustés visuellement. Les constantes ne proviennent pas du programme de la borne. Pour un parcours différent, adapter `View::at`, `opening` et `traffic`, puis régénérer les tuiles avec `bake.rs`.

## Compilation et contrôles

`as68.rs` est un adaptateur local activé uniquement dans le processus de compilation de ce projet via `IR68_AS`. Il traite les formes illégales de conversion de registre d'adresse et les copies qui écrasent la retenue avant BCS ou BCC. Il utilise l'assembleur déjà fourni par IR68. Le contrôle final examine le texte réellement assemblé et la routine de projection liée. Deux tests couvrent la portée des réécritures. Le banc de la cartouche compare ensuite les coordonnées XYZ, les projections et les commandes graphiques au Rust natif. Ces essais ne constituent pas une preuve générale de correction de LLVM.

Le jeu réserve les entrées de sprites 1 à 20 aux bandes du décor, 21 à 48 aux six mobiles et au tir, 49 à 57 au véhicule. La couche FIX assure les textes. Les échantillons de test sont copiés dans la RAM à partir de 0x100B00. Le jeu emploie les zones 0x100220 à 0x100C05 pour ses registres, états et tampons, en plus de la pile. Le banc C occupe 8 Mio rembourrés. Les 512 vues partagent leurs tuiles. Le budget des 512 Kio discuté pour Frontier ne s'applique pas à cette cartouche expérimentale.

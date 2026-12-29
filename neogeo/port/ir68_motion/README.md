# ir68_motion · Échantillonnage des déplacements

Module Rust indépendant de l'émulateur et du format des tuiles. Compilation sans bibliothèque standard sur MC68000. Lier le module avec le même compilateur que le reste du projet. Les quatre tests couvrent le bouclage, la répartition des vues, l'interpolation et les extrémités de la commande.

```rust
use ir68_motion::{phase,between,steer};
let d = 64 * 2048; // mètres convertis en soixante-quatrièmes de mètre
assert_eq!(phase::<832>(d),416);
assert_eq!(between(-64,64,128),0);
let poses: [[i16;4];129] = core::array::from_fn(|i|[0,-10240,0,i as i16-64]);
let (xyz, pose) = steer(&poses,-32,0);
assert_eq!(pose,32);
assert_eq!(xyz,[0,-10240,49152]);
```

* `phase::<N>` sélectionne la vue depuis la distance absolue. Un cycle couvre 4 096 m. Choisir N entre 1 et 16 384. L'index vaut toujours moins de N. La formule multiplie les 18 bits faibles par N avant décalage. Le coût reste indépendant de la distance parcourue. À 664 mph et 59,1856 Hz, le véhicule parcourt environ 5,02 m par tick. Les 832 vues donnent un pas de 4,92 m et permettent de conserver le défilement aux environs de cette vitesse. En dessous, plusieurs ticks peuvent partager une vue.
* `between` interpole deux valeurs signées avec une fraction entre 0 et 256. La somme intermédiaire se fait sur 32 bits.
* `steer` lit les 129 poses de la coque. Chaque ligne contient X, Y, le changement de hauteur à l'ouverture et le roulis. Les trois grandeurs de position sont en Q9. Le roulis est compris entre −64 et 64, par pas de 1/256 de tour. Le paramètre d'ouverture va de 0 dans le tube à 16 sur la route extérieure. La profondeur du pilote est de 96 unités. Le résultat est prêt pour `ir68_3d::projection_batch::project_many`.

Dans Ion Rift 03, `bake.rs` crée les tables de caméra, de pilotage et de tuiles. Les tables et les deux banques graphiques doivent être régénérées ensemble. La séparation est à la vue 320. Les numéros de tuiles sont relatifs à la banque. Le pilote écrit le bit 4 de l'attribut pour la seconde banque et le bit 0 pour le miroir horizontal, avec inversion de l'ordre des colonnes. Les assertions de capacité dans le générateur empêchent de déborder de chaque banque. La ROM graphique est passée de 8 à 16 Mio pour loger les échantillons supplémentaires.

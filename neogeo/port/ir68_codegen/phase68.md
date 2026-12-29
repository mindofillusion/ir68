# Synchroniser caméra, héros et plateformes

Les positions de `ir68_2d` sont en Q8. Le coefficient de présentation
est en Q15. Les trois objets doivent utiliser la même phase. La physique
avance indépendamment de la présentation.

```rust
use ir68_2d::{platform::Moving, view::Phase, ONE};

let mut lift = Moving::new([10 * ONE, 50 * ONE], 48).unwrap();
assert!(lift.advance([(2 * ONE) as i16, (-ONE) as i16]));
let half = Phase::from_q15(16384).unwrap();
assert_eq!(lift.sample(half), [11 * ONE, 50 * ONE - 128]);

let mut screen = [0; 2];
half.write_between(&mut screen, [0, 0], [3, -3]);
assert_eq!(screen, [2, -1]);
```

| Besoin | API |
| --- | --- |
| Horloge PAL du moteur | `Phase::from_pal` |
| Horloge externe | `Phase::from_q15` accepte de 0 à 32768 inclus |
| Position courante | `Phase::LIVE`, également obtenue avec 32768 |
| Valeur de retour par copie | `Phase::between` |
| Réutilisation d'un tableau de destination | `Phase::write_between` |

La phase zéro prend la position précédente. Les demi-unités s'arrondissent
vers le haut. Un écart hors de l'intervalle −32768 à 32767 sur un seul
axe fait reprendre la position courante sur les deux axes, même à phase
zéro. Cette règle évite une interpolation partielle lors d'une téléportation.

`Moving::new` exige une largeur non nulle et des coordonnées Q8 dans
l'intervalle fermé de −2²⁸ à 2²⁸. Appeler `advance` à chaque pas, même
sans mouvement. Un dépassement refuse les deux axes et remet le déplacement
résiduel à zéro.

## Choix pour le MC68000

Dans la rlib initiale, `Moving::sample` appelait une fonction renvoyant
un tableau par pointeur caché. `Tracker::sample` faisait deux appels de
ce type. Sur le kit 1.85.1 la pile se décalait respectivement de quatre
et huit octets de trop au retour. Les deux chemins écrivent désormais
dans les champs de destination avec `write_between`. Le contrôle des
coordonnées teste directement les axes sans construire d'itérateur.

Le banc de bord a aussi isolé un défaut de comparaison. À partir de
[−2²⁸, −2²⁸], le déplacement [0, 1] était accepté sans être appliqué
dans une première version du contrôle en ligne. Sur MC68000 deux Scc
vrais combinés par AND donnent $FF. Une comparaison à 1 écartait les
écritures alors que la fonction renvoyait bien 1. La vérification
séparée de chaque axe conserve l'accord entre résultat et position.
La signature de `between` reste disponible. Ses appels depuis un autre
module compilé peuvent utiliser la [correction des retours](sret68.md).

Les [tests Rust](../ir68_2d/tests/phase_q15.rs) couvrent tous les poids
admis. Le [banc machine](run_motion2d68.py) contrôle la pile et les
registres préservés des fonctions de la rlib, les deux signes des
déplacements, les bornes, le refus et les discontinuités. Il dépend
de la disposition des structures du kit et simule le contrat de
`__mulsi3`. Il ne mesure pas la cadence vidéo.

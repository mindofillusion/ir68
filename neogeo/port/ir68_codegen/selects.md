# IR68 · Sélections booléennes et contrôle du port sonore

Sur 68000, `Scc` écrit 255 pour vrai et zéro pour faux. Une sélection LLVM entre 4 et 0 doit rendre exactement ces valeurs. Lors du développement de la mire de Citadel, le compilateur a produit `seq %d4`, `and.l #255, %d4` puis `lsl.w #2, %d4`. La case « vide » recevait 1020 au lieu de 4. Le banc a détecté ce défaut directement dans la RAM de Geo-Lith.

`bool68.scaled_selects` est exécuté automatiquement pendant `compiler.optimize`. La correction vise rustc 1.85.1 et un motif précis. La même fonction doit charger un mot depuis une adresse constante utilisée une seule fois, le comparer à zéro avec égalité ou inégalité et utiliser le résultat uniquement pour un `select i16` entre une puissance de deux de 2 à 256 et zéro. Côté assembleur, l'adresse, les registres, la largeur, la condition et le décalage doivent correspondre sans instruction intercalée. Le compilateur remplace alors le masque 255 par 1 avant de réassembler. Aucun nom de jeu, de fonction ni de variable n'est requis. Une seconde passe laisse l'assembleur corrigé intact.

Les masques signés et les autres variantes restent inchangés. Cette passe ne couvre ni les adresses indirectes, ni les usages multiples, ni toutes les formes de sélection. Consulter `scaled_selects` dans le rapport `.ccr.json` ou `.3d.json`. La ligne désigne l'assembleur avant réassemblage.

`compiler.sound_port` reconnaît une écriture directe `store volatile i8` à l'adresse 0x320000. Le compilateur active la vérification des indicateurs de condition même si le programme n'utilise aucune bibliothèque 3D. Ces résultats figurent dans `.ccr.json`. Une écriture indirecte ou d'une autre largeur ne suffit pas à reconnaître ce profil. Les programmes 3D conservent leurs contrôles existants.

Depuis l'atelier, exécuter `python3 port/ir68_codegen/test_selects.py` avec le même environnement que `build.sh`. Le test vérifie les huit décalages et les deux conditions, les exemples qui doivent rester inchangés, l'idempotence et la reconnaissance d'une écriture de son. Pour le test intégré sans dépendance 3D, utiliser `bash port/citadel/audio_probe.sh port/citadel tmp/ir68_fps tmp/sonde-neuve` puis `python3 port/citadel/audio_result.py tmp/sonde-neuve tmp/ir68_fps`. Le dossier de sortie doit être neuf.

## Deux seuils sur un mot volatile

Une seconde forme étroite de sélection est reconnue dans le même pilote. Deux lectures volatiles du même mot sont comparées aux seuils non signés 3 et 1. La première branche donne 1. La seconde produit 2 ou 0 et les deux chemins convergent dans une instruction phi. Sur la sortie de rustc 1.85.1, SHI suivi du masque 255 et d'un décalage d'un bit peut produire 510. Le masque corrigé vaut 1. Les lectures volatiles et leur ordre sont conservés.

Le contrôle impose la concordance des branches, des adresses, des registres, des largeurs et de la sélection LLVM. Les formes ambiguës sont laissées intactes. La suite test_threshold.py fait partie du banc rapide sur SER5.

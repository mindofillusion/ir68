# IR68 · Chaîne de compilation Neo Geo

Cette chaîne compile des scènes Rust `no_std` pour le MC68000, contrôle les objets ELF et fournit 14 bibliothèques pour les jeux Neo Geo. Pour compiler une routine isolée avec un budget de cycles, voir [IR68 23](../README.md) à la racine.

**Développement avec l’IA Codex, l’agent de programmation d’OpenAI.** Sous la direction de [mindofillusion](https://github.com/mindofillusion), Codex a développé le compilateur IR68 et les bibliothèques Rust pour Neo Geo. L’intégration du moteur sur grille R28 a été réalisée avec Codex basé sur GPT‑6.

## Lectures volatiles et outils de jeu

Avec LLVM 19, utiliser `--word-guards` pour contrôler les lectures absolues de 16 bits suivies d’un décalage. Le [guide technique](NEOGEO-LECTURES.md) détaille les cas corrigés et les avertissements à examiner. Il présente aussi les modules Rust `card` et `directions`, le contrôle de l’identifiant P1 et la préparation de M1 et V1.

## Préparer une scène

Sur Debian 13 amd64, la [procédure sans kit privé](DEBIAN.md) génère les métadonnées Rust m68k et prépare VASM à partir de dépendances publiques. Pour ce profil, utiliser les commandes du guide Debian. Les chemins ci-dessous décrivent l’environnement historique.

Depuis la racine du dépôt, entrer dans `neogeo/`. Tous les chemins des guides de cette section partent de ce répertoire. Utiliser un environnement Python distinct de celui d’IR68 23.

```bash
cd neogeo
export IR68_KIT=/chemin/vers/le/kit
source ./env.sh
bash tools/compile_scene.sh
```

Le [script de scène](tools/compile_scene.sh) produit les archives Rust, l’IR LLVM et l’assembleur de la [scène 2D](port/ir68_2d/examples/scene.rs) dans `build/scene/`. Il ne lance aucun test. Le kit de compilation est externe. Le profil validé utilise Linux x86_64, rustc 1.85.1 avec LLVM 19 dans `$IR68_KIT/sysroot/usr/bin` et les métadonnées m68k `libcore-m68k.rmeta` et `libcompiler_builtins-m68k.rmeta` dans `$IR68_KIT/lab/IR68`. Les options cibles sont définies dans [port/build.sh](port/build.sh).

Pour appliquer les passes IR68, utiliser [compiler.py](port/ir68_codegen/compiler.py) selon le [profil 2D](port/ir68_codegen/scene_2d.md). Le pilote utilise Python 3.13 et llvmlite 0.44.0 avec pointeurs opaques. Les étapes de réassemblage, de liaison et de préparation vidéo dépendent des binutils GNU m68k, de VASM et, selon l’outil, de Pillow ou NumPy. Le profil facultatif `ir68_frontier` et le générateur audio autonome `priority_rom.rs` dépendent de ressources propres aux projets concernés.

Le [guide des masques de seize bits](port/ir68_codegen/masks68.md) présente les fonctions Rust partagées par les moteurs 2D et 3D et leur compilation sur MC68000.

Le [banc de rendu MC68000](port/ir68_codegen/rendu68.md) décrit les corrections de placement et de remplissage, la préparation facultative des archives Rust et les limites de la validation sous Geolith.

Le [guide du moteur sur grille](port/ir68_codegen/grille68.md) relie les interfaces Rust de la couche FIX, des parois, du jeu et du classement aux contrôles de génération MC68000.

Pour les textures de 64 × 64 texels, [le guide UV64](port/ir68_codegen/plane_uv68.md) explique comment préparer les coefficients en Rust et produire les macros MC68000 avec `--uv64`. Il indique aussi quand revenir au calcul direct si le reflet ne peut pas être représenté exactement.

## Sources communes

| Répertoire | Contenu |
| --- | --- |
| [port/ir68_codegen](port/ir68_codegen/compiler.py) | Pilote Rust, passes sur l’IR LLVM, l’assembleur et les objets ELF, contrôles, tests et [boucles sur tableaux de mots](port/ir68_codegen/arrays68.md) |
| [console](console) | Liaison ELF, contrôles, démarrage et préparation de cartouches |
| [ir68_2d](port/ir68_2d) | Animation, collisions, plateformes, défilement, commandes vidéo et [tuiles SCB1 partagées](port/ir68_codegen/compact68.md) |
| [ir68_3d](port/ir68_3d) | Calcul fixe, projection, sprites, budgets, [lumière au sol](port/ir68_3d/ground_light.md) et [deux vues par tuile](port/ir68_3d/zoom5.rs) |
| [ir68_fps](port/ir68_fps) et [ir68_portal](port/ir68_portal) | Grilles, visibilité, murs et parallaxe |
| [ir68_arcade](port/ir68_arcade/lib.rs) | Horloge 16 bits, crédits, initiales, classement et cycle de démonstration |
| [Outils de borne](BORNE.md) et [ir68_audio](port/ir68_audio/README.md) | Projection, conversion IMF et pilote YM2610 |
| [audio68](port/audio68) et [pad68](port/pad68) | [Musique interactive et jalons](port/audio68/Interactif.md), effets sonores et entrées |
| [ir68_beam](port/ir68_beam), [ir68_checkpoint](port/ir68_checkpoint), [ir68_guide](port/ir68_guide), [ir68_motion](port/ir68_motion), [ir68_race](port/ir68_race), [ir68_traffic](port/ir68_traffic) et [ir68_tube](port/ir68_tube) | Tracés, progression, course et conduite |

## Adresses et liaison 68000

[Tables ROM et relais de branchement](console/Relais.md) décrit les adresses 24 bits, les tables à déplacements signés partagées par `ir68_2d` et `ir68_3d`, les marqueurs ELF et l’option `--check-link` du compilateur. Un [exemple Rust](port/ir68_2d/examples/rom24.rs) lit les images d’une animation après déplacement de sa banque.

## Intégration du compilateur et des bibliothèques

| Domaine | Guides |
| --- | --- |
| Émission MC68000 | [Branches et opérandes](port/ir68_codegen/Branches68.md), [produits](port/ir68_codegen/Produits.md), [booléens](port/ir68_codegen/truth68.md) |
| Tableaux et calcul fixe | [Mots](port/ir68_codegen/arrays68.md), [masques](port/ir68_codegen/masks68.md), [saturation](port/ir68_codegen/saturate68.md) |
| Défilement et mouvements | [Carte et parallaxe](port/ir68_codegen/scroll68.md), [phase Q15](port/ir68_codegen/phase68.md), [pistes](port/ir68_codegen/motion68.md), [courbes](port/ir68_codegen/ease68.md) |
| Vidéo et bibliothèques | [Compactage](port/ir68_codegen/compact68.md), [réservations et audit](port/ir68_codegen/slots68.md), [retours de pile](port/ir68_codegen/sret68.md) |

## Projection, portails et profilage

Utiliser le [guide des solides](port/ir68_codegen/solids68.md) pour les deux densités de grille et l’[exemple de placement 3D](port/ir68_3d/README.md#choisir-une-grille-et-projeter-un-objet) pour les objets. Les [portails](port/ir68_portal/README.md) couvrent les fenêtres disjointes, les pentes Q12, les déterminants, les paires SCB1 et les bandes déroulées. La [vue subjective](port/ir68_fps/README.md) réexporte les types de placement.

Le pilote traite les [deux lectures volatiles](port/ir68_codegen/selects.md#deux-seuils-sur-un-mot-volatile) sur la forme reconnue de rustc 1.85.1. Le [profilage facultatif](port/ir68_codegen/lekktor68.md) distingue les fréquences observées du domaine complet des entrées. Le [banc de rendu](port/ir68_codegen/rendu68.md) précise les empreintes des bibliothèques et les limites des essais.

## Déterminant à vecteur constant

Le [générateur Python](port/ir68_codegen/determinant68.py) produit du GNU as pour le MC68000. Par exemple, `determinant68(2, 1, x_offset=0, y_offset=2, ray_limit=4096)` dépose `2 × ry − rx` dans D1.L. Les deux mots signés sont lus à partir de A6. L’appelant garantit la borne sur la norme du rayon. D0 et les indicateurs sont modifiés. Ce générateur est à appeler explicitement.

## Validation

Le [rapport du 31 décembre 2026](VALIDATION-SER5.md) détaille les 952 tests réussis sur le SER5 depuis un clone propre du dépôt public, avec les commandes de reproduction et les empreintes des archives.

Le [guide du moteur sur grille](port/ir68_codegen/grille68.md#validation-de-la-reconstruction-sur-ser5) donne les résultats de la campagne Geolith. Les essais de la scène et du jeu ont des périmètres différents. Les chiffres de taille de code ne mesurent pas la cadence sur une console physique.

Les [bancs Rust](tools/compile_bancs.py), les tests du compilateur et les scripts de validation sont fournis pour documenter les contrôles. Les lanceurs de l’atelier sont réservés au SSD de SER5 et gardent leurs vérifications de machine et de verrou. Les émulateurs et leurs dépendances ne sont pas distribués avec les sources.

## Contrôle vidéo après édition de liens

Le [guide VRAM](port/ir68_codegen/vram68.md) présente le contrôle des écritures vers REG_VRAMRW dans un ELF 68000 et dans le démarrage brut, ainsi que ses limites. Le [rapport de la P44](https://github.com/mindofillusion/Wolf3D-NeoGeo/blob/p44/docs/mesures/p44/vram32.json) illustre la répartition des 590 sites du programme et des deux sites de démarrage.

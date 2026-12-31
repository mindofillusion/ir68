# Occultation des sprites Neo Geo

Un rectangle d’encombrement ne prouve jamais l’opacité. Le masque doit provenir des pixels effectivement dessinés. La liste de simulation, le tir et les collisions gardent les mêmes objets dans le même ordre.

## Calcul exact sur l’hôte

[SpriteLine](sprite_mask.rs) conserve 320 bits pour une ligne écran. Partir de la couche la plus proche et appeler `add(x, opaque)` pour chaque bande après sélection des colonnes par le zoom X, retournement et lecture de la ligne L0. Le bit 0 représente le pixel gauche. La valeur de retour contient uniquement les pixels encore visibles dans le repère local. Réinitialiser la ligne à chaque Y. Une bande entièrement hors cadre, transparente ou rejetée par un mur ne contribue à aucune autre occultation.

Pour tester un objet entier, accumuler les résultats par un OU sur toutes ses bandes et lignes. Toute valeur non nulle impose de le conserver. Le calcul exact sert d’oracle de test. Il ne demande aucun accès en lecture aux ROM C sur le 68000.

## Chemin court sur la console

1. Sur l’hôte, appeler `opaque_run` avec les mots d’opacité de huit bandes de 16 × 256 pixels. La fonction cherche une suite de bandes opaques sur une tranche centrée. Le résultat vide est signalé par un rayon nul. Un seul pixel transparent suffit à disqualifier sa bande sur la tranche testée.
2. Sur la console, ne retenir le résultat que pour un premier plan effectivement émis, à l’échelle qui a servi au calcul. Rejeter le certificat en cas de découpe inconnue, d’animation matérielle, de masque de mur ou de décalage vertical. Les bornes utilisent `sprite_cover::edge` ou le même accumulateur Q8 que le dessin. Le bord droit est exclu.
3. Pour une hauteur H de 128 à 256 pixels et un rayon R de 48, 64 ou 80 lignes de source, passer le produit H × R à `safe_half`. La marge de deux pixels a été vérifiée sur la table L0 du banc. Refaire le contrôle pour toute autre table de zoom. Le premier plan et la cible doivent partager le même centre vertical et le même arrondi.
4. Si `fits_height` accepte la cible, appliquer le test horizontal de `covered` à chaque bande. Le remplissage de la dernière tuile doit être transparent ou inclus dans la hauteur testée. Les bandes aux bords partiellement visibles restent intactes. Préserver la comptabilité des emplacements si leur réattribution change le rendu.

Le chemin court [sprite_cover](sprite_cover.rs) est sans allocation. Son état peut se limiter à trois mots de 16 bits par page en construction. Effacer la demi-hauteur avant chaque vue. Sur une page réutilisée, effacer les anciens SCB3 et maintenir les caches de tuiles en cohérence avec les écritures réelles. Un ensemble de bandes ignorées économise un transfert uniquement lorsqu’il est détecté avant l’envoi à la VRAM.

## Vérification

Depuis ce dossier, lancer `rustc --edition 2021 --test lib.rs -o tests-3d` puis `./tests-3d`. Les cas incluent les trous d’un seul pixel, les deux bords du cadre, la comparaison à un rendu bit par bit et tous les pas de zoom de 1 à 16 pixels sur huit bandes.

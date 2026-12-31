# Conversion IMF et pilote YM2610

Le paquet Python `ir68_audio` prépare les banques de la cartouche. La bibliothèque Rust `audio68` reste disponible pour les entrées/sorties à l’exécution. Placer le dossier port dans PYTHONPATH. Installer PyOPL 2.0 dans l’environnement de construction seulement si la percussion Delta-T est utilisée.

```python
from ir68_audio import fm, arrange, encode_pcm

def build(driver, events, slots):
    bank = bytearray()
    streams, reports = {}, {}
    for key, raw in events.items():
        streams[key], reports[key] = fm(raw, bank)
    m1 = bytearray(driver)
    size = arrange(m1, streams, slots)
    return m1, bank, size, reports
```

Fournir au convertisseur le corps IMF brut sans mot de taille, au rythme PIT de 1702 cycles par unité. Chaque événement comprend un registre, une valeur et un délai non signé sur deux octets de poids faible en premier. Les dates sont arrondies sur la chronologie absolue du timer B. L’affectation des voix reste fixe pendant une piste.

Les cinq premières parties occupent les quatre canaux FM, dont deux paires indépendantes sur le canal spécial. Les trois suivantes utilisent le SSG. La conversion approche les timbres OPL à deux opérateurs. Les formes d’onde, le vibrato et le mode rythmique OPL ne sont pas reproduits intégralement.

- `order` impose une permutation complète des voies actives de la source. À défaut, l’outil privilégie les parties tenues.
- `modulator_db_steps` associe une voie à une correction signée de l’atténuation de son modulateur, en pas de 0,75 dB.
- `percussion_patch` prend cinq valeurs, dans l’ordre C0, 20, 23, 60 et 63 hexadécimaux, avec les décalages de la voie. Toutes les attaques de la voie choisie doivent correspondre. Elle passe en dernière position. Le tampon partagé accumule les frappes encodées sur 512 Kio au maximum. Une seule voie de ce type est disponible.
- `noise_channel` active le bruit pour la sixième partie si son identifiant correspond et qu’aucune percussion Delta-T n’est sélectionnée.

Assembler `ym2610.asm` avec Pasmo en mode binaire. Garder le pilote sous 0x700 octets. Pointer les commandes 16 à 30 sur les 15 entrées du répertoire à 0x700. Une même piste peut servir plusieurs fois. Les flux démarrent à 0x800 dans M1 de 256 Kio. Les groupes d’écritures restent entiers dans les fenêtres de 16 Kio. La commande 15 arrête le son.

Les commandes 32 à 60 sélectionnent 29 effets. Écrire à 0x740 quatre octets par effet, début et fin incluse en blocs de 256 octets, deux mots de poids faible en premier. Les effets d’indices 4 à 6 et 16 utilisent les deux voix prioritaires. Les quatre autres voix restent indépendantes. `encode_pcm` reçoit du PCM mono non signé à 7 042 Hz. Réserver la première moitié de V1 aux effets ADPCM-A, la seconde aux frappes ADPCM-B à partir de 0x80000. Le jeu doit borner le nombre de commandes et initialiser les entrées utilisées.

## Préparer la banque ADPCM-A

Depuis le répertoire `port/`, préparer le pilote Z80 avec sa table réservée puis fournir les échantillons encodés dans l’ordre des commandes.

```python
from ir68_audio import effect_bank, encode_pcm

m1, v1 = effect_bank(pilote, (encode_pcm(pcm) for pcm in bruitages))
```

Le [guide des cartouches et des effets](../../NEOGEO-LECTURES.md#cartouche-et-effets) précise les limites de taille, l’alignement et les contrôles. Les 29 entrées du catalogue peuvent être sollicitées plusieurs fois dans une même rafale.

## Rafales de bruitages sur Z80

Le gestionnaire NMI enfile chaque commande d’effet en RAM de 0xFA00 à 0xFA1F. Le timer B lit la file dans l’ordre d’arrivée. La constante `fx_mask` vaut 31 pour les deux indices. Les 32 cases laissent 31 places utiles car une position est réservée pour reconnaître une file pleine. Le pilote précédent utilisait sept places utiles. Réserver les 32 octets lors d’une intégration avec un autre programme Z80.

Quand la file est pleine, le pilote abandonne le nouvel effet. Le producteur doit toujours espacer les écritures au registre de commande et limiter les rafales. La commande 15 vide la file. Les six voix ADPCM-A restent partagées. Une nouvelle attaque peut remplacer une voix en cours.

Le masque modifie deux opérandes immédiats. La taille du pilote et le coût de chaque opération d’indexation restent identiques. Une rafale plus longue demande davantage de temps au timer B. Pour vérifier la conversion, lancer `python3 -B -m unittest ir68_audio.test_audio` depuis le répertoire port.

Pour tester le pilote assemblé, fournir le répertoire `src/z80` de Geolith dans la variable Z80. Compiler depuis le dossier du pilote. Exécuter le dernier appel sur le banc autorisé. Le test utilise une table d’effets fictive, vérifie les 32 positions de départ, le débordement, l’ordre, l’arrêt et la reprise. Le port YM simulé est toujours disponible. Ces essais ne mesurent donc pas la durée réelle du traitement.

    pasmo --bin ym2610.asm pilote.bin
    cc -O2 -I"$Z80" file_z80.c "$Z80/z80.c" -o file_z80
    ./file_z80 pilote.bin

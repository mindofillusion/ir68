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

# Vérifier les écritures VRAM après édition de liens

Depuis la racine Neo Geo, avec Python 3 et les binutils GNU pour m68k dans PATH, lancer les commandes suivantes.

    python3 -B port/ir68_codegen/vram68.py jeu.elf --startup start.bin > vram.json
    cd port/ir68_codegen
    python3 -B -m unittest -v test_vram68

Le premier rapport porte sur le désassemblage du programme. Avec l’option facultative --startup, le second porte sur le démarrage brut 68000 à partir de l’adresse 0x400. Le contrôle échoue si une entrée ne contient aucun site reconnu ou si une opération suspecte est trouvée. Le JSON donne le nombre de sites, leur répartition par symbole et les risques avec les adresses à examiner.

Le vérificateur suit localement les adresses absolues et certains alias constants de registres d’adresse. Il repère les écritures autres que MOVE.W parmi les MOVE et CLR reconnus vers REG_VRAMRW (0x3c0002). Il signale aussi deux accès consécutifs lorsque le premier écrit à 0x3c0000 ou 0x3c0002 et le second écrit un registre vers le port de données en adressage indirect simple. Cette seconde instruction peut laisser seulement huit cycles entre écritures. Examiner la séquence et ménager au moins douze cycles pour le profil visé.

## Limites

Les comptes sont statiques. Ils ne mesurent ni la fréquence des images, ni le temps d’exécution d’une partie. L’analyse suit l’ordre du désassemblage et réinitialise les alias aux symboles et aux appels reconnus. Elle ne modélise ni tous les effets de bord des instructions, ni les chemins de branchement, ni les accès indexés dynamiques. Un rapport sans alerte doit être complété par des essais du programme et du démarrage.

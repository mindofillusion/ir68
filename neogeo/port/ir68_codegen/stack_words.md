# Tables locales de mots sur m68k

`compiler.optimize` appelle `check_stack_words` avant les spécialisations dès qu'il dispose de l'assembleur et de l'IR. La vérification s'applique aussi aux menus. Elle ne modifie aucune instruction. Elle refuse la compilation si elle reconnaît le motif de perte d'indice observé sur deux boucles avec LLVM 19.

Le diagnostic recoupe une petite allocation locale de 256 octets au maximum, au moins trois positions initialisées par des mots constants différents entre eux pour au moins deux valeurs, une lecture de mot indexée dans l'IR et les mêmes littéraux aux mêmes décalages de pile dans la fonction m68k. Une boucle relit alors une adresse fixe à la base sans écriture directe reconnue à cet emplacement. Une prise d'adresse explicite de la pile, une lecture indirecte avec index ou une écriture explicite à la base écartent ce diagnostic dans les formes testées. La vérification porte sur un motif de code généré et ne démontre ni l'absence d'autres erreurs de pile ni la validité de toutes les boucles. Elle peut rester silencieuse sur une forme d'assembleur différente. En cas d'alerte, examiner le couple IR et assembleur. Employer une table `static` ou des constantes explicites, recompiler et vérifier le comportement sur les deux BIOS.

Exécuter `python3 port/ir68_codegen/test_stack_words.py`. Les huit contrôles incluent le décalage d'un itérateur, l'indexation directe, un chargement effectivement indexé, une autre fonction et une base initialisée. Les essais sur les projets utilisent les objets, les journaux de jeu et les images de l'émulateur en complément.

## Table locale entièrement initialisée

Le diagnostic inclut maintenant un accès isolé à une table d'octets ou de mots. La sonde de distance montrait le défaut dès le second effet. Une table locale de onze octets recevait les onze valeurs correctes, puis la cible relisait systématiquement la première. Une seconde table de sept rayons présentait le même défaut sur des mots.

`check_literal_tables` vérifie que l'IR contient une lecture dynamique dans une petite table locale complète de 4 à 256 octets, avec au moins trois valeurs distinctes. Dans la même fonction, la suite contiguë d'écritures immédiates doit reconstruire les mêmes octets en ordre 68000, suivie d'une lecture à décalage constant à la base de la table. Le compilateur refuse cette forme et donne la fonction, la variable, l'indice et la position. Il reste prudent devant un adressage indirect ou une prise d'adresse de pile. Ce contrôle par motif ne couvre pas toutes les pertes d'indice. Une table `static` est adaptée aux constantes. Vérifier ensuite chaque index sur la cible. Exécuter `python3 port/ir68_codegen/test_literal_tables.py` en complément des tests de boucle.

## Écriture fixe au lieu d’un parcours de mots

Le diagnostic check_word_writes de check_stack_words complète les deux contrôles de lecture. Dans une même fonction, il rapproche une boucle de stockage de mots dans une allocation locale de 4 à 256 octets et une boucle assembleur qui écrit toujours au même déplacement de pile. Il cherche une progression de deux octets par tour et une seule écriture dans le bloc IR. La valeur peut rester constante ou avancer d’un pas immédiat identique dans les deux représentations.

Les formes reconnues sont un indice en octets, un indice en mots et un itérateur de pointeurs. Une borne immédiate doit correspondre à la taille de l’allocation. L’itérateur utilise une comparaison de registres. Le branchement de retour doit viser la boucle reconnue. Le diagnostic indique le symbole, l’allocation, l’indice, l’adresse de pile et l’étiquette. Il interrompt la compilation avant sélection des spécialisations. Aucun réassemblage automatique ne tente de deviner l’adresse manquante.

Le rapprochement se fait par fonction, forme de boucle, pas et borne. Un symbole contenant plusieurs boucles de même forme peut demander un examen manuel. Les boucles déroulées, les tailles calculées autrement, les noms de symboles non reconnus et d’autres séquences LLVM peuvent échapper à la détection. Le contrôle ne concerne que l’unité transmise au compilateur. Fournir l’IR et l’assembleur des bibliothèques séparément pour examiner leurs propres fonctions.

Dans le rendu 2D, laisser le tableau chez l’appelant et passer la tranche à une fonction non intégrée. Pour un zoom commun constant, employer une table statique. Le banc SER5 doit reprendre test_stack_stores.py par découverte unittest, les suites historiques test_stack_words et test_literal_tables et les couples LLVM et assembleur des scènes archivées. Lancer tous les essais sur la copie SSD, uniquement pendant une campagne autorisée.

## Table de structures de quatre mots

Le diagnostic check_record_indices couvre le cas observé dans la publication des effets 32 × 32 de la 0.24. Le nom LLVM d’une fonction générique peut être entouré de guillemets. La recherche reconnaît les symboles simples, y compris les noms Rust contenant le caractère dollar. Le rapprochement avec l’assembleur reste limité à la même fonction.

### Motif visé

Deux boucles parcourent le même tableau local de 16 à 256 octets. Chaque élément est une structure nommée de quatre champs i16. L’indice part de zéro, avance d’une unité et parcourt exactement la taille de l’allocation. L’initialisation écrit une constante i64. Une seconde boucle lit chaque élément et le copie dans une zone temporaire de huit octets.

Le 68000 représente chaque élément par deux mots longs. Dans le cas défectueux, les deux écritures immédiates restent aux mêmes déplacements de pile malgré la progression de huit octets du compteur. Dans la boucle d’appel, les deux lectures reprennent ces mêmes déplacements. Le diagnostic rapproche la valeur en ordre grand-boutiste, les deux adresses contiguës, la borne, le pas et les branchements de retour. La copie de destination doit être contiguë et en dehors de la plage de la table.

Le compilateur signale le symbole, l’allocation, l’indice, le déplacement de pile et les deux étiquettes. Il arrête la compilation avant spécialisation. Examiner les deux boucles ensemble. Passer la structure à une fonction non intégrée et nommer les intervalles utilisés par la publication, comme dans la version 0.25 de Quads.

### Limites et reprise

Cette règle décrit une forme précise du code LLVM et de l’assembleur. Une lecture fixe isolée, un autre agencement des champs, un parcours déroulé ou une copie en registres peuvent lui échapper. Deux tableaux similaires au sein d’une même fonction peuvent aussi produire une ambiguïté. Le contrôle n’établit aucune garantie sur les sauvegardes de registres, les indicateurs du processeur ou les autres accès de pile.

Réserver les seize scénarios de test_stack_records.py à la copie temporaire sur SER5. Le paquet du lot 24 comprend les paires IR et assembleur des scènes de la 0.22 à la 0.25. Le résultat attendu pour la 0.24 a changé. Les trois spécialisations de Quads doivent maintenant être refusées pour ce motif. La scène de la 0.25 reste attendue sans signalement de perte d’indice. Contrôler ensuite les mots réels de VRAM sur une compilation complète avant toute utilisation en cartouche.

## Remplissage local de structures de quatre mots

La vérification historique des lectures et écritures reste active. La passe optionnelle `--word-guards` traite en plus un motif de rustc 1.85.1 m68k où `[valeur; N]` répète deux écritures longues au même emplacement de pile. Elle rapproche les quatre constantes i16, l'allocation, le pas et la borne de la boucle LLVM des deux MOVE.L, de l'indice initialisé à zéro, de la taille et de la prise d'adresse dans la même fonction.

Lorsque ces conditions sont réunies, les deux écritures utilisent `(déplacement,%sp,%dN)`. Un motif reconnu qui dépasse le déplacement signé sur huit bits arrête la compilation. Utiliser alors une table statique ou fournir un tableau externe. Un autre profil de boucle conserve le traitement existant. Les tests `test_stack_records.py` couvrent l'indexation, le refus hors plage et les motifs voisins à conserver.

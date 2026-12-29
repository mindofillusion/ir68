# Couverture et spécialisation guidée par profil

Inspirée du principe de .lekktor, cette adaptation IR68 distingue deux sources d'information. Une table incluse intégralement définit les sélecteurs possibles. Les fréquences d'un parcours indiquent seulement où concentrer le travail. Aucune dépendance externe ni aucun code du programme étudié.

## Modules Rust annotés

L'[exemple](examples/lekktor.rs) traite soit des codes libres, soit des indices dans une table. Il se compile avec au moins une des options ci-dessous, avant le séparateur `--` de compiler.py. Les projets existants ne demandent aucune annotation.

- `--lekktor-record` définit `ir68_record` et génère `hit(&mut [u32; 256], u8)`. L'appelant réserve et remet à zéro les 1 024 octets de compteurs, et place les appels aux points à mesurer. Les compteurs saturent. Exporter dans l'ordre des codes, en mots de 32 bits de poids fort en premier. La signature de dispatch dans l'exemple inclut ce tampon uniquement pendant la collecte.
- `--lekktor-profile profil.bin` expose les sélecteurs observés dans `HOT`, par fréquence décroissante puis code croissant. Le module peut les essayer en premier et doit conserver son traitement complet en cas d'échec. Le compilateur ne réordonne pas les effets de bord. Collecte et lecture d'un profil sont exclusives.
- `--lekktor-table table.bin` inclut la suite non vide d'octets dans `SELECTORS` et définit `ir68_closed` et les options `ir68_tag` présentes. La condition `#[cfg(any(not(ir68_closed), ir68_tag = "3"))]` s'applique à la définition spécialisée et à ses appels. Un code absent du parcours reste compilé s'il existe dans la table. Le compilateur refuse les codes observés étrangers à la table.

Inclure le module produit avec `pub mod lk { include!(env!("IR68_LEKKTOR")); }`. Les options cfg concernent tout le module de compilation Rust. Réserver ces annotations aux seuls appels dont le sélecteur provient de la table incluse. Le compilateur ne prouve pas cette propriété dans du code arbitraire. Conserver un chemin libre séparé pour les entrées interactives, les remplacements de données et les palettes dynamiques. L'exemple utilise des indices u8 et convient aux tables de 256 entrées au plus.

Depuis l'atelier configuré, la construction suivante produit un objet sans lancer d'essai.

```bash
source port/build.sh
mkdir -p build
printf '\001\003\001' >build/ops.dat
python3 -B port/ir68_codegen/compiler.py --lekktor-table build/ops.dat \
  --out build/exemple.o -- rustc "${common[@]:2}" --crate-name lecture \
  port/ir68_codegen/examples/lekktor.rs
```

Le manifeste voisin `exemple.lekktor.json` décrit le domaine, la collecte, les codes observés, les priorités et l'empreinte SHA-256 de la table. Ce nom de sortie est réservé au compilateur. Le banc commun couvre les quatre configurations de l'exemple, y compris les indices hors tableau.

La première propriété du manifeste, `"generator": "IR68 lekktor"`, identifie la sortie. Une nouvelle compilation sans profil, collecte ni table retire uniquement le manifeste généré. Un lien ou un fichier non reconnu est préservé et bloque la génération à ce nom.

## Arbre de recherche 68000

`raytree68.py 80 --counters 0x104800` ajoute un incrément long à chaque feuille. Réserver explicitement dans le projet une zone libre de 79 × 4 octets en RAM, à une adresse paire. L'adresse indiquée sert d'exemple. Le générateur contrôle les bornes, l'appelant contrôle les conflits. Initialiser à zéro et relever avant le débordement à 2³². L'instrumentation change les indicateurs et le temps de calcul.

`raytree68.py 80 --profile rayons.bin` utilise ces 79 compteurs big-endian sans en-tête, dans l'ordre des résultats 1 à 79. Une programmation dynamique minimise le nombre pondéré de décisions sous la profondeur maximale de la dichotomie. Les feuilles restent ordonnées. Les coûts des sauts et des multiplications sur 68000 varient. Mesurer sur un autre parcours avant de retenir un profil. Sans option, l'arbre d'origine reste en place.

`--window L R` renvoie le résultat **borné** à [L, R] inclus. Ne l'utiliser que si cet écrêtage est voulu ou garanti par la géométrie. Les poids extérieurs sont reportés sur les bornes. Le [contrat des directions et des registres](coverage68.md) reste applicable. Les profils de rayons et de sélecteurs sont distincts.

# Préparer IR68 sans kit privé sur Debian 13 amd64

[Accueil](../README.md) · [Chaîne Neo Geo](README.md) · [Script](tools/bootstrap_debian.sh)

## Installation

Sur Debian 13 amd64 avec les dépôts officiels, installer les paquets suivants avec les droits d’administration.

```bash
apt-get update
apt-get install --no-install-recommends git ca-certificates curl gcc libc6-dev rustc rust-src librust-compiler-builtins-dev binutils-m68k-linux-gnu python3 python3-pil python3-llvmlite
```

Revenir ensuite à un compte ordinaire. Depuis un clone complet du dépôt, choisir un chemin **qui n’existe pas encore** dans un répertoire accessible en écriture et autorisant l’exécution. Sous WSL, préférer le système de fichiers Linux. Pour Pixel Dungeon M200, installer aussi `pasmo` et `ffmpeg` et suivre le [guide du jeu](https://github.com/mindofillusion/pixel-dungeon-neogeo/blob/main/BUILD.md). Le jeu appelle lui-même la préparation.

```bash
cd neogeo
export IR68_KIT="$HOME/ir68-debian13"
bash tools/bootstrap_debian.sh "$IR68_KIT"
bash tools/compile_scene.sh
```

Le premier script refuse de remplacer un répertoire existant. Il utilise les outils de Debian dans /usr/bin et reconstruit les métadonnées m68k de core et compiler_builtins depuis rust-src et librust-compiler-builtins-dev. Rust 1.85.1 et compiler_builtins 0.1.139 sont attendus. Seules ces deux commandes rustc activent RUSTC_BOOTSTRAP. L’option `-Zalways-encode-mir` conserve les corps nécessaires aux instanciations génériques. Les deux fichiers .rmeta sont placés dans `$IR68_KIT/lab/IR68`. La compilation de la scène utilise les sources du dépôt et produit `build/scene-ser5.tar.gz`.

Pour réutiliser le dossier, redéfinir IR68_KIT dans le nouveau terminal puis charger `source ./env.sh` depuis neogeo. Utiliser les outils système de Debian, en évitant les surcharges de rustup et les environnements Python d’autres projets. La procédure concerne la cible m68k intégrée et les outils nécessaires à M200. Elle ne fournit ni cœur Geolith instrumenté, ni BIOS, ni ressources de jeux externes, ni environnement Python du compilateur de routines IR68 23.

## Assembleur et construction hors ligne

Le script télécharge [VASM pour Linux x86_64](https://sun.hasenbraten.de/vasm/index.php?view=binrel) et vérifie l’archive avant extraction. La licence de l’éditeur est extraite dans `$IR68_KIT/LICENSE`. Conserver `$IR68_KIT/vasm.tar.gz` pour une installation ultérieure hors ligne. Après installation des paquets, la variable VASM_ARCHIVE permet d’utiliser une copie locale de cette archive intacte.

```bash
VASM_ARCHIVE="$HOME/archives/vasm.tar.gz" bash tools/bootstrap_debian.sh "$HOME/ir68-offline"
```

SHA-256 attendu de l’archive Linux du 31 décembre 2026, `d08bb418a5ac4607dc5135020b1cd246e2f5c5aee46a137a389511acb57555ae`. L’adresse de publication de l’éditeur peut changer de contenu. En cas d’écart, utiliser la copie conservée ou qualifier à nouveau la nouvelle version. Le script s’arrête avant exécution si l’empreinte diffère.

## Vérification

Le [bilan de Pixel Dungeon M200](https://github.com/mindofillusion/pixel-dungeon-neogeo/blob/main/BUILD.md) détaille les essais du 31 décembre 2026. La construction depuis les deux clones publics a reproduit les trois cartouches à l’octet près. Le SER5 a validé 281 scénarios sur 281 sous Geolith. Le [lanceur public](https://github.com/mindofillusion/pixel-dungeon-neogeo/blob/main/GEOLITH.md) compile Geolith et récupère les trois ROM M200. Seuls les BIOS AES et MVS sont à fournir pour les essais. La compilation du jeu n’en dépend pas.

Le 31 décembre 2026, la préparation et la compilation de la scène 2D ont abouti sous un compte sans privilèges dans une racine Debian 13 isolée, sans montage de l’atelier. L’absence de fichiers intermédiaires préexistants est importante pour reproduire ce contrôle. La relance sur un dossier existant a été refusée comme prévu.

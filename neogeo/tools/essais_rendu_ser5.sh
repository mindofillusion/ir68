#!/usr/bin/env bash
# Objets de rendu du profil Rust 1.85.1. Lancer depuis la copie dédiée sur le SSD de SER5.
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd -P)
base="$HOME/neo-atelier-temp"
if [[ $(hostname) != ser5-infra || "$root" != "$base/"* ]]; then
    echo "Copie temporaire sur le SSD de ser5-infra requise" >&2
    exit 1
fi
exec 9>"$base/.vgr-essais.lock"
flock -w 1800 9
cd "$root"
source ./env.sh
source port/build.sh
unset IR68_SRET_LIBS IR68_COMPACT PYTHONOPTIMIZE
mkdir -p build
work=$(mktemp -d "$root/build/rendu.XXXXXXXX")
export TMPDIR="$work" TEMP="$work" TMP="$work" XDG_CACHE_HOME="$work/cache"
echo "Résultats dans $work"
cg="$root/port/ir68_codegen"
bash tools/compile_scene.sh
raw="$root/build/scene"
out="$work/copies"
python3 -B "$cg/test_guard_rlib68.py"
python3 -B "$cg/audit68.py" --out "$work/avant.json" "$raw"/libir68_{2,3}d.rlib
python3 -B "$cg/guard_rlib68.py" --out "$out" "$raw"/libir68_{2,3}d.rlib
python3 -B "$cg/audit68.py" --out "$work/apres.json" "$out"/libir68_{2,3}d.rlib
if python3 -B "$cg/guard_rlib68.py" --out "$work/double" "$out/libir68_2d.rlib" >"$work/refus" 2>&1; then
    echo "La double application devait échouer" >&2
    exit 1
fi
grep -q "Objet hors profil" "$work/refus"
test ! -e "$work/double"
args=("${common[@]:2}" -L "dependency=$out")
proof=()
for name in ir68_3d ir68_portal pad68 audio68 ir68_fps ir68_2d; do
    lib="$out/lib$name.rlib"
    if [[ ! -f "$lib" ]]; then cp "$raw/lib$name.rlib" "$lib"; fi
    args+=(--extern "$name=$lib")
    proof+=(--sret-rlib "$lib")
done
python3 -B "$cg/compiler.py" --branches relax "${proof[@]}" --require-sret \
    --out "$work/scene.o" -- rustc "${args[@]}" --crate-name scene26 port/ir68_2d/examples/scene.rs
python3 -B "$cg/run_raster68.py" "$out"
python3 -B "$cg/run_motion2d68.py" "$out/libir68_2d.rlib"
python3 -B "$cg/run_scroll68.py" "$out"
echo "Banc de rendu terminé"

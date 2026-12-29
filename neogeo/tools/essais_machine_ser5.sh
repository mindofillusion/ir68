#!/usr/bin/env bash
# Bancs machine des lots IR68. Lancer depuis la copie dédiée sur le SSD de SER5.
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
work=$(mktemp -d "$root/build/machine.XXXXXXXX")
export TMPDIR="$work" TEMP="$work" TMP="$work" XDG_CACHE_HOME="$work/cache"
echo "Résultats dans $work"
cd "$work"
cg="$root/port/ir68_codegen"
# Omettre --cfg ir68_frontier, qui exige les ressources du projet de jeu.
target=("${common[@]:2}")
args=("${target[@]}" -L "dependency=$work")
proof=()
for name in ir68_3d ir68_portal pad68 audio68 ir68_fps ir68_2d; do
    src="$root/port/$name/lib.rs"
    if [[ ! -f "$src" ]]; then src="$root/port/$name/src/lib.rs"; fi
    if [[ "$name" == ir68_2d ]]; then
        rustc "${args[@]}" --crate-name ir68_2d --emit=llvm-ir=library.ll "$src"
    fi
    lib="$work/lib$name.rlib"
    rustc "${args[@]}" --crate-name "$name" "$src" -o "$lib"
    args+=(--extern "$name=$lib")
    proof+=(--sret-rlib "$lib")
done

two="$work/libir68_2d.rlib"
three="$work/libir68_3d.rlib"
driver=(python3 -B "$cg/compiler.py" --branches relax)
scene=(rustc "${args[@]}" --crate-name scene26 "$root/port/ir68_2d/examples/scene.rs")
bench=(rustc "${target[@]}" -L "dependency=$work" --extern "ir68_2d=$two")
"${driver[@]}" --out plain.o -- "${scene[@]}"
IR68_COMPACT=1 "${driver[@]}" --audit-rlib "$two" --audit-rlib "$three" --out reduced.o -- "${scene[@]}"
IR68_COMPACT=1 "${driver[@]}" "${proof[@]}" --require-sret --out guarded.o -- "${scene[@]}"

# Résultats indirects et refus d'une archive qui ne contient pas la définition.
"${driver[@]}" --out before.o -- "${bench[@]}" "$cg/bench_sret68.rs"
"${driver[@]}" --sret-rlib "$two" --require-sret --out after.o -- "${bench[@]}" "$cg/bench_sret68.rs"
IR68_SRET_LIBS="$two" "${driver[@]}" --out compat.o -- "${bench[@]}" "$cg/bench_sret68.rs"
cmp after.o compat.o
if "${driver[@]}" --sret-rlib "$three" --require-sret --out refused.o -- "${bench[@]}" "$cg/bench_sret68.rs" >refusal.log 2>&1; then
    echo "La définition absente aurait dû être refusée" >&2
    exit 1
fi
grep -q "Retours indirects non vérifiés" refusal.log
test ! -f refused.o
python3 -B "$cg/run_sret68.py" "$two" before.o after.o guarded.o
python3 -B "$cg/run_motion2d68.py" "$two"
python3 -B "$cg/run_scroll68.py" "$work"
python3 -B "$cg/run_preload68.py" "$two" library.ll
python3 -B "$cg/run_slots68.py" "$two" reduced.o

# Scène, tuiles, adresses ROM et produits signés.
"${driver[@]}" --out scb-normal.o -- "${bench[@]}" "$cg/bench_scb1.rs"
IR68_COMPACT=1 "${driver[@]}" --out scb.o -- "${bench[@]}" "$cg/bench_scb1.rs"
python3 -B "$cg/run_compact68.py" plain.rust.o reduced.rust.o scb-normal.o scb.o
"${driver[@]}" --check-link --out tiles.o -- "${bench[@]}" "$root/port/ir68_2d/examples/rom24.rs"
IR68_ROM24_OBJECT="$work/tiles.o" python3 -B "$root/console/run_rom24.py" -v
"${driver[@]}" --out normal.o -- "${bench[@]}" "$cg/products.rs"
"${driver[@]}" --no-register-cache --out nocache.o -- "${bench[@]}" "$cg/products.rs"
python3 -B "$cg/run_products68.py" normal.o nocache.o >products-run.json

# Parcours et calculs fixes.
for name in arrays68 masks68 saturate68 truth68; do
    "${driver[@]}" --out "$name.o" -- "${bench[@]}" "$cg/bench_$name.rs"
done
"${driver[@]}" --no-dbra --out subq.o -- "${bench[@]}" "$cg/bench_arrays68.rs"
python3 -B "$cg/run_arrays68.py" arrays68.rust.o arrays68.o subq.o
python3 -B "$cg/run_masks68.py" masks68.rust.o masks68.o
python3 -B "$cg/run_saturate68.py" saturate68.rust.o saturate68.o
python3 -B "$cg/run_truth68.py" truth68.o

for name in ir68_motion ir68_guide ir68_race; do
    rustc "${target[@]}" --crate-name "$name" "$root/port/$name/lib.rs" -o "lib$name.rlib"
done
"${driver[@]}" --out motion.o -- rustc "${target[@]}" --extern "ir68_motion=$work/libir68_motion.rlib" "$cg/bench_motion68.rs"
python3 -B "$cg/run_motion68.py" motion.rust.o motion.o
"${driver[@]}" --out easing.o -- rustc "${target[@]}" --extern "ir68_guide=$work/libir68_guide.rlib" \
    --extern "ir68_race=$work/libir68_race.rlib" "$cg/bench_ease68.rs"
python3 -B "$cg/run_ease68.py" easing.rust.o easing.o libir68_guide.rlib libir68_race.rlib
echo "Bancs machine terminés dans $work"

#!/usr/bin/env bash
# Produire les deux entrées du banc du compilateur à partir de la scène Rust.
set -euo pipefail
source ./env.sh
source port/build.sh
out="$PWD/build/scene"
mkdir -p "$out"
args=("${common[@]:2}" -L "dependency=$out")
for name in ir68_3d ir68_portal pad68 audio68 ir68_fps ir68_2d; do
    src="port/$name/lib.rs"
    if [[ ! -f "$src" ]]; then src="port/$name/src/lib.rs"; fi
    rustc "${args[@]}" --crate-name "$name" "$src" -o "$out/lib$name.rlib"
    args+=(--extern "$name=$out/lib$name.rlib")
done
rustc "${args[@]}" --crate-name scene26 --emit="llvm-ir=$out/scene26.ll,asm=$out/scene26.s" port/ir68_2d/examples/scene.rs
tar -C "$out" -czf build/scene-ser5.tar.gz scene26.ll scene26.s

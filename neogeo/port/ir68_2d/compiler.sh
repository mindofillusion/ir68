#!/usr/bin/env bash
# Depuis la racine de l'atelier. Compilation seule.
set -eo pipefail
source ./env.sh
export PATH="$PWD/sysroot/usr/bin:$PATH"
source <(grep '^common=' port/build.sh)
set -u
for arch in host m68k; do
 out="$PWD/tmp/ir68_2d/0.28/$arch"
 mkdir -p "$out"
 args=(--edition=2021 -O --crate-type=rlib)
 if [[ $arch == m68k ]]; then args=("${common[@]:2}"); fi
 args+=(-L "dependency=$out")
 for name in ir68_3d ir68_portal pad68 audio68 ir68_fps ir68_2d; do
  src="port/$name/lib.rs"
  case $name in pad68|audio68|ir68_2d) src="port/$name/src/lib.rs";; esac
  rustc "${args[@]}" --crate-name "$name" "$src" -o "$out/lib$name.rlib"
  args+=(--extern "$name=$out/lib$name.rlib")
 done
 rustc "${args[@]}" --emit=obj --crate-name scene port/ir68_2d/examples/scene.rs -o "$out/scene.o"
 echo "$out/scene.o"
done

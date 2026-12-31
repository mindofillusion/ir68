#!/usr/bin/env bash
# Debian 13 amd64. Create a fresh IR68 tool directory without a private SDK.
set -euo pipefail
export PATH=/usr/bin:/bin LC_ALL=C
unset LD_LIBRARY_PATH PYTHONPATH PYTHONHOME RUSTFLAGS RUSTC_BOOTSTRAP
export PYTHONNOUSERSITE=1 PYTHONDONTWRITEBYTECODE=1
if [[ $# != 1 || -z $1 ]]; then echo "Usage: bash bootstrap_debian.sh NEW_DIRECTORY" >&2; exit 2; fi
if [[ $(uname -m) != x86_64 ]]; then echo "Requires Debian 13 amd64" >&2; exit 1; fi
for cmd in git python3 rustc gcc m68k-linux-gnu-as tar sha256sum; do
    command -v "$cmd" >/dev/null || { echo "Missing: $cmd (see DEBIAN.md)" >&2; exit 1; }
done
src=/usr/src/rustc-1.85.1
builtins=/usr/share/cargo/registry/compiler_builtins-0.1.139
if [[ $(rustc --version) != 'rustc 1.85.1 '* || ! -f $builtins/src/lib.rs || ! -f $src/library/core/src/lib.rs ]]; then
    echo "Expected Debian 13 rustc, rust-src and librust-compiler-builtins-dev (see DEBIAN.md)" >&2
    exit 1
fi
python3 -c 'from PIL import Image, ImageDraw; import llvmlite.binding'

mkdir -- "$1"
B=$(realpath -- "$1")
mkdir -p "$B/lab/IR68"
if [[ -n ${VASM_ARCHIVE:-} ]]; then
    cp "$VASM_ARCHIVE" "$B/vasm.tar.gz"
else
    curl -fsSL --proto '=https' --proto-redir '=https' --retry 2 -o "$B/vasm.tar.gz" https://sun.hasenbraten.de/vasm/bin/rel/vasmm68k_mot_linux.tar.gz
fi
cd "$B"
echo 'd08bb418a5ac4607dc5135020b1cd246e2f5c5aee46a137a389511acb57555ae  vasm.tar.gz' | sha256sum -c -
tar xzf vasm.tar.gz vasmm68k_mot LICENSE
chmod u+x vasmm68k_mot
# Rebuild the target metadata. Only these two rustc calls use bootstrap.
args=(--edition 2021 --target m68k-unknown-linux-gnu --crate-type rlib -Cpanic=abort -O -Zalways-encode-mir --emit metadata)
RUSTC_BOOTSTRAP=1 rustc "${args[@]}" --crate-name core "$src/library/core/src/lib.rs" -o lab/IR68/libcore-m68k.rmeta
RUSTC_BOOTSTRAP=1 rustc "${args[@]}" --crate-name compiler_builtins --extern core=lab/IR68/libcore-m68k.rmeta --cfg 'feature="compiler-builtins"' "$builtins/src/lib.rs" -o lab/IR68/libcompiler_builtins-m68k.rmeta

echo "IR68_KIT=$B"

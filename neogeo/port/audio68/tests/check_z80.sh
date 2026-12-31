#!/bin/bash
# Prévoir rustc, Pasmo et le coeur Z80 de Geolith. Aucun BIOS nécessaire.
set -euo pipefail
src="$(cd "$(dirname "$0")/.." && pwd)"
core="$(cd "${Z80_CORE:? Z80_CORE doit désigner le dossier de z80.c et z80.h}" && pwd)"
rc="${RUSTC:-rustc}"
asm="${PASMO:-pasmo}"
work="${1:-$(mktemp -d)}"
mkdir -p "$work"
cd "$work"
"$rc" --edition=2021 --crate-name audio68 --crate-type rlib "$src/src/lib.rs" -o libaudio68.rlib
cp "$src/driver/"{audio68,interactive}.asm .
cc -O2 -Wall -Wextra -I "$core" "$src/tests/interactive_z80.c" "$core/z80.c" -o check
for name in interactive landmarks; do
    "$rc" --edition=2021 "$src/examples/$name.rs" --extern audio68=libaudio68.rlib -o "$name"
    "./$name"
    "$asm" --bin interactive.asm "$name.bin" "$name.sym"
    if [ "$name" = interactive ]; then
        ./check interactive.bin
        "$asm" --bin audio68.asm standard.bin
    else
        ./check landmarks.bin trace >pages.csv
        wc -c markers.bin landmarks.bin
    fi
done
printf 'Résultats dans %s\n' "$PWD"

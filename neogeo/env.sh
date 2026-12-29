# À charger depuis la racine d'une copie de travail Linux.
export IR68_KIT="${IR68_KIT:-$PWD}"
export PATH="$IR68_KIT/sysroot/usr/bin:$PATH"
export PYTHONPATH="$PWD/console:$PWD/port/ir68_codegen:$IR68_KIT/sysroot/usr/lib/python3/dist-packages${PYTHONPATH:+:$PYTHONPATH}"
export LD_LIBRARY_PATH="$IR68_KIT/sysroot/usr/lib/x86_64-linux-gnu:$IR68_KIT/tmp/ir68-as/usr/lib/x86_64-linux-gnu${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export PYTHONDONTWRITEBYTECODE=1
export TMPDIR="$PWD/tmp" TMP="$PWD/tmp" TEMP="$PWD/tmp"
mkdir -p "$TMPDIR"
export IR68_VASM="${IR68_VASM:-$IR68_KIT/vasmm68k_mot}"
if [[ -x "$IR68_KIT/tmp/ir68-as/usr/bin/m68k-linux-gnu-as" ]]; then
    export IR68_AS="${IR68_AS:-$IR68_KIT/tmp/ir68-as/usr/bin/m68k-linux-gnu-as}"
fi

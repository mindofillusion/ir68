set -euo pipefail
source env.sh
export PATH="$PWD/sysroot/usr/bin:$PATH" PYTHONPATH="$PWD/console:$PWD/port/ir68_codegen:$PYTHONPATH"
source <(grep '^common=' port/build.sh)
d=$(mktemp -d)
trap 'rm -f "$d"/probe.* "$d"/camera.* "$d/compact" "$d/tree" "$d/libhost.rlib"; rmdir "$d"' EXIT
cat > "$d/probe.rs" <<'RS'
#![no_std]
#[no_mangle] pub extern "C" fn ir68_init(){}
#[no_mangle] pub extern "C" fn ir68_frame(){}
#[no_mangle]
pub unsafe extern "C" fn transform_xyz(src:*const i32,dst:*mut u32,len:u32,s:u32) {
    ir68_3d::projection_batch::write_band(src,dst,len,s)
}
RS
python3 port/ir68_codegen/compiler.py --out "$d/probe.o" -- rustc "${common[@]:2}" --extern "ir68_3d=$1" "$d/probe.rs"
cat > "$d/camera.rs" <<'RS'
#![no_std]
#[no_mangle] pub extern "C" fn ir68_init(){}
#[no_mangle] pub extern "C" fn ir68_frame(){}
#[no_mangle]
pub fn camera(p:&[[i32;3]],out:&mut [u32])->bool {
    ir68_3d::projection_batch::project_many::<160,112>(p,out)
}
RS
python3 port/ir68_codegen/compiler.py --out "$d/camera.o" -- rustc "${common[@]:2}" --extern "ir68_3d=$1" "$d/camera.rs"
rustc --edition 2021 --crate-name ir68_3d --crate-type rlib -O port/ir68_3d/lib.rs -o "$d/libhost.rlib"
rustc --edition 2021 -O --extern ir68_3d="$d/libhost.rlib" port/ir68_codegen/vertices.rs -o "$d/compact"
rustc --edition 2021 -O --extern ir68_3d="$d/libhost.rlib" port/ir68_codegen/fix_tree.rs -o "$d/tree"
python3 -O port/ir68_codegen/test_render3d.py "$d/probe.o" "$d"

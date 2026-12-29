param([string]$RustLibrary="",[switch]$HostOnly)
$ErrorActionPreference='Stop'
Set-Location -LiteralPath $PSScriptRoot
New-Item -ItemType Directory -Force obj | Out-Null
$env:TEMP=$env:TMP=$env:TMPDIR=$env:LOCALAPPDATA=$env:XDG_CACHE_HOME="$PSScriptRoot\obj"
$env:CARGO_HOME="$PSScriptRoot\.cargo-local"
$env:CARGO_TARGET_DIR="$PSScriptRoot\target"
$tools="$HOME\.rustup\toolchains\stable-x86_64-pc-windows-msvc\bin"
$env:RUSTC="$tools\rustc.exe"
$env:CARGO_NET_OFFLINE='true'
& "$tools\cargo.exe" build --offline --release --lib --example scene -p ir68_2d
if ($LASTEXITCODE) {throw 'Compilation hôte'}
if ($HostOnly) {return}
$rust=$env:RUSTC
if (!(Test-Path -LiteralPath "$RustLibrary/core/src/lib.rs")) { throw 'Fournir le chemin rust-src/library avec -RustLibrary' }
if ((& $rust --version) -notlike 'rustc 1.98.1 *') { throw 'Compilation 68000 prévue avec Rust 1.98.1' }
$env:RUSTC_BOOTSTRAP='1'
$lib=$RustLibrary
$opts=@('--target','m68k-unknown-linux-gnu','-Ctarget-cpu=M68000','-Crelocation-model=static','-Copt-level=s','-Ccode-model=large','-Cpanic=abort','-Coverflow-checks=off','-Ccodegen-units=1','--crate-type=rlib','-L','dependency=obj/m68k')
function Invoke-Compile68([string[]]$params) {
 & $rust @opts @params 2>> obj/m68k/diagnostic.txt
 if ($LASTEXITCODE) {Get-Content obj/m68k/diagnostic.txt -First 16;throw "rustc $params"}
}
New-Item -ItemType Directory obj/m68k -Force | Out-Null
Invoke-Compile68 @('--edition=2024','--emit=metadata','-Zalways-encode-mir','--crate-name','core',"$lib/core/src/lib.rs",'-o','obj/m68k/libcore.rmeta')
Invoke-Compile68 @('--edition=2024','--emit=metadata','-Zalways-encode-mir','--crate-name','compiler_builtins','--extern','core=obj/m68k/libcore.rmeta','--cfg','feature="compiler-builtins"',"$lib/compiler-builtins/compiler-builtins/src/lib.rs",'-o','obj/m68k/libcompiler_builtins.rmeta')
$opts+=@('--edition=2021','--extern','core=obj/m68k/libcore.rmeta','--extern','compiler_builtins=obj/m68k/libcompiler_builtins.rmeta')

Set-Content -LiteralPath obj/m68k/diagnostic.txt -Value ''
foreach($crate in @('ir68_3d','ir68_portal','pad68','audio68','ir68_fps','ir68_2d')) {
 $file="../$crate/lib.rs"
 if ($crate -in @('pad68','audio68')) {$file="../$crate/src/lib.rs"}
 if ($crate -eq 'ir68_2d') {$file='src/lib.rs'}
 $out="obj/m68k/lib$crate.rlib"
 Invoke-Compile68 @('--emit=link','--crate-name',$crate,$file,'-o',$out)
 $opts+=@('--extern',"$crate=$out")
}
Invoke-Compile68 @('--emit=obj','--crate-name','scene','examples/scene.rs','-o','obj/m68k/scene.o')
Get-ChildItem obj/m68k/*.rlib,obj/m68k/scene.o | Select-Object Name,Length

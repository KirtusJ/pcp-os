# Build from a source checkout with rustc for x86_64-pc-windows-msvc.
# A full Visual Studio installation is unnecessary. No dependency downloads.
param([string]$Rustc="rustc.exe", [switch]$SkipCheck)
$ErrorActionPreference="Stop"
Push-Location $PSScriptRoot
try {
    $sysroot=(& $Rustc --print sysroot)
    if ($LASTEXITCODE -ne 0) {throw "rustc did not return a sysroot"}
    $linker=Join-Path $sysroot 'lib\rustlib\x86_64-pc-windows-msvc\bin\rust-lld.exe'
    if (!(Test-Path -LiteralPath $linker)) {throw "Install the Windows x64 MSVC Rust toolchain with rust-lld"}
    New-Item -ItemType Directory -Path build -Force |Out-Null
    $out=Join-Path $PSScriptRoot 'build\SolAverno.exe'
    & $Rustc --edition=2021 --target=x86_64-pc-windows-msvc -Copt-level=3 -Cpanic=abort -Ccodegen-units=1 -Clinker-flavor=lld-link "-Clinker=$linker" -Clink-arg=/ENTRY:sol_main -Clink-arg=/SUBSYSTEM:WINDOWS -Clink-arg=/NODEFAULTLIB -Clink-arg=/STACK:8388608 -Clink-arg=/BREPRO -Clink-arg=/DEBUG:NONE -Cstrip=symbols src/windows.rs -o build/SolAverno.exe
    if ($LASTEXITCODE -ne 0) { throw "Windows compile or link failed" }
    if (!$SkipCheck) {
        $p=Start-Process -FilePath $out -ArgumentList '--check' -WindowStyle Hidden -PassThru
        if (!$p.WaitForExit(90000)) { throw "Smoke test timed out, process $($p.Id)" }
        if ($p.ExitCode -ne 0) { throw "Standalone check failed, exit $($p.ExitCode)" }
    }
    Get-FileHash -Algorithm SHA256 -LiteralPath $out
} finally {
    Pop-Location
}

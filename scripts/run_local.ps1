$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
    throw "Rust is missing. Install it from https://rustup.rs together with the Visual Studio C++ build tools"
}
if (-not (Test-Path .venv)) { python -m venv .venv }
$env:VIRTUAL_ENV = (Resolve-Path .venv).Path
& .venv\Scripts\python.exe -m pip install --quiet -r requirements-dev.txt
if ($LASTEXITCODE -ne 0) { throw "pip could not install the requirements" }
& .venv\Scripts\maturin.exe develop --release --manifest-path engine\Cargo.toml
if ($LASTEXITCODE -ne 0) { throw "the engine did not compile" }
& .venv\Scripts\python.exe -m web

#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
command -v cargo >/dev/null || { echo "Rust is missing. Install it from https://rustup.rs"; exit 1; }
[ -d .venv ] || python3 -m venv .venv
.venv/bin/pip install --quiet -r requirements-dev.txt
VIRTUAL_ENV="$PWD/.venv" .venv/bin/maturin develop --release --manifest-path engine/Cargo.toml
.venv/bin/python -m web

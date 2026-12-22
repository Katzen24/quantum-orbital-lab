#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
output="${TMPDIR:-/tmp}/orbital-kernels"

echo "language,kernel,best_ms,checksum"
cargo run --quiet --release --manifest-path engine/Cargo.toml --example benchmark | sed 's/^/rust,/'
for compiler in g++ clang++; do
    if command -v "$compiler" >/dev/null; then
        "$compiler" -std=c++20 -O3 -o "$output" benchmarks/kernels.cpp
        "$output" | sed "s/^/$compiler,/"
    fi
done

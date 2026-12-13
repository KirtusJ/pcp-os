#!/bin/sh
# Run from any directory. Pass RUSTC to select a specific compiler.
set -eu
cd "$(dirname "$0")"
mkdir -p build
"${RUSTC:-rustc}" --edition=2021 --target=x86_64-unknown-none \
    -Copt-level=3 -Cpanic=abort -Ccodegen-units=1 \
    -Crelocation-model=static -Ccode-model=large \
    -Clink-arg=-Tguest.ld -Clink-arg=--build-id=none -Clink-arg=-z \
    -Clink-arg=max-page-size=4096 -Cstrip=symbols \
    src/native.rs -o build/solaverno.elf

#!/usr/bin/env bash
# Builds prisma-illya.exe on Windows with MinGW-w64 (MSYS2), SDL3 built from source and linked in.
#   MINGW=/c/msys64/mingw64 scripts/build-windows.sh [cargo options]
set -euo pipefail
mingw=${MINGW:-/c/msys64/mingw64}
export PATH="$mingw/bin:$PATH"
# SDL3's build script cuts its library path at the first space, so the build folder needs none.
if [[ -z "${CARGO_TARGET_DIR:-}" ]]; then
    if [[ "$PWD" == *" "* ]]; then
        export CARGO_TARGET_DIR="${LOCALAPPDATA:-$HOME}/prisma-illya-pc/target"
    else
        export CARGO_TARGET_DIR="$PWD/target"
    fi
fi
mkdir -p "$CARGO_TARGET_DIR/mingw-imports"
# Rust links with its own MinGW libraries, since programs linked with an older MinGW, such as the gcc 13 of an old MSYS2, crash when they start.
# They lack three import libraries that SDL3 needs, which come from the MinGW installed.
for lib in imm32 version dinput8; do
    cp "$mingw/lib/lib$lib.a" "$CARGO_TARGET_DIR/mingw-imports/"
done
export CARGO_ENCODED_RUSTFLAGS="-Clink-self-contained=yes"$'\x1f'"-Lnative=$CARGO_TARGET_DIR/mingw-imports"
export CMAKE_GENERATOR="MinGW Makefiles"
cargo build --release --features bundled-sdl "$@"
echo "$CARGO_TARGET_DIR/release/prisma-illya.exe"

#!/usr/bin/env bash
# T526-linux: type-check and lint the desktop app for Linux from Windows (Git Bash), without a Linux system.
# Needs `rustup target add x86_64-unknown-linux-gnu`. psm (through stacker) runs a C compiler and some build scripts
# ask pkg-config; stand-in.cmd answers them and writes empty output files. `cargo check`/`clippy` never link, so
# nothing they write is used. This proves the Rust code compiles for Linux, not that it links or runs.
set -euo pipefail
here="$(cygpath -w "$(cd "$(dirname "$0")" && pwd)")"
export CC_x86_64_unknown_linux_gnu="$here\stand-in.cmd"
export AR_x86_64_unknown_linux_gnu="$here\stand-in.cmd"
export PKG_CONFIG="$here\stand-in.cmd"
export PKG_CONFIG_ALLOW_CROSS=1
cargo clippy -p sheaf-app --all-targets --target x86_64-unknown-linux-gnu -- -D warnings

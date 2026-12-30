# shellcheck shell=bash
# The Rust compiler for the web build, inside the root folder. usage: source rust_env.sh   (installs it the first time)
: "${SLICERS:?set SLICERS to your root folder first}"
source "$(dirname "${BASH_SOURCE[0]}")/where.sh"
export RUSTUP_HOME=$SLICERS/env/rust/rustup CARGO_HOME=$SLICERS/env/rust/cargo RUSTUP_TOOLCHAIN=1.100.0
if [ ! -d "$RUSTUP_HOME/toolchains" ]; then
  "$HOME/.cargo/bin/rustup" toolchain install $RUSTUP_TOOLCHAIN --profile minimal --component rust-src,clippy,rustfmt --target wasm32-unknown-emscripten,wasm32-unknown-unknown --no-self-update
  RUSTC_BOOTSTRAP=1 "$HOME/.cargo/bin/cargo" fetch --locked --manifest-path "$RUSTUP_HOME/toolchains/$RUSTUP_TOOLCHAIN-x86_64-unknown-linux-gnu/lib/rustlib/src/rust/library/Cargo.toml"   # the parts of Rust itself, for threads
  "$HOME/.cargo/bin/cargo" fetch --locked --manifest-path "$ORCA/src/oneslicer-rs/Cargo.toml"
fi
export PATH=$HOME/.cargo/bin:$PATH

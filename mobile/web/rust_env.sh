# shellcheck shell=bash
# The Rust compiler for the web build, inside the root folder. usage: source rust_env.sh
# It is never downloaded on the way: only setup.sh gets it, which says so with GET_RUST=1. Any other script stops and names the folder to link instead.
: "${SLICERS:?set SLICERS to your root folder first}"
source "$(dirname "${BASH_SOURCE[0]}")/where.sh"
export RUSTUP_HOME=$SLICERS/env/rust/rustup CARGO_HOME=$SLICERS/env/rust/cargo RUSTUP_TOOLCHAIN=1.100.0
if [ ! -d "$RUSTUP_HOME/toolchains" ] && [ -z "${GET_RUST:-}" ]; then
  _there=$(ls -d "$SLICERS"/../*/env/rust/rustup/toolchains 2>/dev/null | head -1)   # another copy of the project beside this one
  echo "There is no Rust toolchain in $SLICERS/env/rust. Nothing was downloaded." >&2
  if [ -n "$_there" ]; then echo "Link the one that is there:  mkdir -p \"$SLICERS/env\" && ln -s \"$(readlink -f "${_there%/rustup/toolchains}")\" \"$SLICERS/env/rust\"" >&2; else echo "Link env/rust of another copy of the project to that place." >&2; fi
  echo "Or get one, about 900 MB:  SLICERS=\"$SLICERS\" $(dirname "${BASH_SOURCE[0]}")/setup.sh" >&2
  exit 1
fi
if [ ! -d "$RUSTUP_HOME/toolchains" ]; then
  "$HOME/.cargo/bin/rustup" toolchain install $RUSTUP_TOOLCHAIN --profile minimal --component rust-src,clippy,rustfmt --target wasm32-unknown-emscripten,wasm32-unknown-unknown --no-self-update
  RUSTC_BOOTSTRAP=1 "$HOME/.cargo/bin/cargo" fetch --locked --manifest-path "$RUSTUP_HOME/toolchains/$RUSTUP_TOOLCHAIN-x86_64-unknown-linux-gnu/lib/rustlib/src/rust/library/Cargo.toml"   # the parts of Rust itself, for threads
fi
export PATH=$HOME/.cargo/bin:$PATH
# the crates of the engine's Rust parts, again when their list has changed: the build itself has no network
_list=$ORCA/src/oneslicer-rs/Cargo.lock
cmp -s "$_list" "$CARGO_HOME/fetched.lock" || { "$HOME/.cargo/bin/cargo" fetch --locked --manifest-path "${_list%.lock}.toml" && cp "$_list" "$CARGO_HOME/fetched.lock"; }

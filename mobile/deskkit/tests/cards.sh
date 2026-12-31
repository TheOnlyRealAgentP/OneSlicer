#!/usr/bin/env bash
# The card test on real file systems: a drive of 1 MB, a read-only one and a folder that is no drive, in a sandbox.
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
bin=$(PATH="$HOME/.cargo/bin:$PATH" cargo test --offline --no-run --message-format=json --lib 2>/dev/null | python3 -Ic 'import json,sys; print([m["executable"] for m in map(json.loads,sys.stdin) if m.get("executable")][0])')
ro=$(mktemp -d); trap 'rmdir "$ro"' EXIT
systemd-run --user --scope -q -p MemoryMax=1G -p MemorySwapMax=0 bwrap --die-with-parent --ro-bind / / --dev /dev --proc /proc --tmpfs /media --size 1048576 --tmpfs /media/small --ro-bind "$ro" /media/locked "$bin" --exact cards::tests::on_real_drives --ignored

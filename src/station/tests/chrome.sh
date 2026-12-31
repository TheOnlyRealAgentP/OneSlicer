#!/usr/bin/env bash
# The station and a real Chrome, in a network of their own without a way out. usage: chrome.sh CHROME NODE_MODULES WASM_BINDGEN
# CHROME: "Chrome for Testing"; NODE_MODULES: a folder with puppeteer-core
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); T=${CARGO_TARGET_DIR:-$H/../target}; W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
(cd "$H/.." && cargo build --release --features more-standins --bin try-station)
(cd "$H/page" && cargo build --release --target wasm32-unknown-unknown)
"$3" --target web --no-typescript --out-name page --out-dir "$W" "$T/wasm32-unknown-unknown/release/station_test_page.wasm"
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 2 -subj /CN=page.example -addext subjectAltName=DNS:page.example,DNS:other.example -keyout "$W/key.pem" -out "$W/cert.pem" 2>/dev/null
ls -l "$W/page_bg.wasm" | awk '{print "client in the page:", int($5/1024), "KB"}'
unshare -rn bash -c 'ip link set lo up; ip link add home type dummy; ip addr add 192.168.77.20/24 dev home; ip addr add 203.0.113.5/32 dev home; ip link set home up; exec "$@"' _ \
  node "$H/chrome.mjs" "$W" "$1" "$2" "$T/release/try-station" "$W/key.pem" "$W/cert.pem"

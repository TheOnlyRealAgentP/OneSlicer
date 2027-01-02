#!/usr/bin/env bash
# The page and a print station with simulated printers, in a network of their own without a way out. Nothing real is ever contacted.
# The default route leads into an interface that is not there either: a browser only plays video over the way it would go out.
# usage: station.sh PROGRAM NODE [options of station.mjs]     PROGRAM: try-station (cargo build --release --features standins --bin try-station in src/station)
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); W=$(mktemp -d); trap 'rm -rf "$W"' EXIT; P=$1 N=$2; shift 2
openssl req -x509 -newkey ec -pkeyopt ec_paramgen_curve:P-256 -nodes -days 2 -subj /CN=page.example -addext subjectAltName=DNS:page.example -keyout "$W/key.pem" -out "$W/cert.pem" 2>/dev/null
unshare -rn bash -c 'ip link set lo up; ip link add home type dummy; ip addr add 192.168.77.20/24 dev home; ip addr add 203.0.113.5/32 dev home; ip link set home up; ip route add default dev home; exec "$@"' _ "$N" "$H/station.mjs" --station "$P" --key "$W/key.pem" --cert "$W/cert.pem" "$@"

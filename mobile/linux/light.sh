#!/usr/bin/env bash
# Runs a small job at once, in the background's place and never with more memory than it says. usage: light.sh GB NAME command...
set -euo pipefail
GB=$1; NAME=$2; shift 2
exec systemd-run --user --scope -q --unit="slicer-light-$NAME-$$" -p MemoryMax="$(awk "BEGIN{print int($GB*1024)}")M" -p MemorySwapMax=512M -p CPUWeight=20 -p IOWeight=20 nice -n 15 "$@"

# shellcheck shell=bash
# Where the engine's source is, sourced by the other scripts: ../../work/orca in the working folders, two levels up in the public repository. -> $ORCA
_w=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
ORCA=$_w/../../work/orca; [ -f "$ORCA/version.inc" ] || ORCA=$_w/../..
ORCA=$(realpath "$ORCA"); [ -f "$ORCA/version.inc" ] || { echo "no engine source at $ORCA" >&2; exit 2; }

#!/usr/bin/env bash
# A Debian 12 system in a folder, without root rights: everything for Linux is built and tested in it, so that the
# finished program runs on glibc 2.36 and newer (Debian 12 is also what Chromebooks offer under Linux).
# usage: root.sh make            download the official image and install the build tools
#        root.sh clean           a second, small system with only what a normal desktop has, to try the finished program in
#        root.sh run  CMD...     run a command in it as yourself; the project folder is /w, no network
#        root.sh net  CMD...     the same with network (downloads)
#        root.sh plain CMD...    run in the small system
#        root.sh install FILE.deb DIR   a copy of it with that package installed; PLAIN_ROOT=DIR root.sh plain ... runs there
#        root.sh apt  ARGS...    change the packages of the build system
# The project folder is always called /w inside: no private path gets into the programs, and all copies share one ccache.
set -euo pipefail
S=${SLICERS:-$(cd "$(dirname "$(readlink -f "$0")")/../.." && pwd)}
# the system can be shared by several copies of the project: in this one, else in the main folder
E=${LINUX_ENV:-}; [ -n "$E" ] || for d in "$S/env" "$HOME/tablet-ports/slicers/env"; do if [ -e "$d/debian12" ]; then E=$d; break; fi; done
E=${E:-$S/env}; B=$E/debian12; P=$E/debian12-plain
CACHE=${CCACHE_SHARED:-$HOME/tablet-ports/cache/ccache-slicer}
# debian:bookworm-slim for amd64, 2026-12-18
IMAGE=sha256:89752e4ca018819124905ecbc6990f385c0e2aab3b7cf7ccb104d7ad3fc5ab5b
TOOLS="build-essential g++ clang-19 lld-19 llvm-19 libclang-rt-19-dev cmake ninja-build ccache git pkg-config autoconf automake libtool m4 texinfo
  bison flex gawk nasm yasm perl python3 gettext file patch zip unzip xz-utils zstd curl ca-certificates gdb valgrind patchelf strace time procps
  libfontconfig-dev libdbus-1-dev libegl-dev libgles-dev libgl-dev libgl1-mesa-dri libegl-mesa0 libglx-mesa0 mesa-utils mesa-utils-extra
  fonts-dejavu-core zlib1g-dev libbz2-dev liblzma-dev libsqlite3-dev libffi-dev uuid-dev"
DESKTOP="libegl1 libgles2 libgl1-mesa-dri libegl-mesa0 libfontconfig1 fonts-dejavu-core ca-certificates
  libgl1 libglx-mesa0 libx11-6 libxext6 libxi6 libxrender1 libxtst6 libfreetype6 dbus xdg-utils"
# only for trying it: a display in memory, a window manager, a mouse and a keyboard
TRY="xvfb openbox xdotool x11-utils xauth xdg-desktop-portal xdg-desktop-portal-gtk"

unpack() {   # DIR: the official image, checked against its digest
  local d=$1 t m l; mkdir -p "$E/dl"
  t=$(curl -fsS "https://auth.docker.io/token?service=registry.docker.io&scope=repository:library/debian:pull" | python3 -Ic 'import json,sys; print(json.load(sys.stdin)["token"])')
  m=$E/dl/${IMAGE#sha256:}.json
  curl -fsS -H "Authorization: Bearer $t" -H "Accept: application/vnd.oci.image.manifest.v1+json" -o "$m" "https://registry-1.docker.io/v2/library/debian/manifests/$IMAGE"
  echo "${IMAGE#sha256:}  $m" | sha256sum -c --quiet
  l=$(python3 -Ic 'import json,sys; x=json.load(open(sys.argv[1]))["layers"]; assert len(x)==1; print(x[0]["digest"])' "$m")
  [ -f "$E/dl/${l#sha256:}.tgz" ] || curl -fsSL -H "Authorization: Bearer $t" -o "$E/dl/${l#sha256:}.tgz" "https://registry-1.docker.io/v2/library/debian/blobs/$l"
  echo "${l#sha256:}  $E/dl/${l#sha256:}.tgz" | sha256sum -c --quiet
  mkdir -p "$d"/{w,ccache,opt/jdk,opt/rust}; unshare --map-auto --map-root-user tar -C "$d" --numeric-owner -xzf "$E/dl/${l#sha256:}.tgz"
}
admin() {    # DIR CMD...: as the root user of that folder only (ids of /etc/subuid), for its package manager
  local d=$1; shift
  unshare --map-auto --map-root-user --mount --pid --fork bash -c '
    d=$1; shift; mount --bind "$d" "$d"; mount -t proc proc "$d/proc"; mount --bind /etc/resolv.conf "$d/etc/resolv.conf"
    mount -t tmpfs tmp "$d/tmp"; mount -t tmpfs -o mode=755 dev "$d/dev"; mkdir -p "$d/dev/pts"; mkdir -m 1777 "$d/dev/shm"
    for f in null zero full random urandom tty; do touch "$d/dev/$f"; mount --bind /dev/$f "$d/dev/$f"; done
    ln -s /proc/self/fd "$d/dev/fd"; ln -s /proc/self/fd/0 "$d/dev/stdin"; ln -s /proc/self/fd/1 "$d/dev/stdout"; ln -s /proc/self/fd/2 "$d/dev/stderr"
    exec chroot "$d" /usr/bin/env -i PATH=/usr/sbin:/usr/bin:/sbin:/bin HOME=/root LC_ALL=C.UTF-8 DEBIAN_FRONTEND=noninteractive "$@"' _ "$d" "$@"
}
packages() { # DIR PACKAGE...
  local d=$1; shift
  printf 'APT::Sandbox::User "root";\nAPT::Install-Recommends "false";\nAPT::Install-Suggests "false";\nAcquire::Retries "5";\n' > "$d/etc/apt/apt.conf.d/90here"
  touch "$d/etc/resolv.conf"
  admin "$d" sh -ec 'apt-get update -q; apt-get -y -q full-upgrade; apt-get -y -q install "$@"; apt-get clean; dpkg-query -W > /packages.txt; chown -hR 0:0 / 2>/dev/null || true' _ "$@"
}
enter() {    # DIR NET CMD...
  local d=$1 net=$2; shift 2; mkdir -p "$CACHE" "$S/tmp"
  local a=(--unshare-user --unshare-ipc --unshare-pid --unshare-uts --unshare-cgroup-try --die-with-parent --hostname build
    --ro-bind "$d" / --proc /proc --dev /dev --tmpfs /tmp --tmpfs /run --tmpfs /home --dir /home/build --bind "$S" /w --bind "$CACHE" /ccache --chdir "${DIR:-/w}"
    --clearenv --setenv PATH /usr/bin:/bin:/usr/sbin:/sbin --setenv HOME /home/build --setenv USER build --setenv LC_ALL C.UTF-8 --setenv TERM "${TERM:-dumb}"
    --setenv CCACHE_DIR /ccache --setenv TMPDIR /w/tmp)
  # several tests of the program side by side: each has its own folder where the program looks for /w/tmp/desk
  if [ -n "${DESK_DIR:-}" ]; then mkdir -p "$DESK_DIR" "$S/tmp/desk"; a+=(--bind "$DESK_DIR" /w/tmp/desk); fi
  # a name for the user inside, some programs (dbus) want one
  printf 'root:x:0:0:root:/root:/bin/sh\nbuild:x:%s:%s:build:/home/build:/bin/bash\n' "$(id -u)" "$(id -g)" > "$S/tmp/passwd"; a+=(--ro-bind "$S/tmp/passwd" /etc/passwd)
  # folders shared with other copies of the project (deps-linux, dl-linux) are links with a full path
  local l; for l in "$S"/* "$S"/build/*; do if [ -L "$l" ]; then l=$(readlink "$l"); case $l in /*) a+=(--ro-bind-try "$l" "$l") ;; esac; fi; done
  # the Java kit (jni.h, and a Java to test the library with)
  local j; j=${JAVA_HOME:-$(ls -d "$HOME"/.local/share/jdk/jdk-21* 2>/dev/null | head -1)}
  if [ -n "$j" ] && [ -d "$j/include" ]; then a+=(--ro-bind "$j" /opt/jdk --setenv JAVA_HOME /opt/jdk); fi
  # Rust: the toolchain that is there already
  local r; r=$("$HOME/.cargo/bin/rustc" --print sysroot 2>/dev/null || true)
  if [ -n "$r" ]; then a+=(--ro-bind "$r" /opt/rust --setenv PATH /opt/rust/bin:/usr/bin:/bin:/usr/sbin:/sbin); fi
  # the engine's history, for the commit shown in About: a git worktree points to it with its full path
  local g; if g=$(git -C "$S/work/orca" rev-parse --path-format=absolute --git-common-dir 2>/dev/null); then a+=(--ro-bind "$g" "$g"); fi
  if [ "$net" = yes ]; then a+=(--ro-bind "$(readlink -f /etc/resolv.conf)" /etc/resolv.conf); else a+=(--unshare-net); fi
  for b in ${BINDS:-}; do a+=(--bind "${b%%:*}" "${b#*:}"); done   # more folders: here:there ...
  for v in ${KEEP:-}; do if [ -n "${!v+x}" ]; then a+=(--setenv "$v" "${!v}"); fi; done
  exec bwrap "${a[@]}" "$@"
}
case ${1:-} in
make) [ -e "$B/etc/debian_version" ] || unpack "$B"; [ -e "$B/packages.txt" ] || packages "$B" $TOOLS; echo "ready: $B" ;;
clean) [ -e "$P/etc/debian_version" ] || unpack "$P"; [ -e "$P/packages.txt" ] || packages "$P" $DESKTOP $TRY; echo "ready: $P" ;;
apt) shift; admin "$B" sh -ec 'apt-get "$@"; dpkg-query -W > /packages.txt; chown -hR 0:0 / 2>/dev/null || true' _ "$@" ;;
run) shift; enter "$B" no "$@" ;;
net) shift; enter "$B" yes "$@" ;;
plain) shift; enter "${PLAIN_ROOT:-$P}" no "$@" ;;   # PLAIN_ROOT: another folder, as install makes
install) # a copy of the small system with a package in it: install FILE.deb DIR
  rm -rf "$3" 2>/dev/null || admin "$3" true; [ ! -e "$3" ] || unshare --map-auto --map-root-user rm -rf "$3"; unshare --map-auto --map-root-user cp -a --reflink=auto "$P" "$3"; cp "$2" "$3/new.deb"
  admin "$3" sh -ec 'apt-get install -y -q --no-install-recommends /new.deb; rm /new.deb; chown -hR 0:0 /opt 2>/dev/null || true' ;;
*) sed -n '2,13p' "$0"; exit 2 ;;
esac

#!/usr/bin/env bash
# The finished program: a folder with everything in it, and from it an AppImage and a Debian package (Chromebooks open
# those with a double click). usage: pack.sh folder | appimage | deb | all       result: out/linux
# Needs before: engine.sh build + resources, desk.sh build. Packs with appimagetool and its runtime: APPIMAGETOOL=... APPIMAGE_RUNTIME=...
set -euo pipefail
H=$(cd "$(dirname "$(readlink -f "$0")")" && pwd); S=${SLICERS:-$(cd "$H/../.." && pwd)}; export SLICERS=$S
A=$S/app/app; G=$A/app/build.gradle.kts; OUT=$S/out/linux; E=$S/build/engine-linux/mobile-core
NAME=$(sed -n 's/.*manifestPlaceholders\["appLabel"\] = "\(.*\)".*/\1/p' "$G"); VERSION=$(cut -d" " -f1 "$S/app/VERSION"); FOLDER=$(printf %s "$NAME" | tr '[:upper:]' '[:lower:]')
D=$OUT/$FOLDER; JDK=${JAVA_HOME:-$(ls -d "$HOME"/.local/share/jdk/jdk-21* | head -1)}
folder() {
  rm -rf "$D"; mkdir -p "$D"/{bin,lib/app,share}
  sed "s/@FOLDER@/$FOLDER/g; s/@VERSION@/$VERSION/g" "$H/launch.sh" > "$D/bin/$FOLDER"; chmod 755 "$D/bin/$FOLDER"
  cp "$A"/desk/build/program/*.jar "$D/lib/app/"
  # the engine and the small libraries, without what only a debugger reads
  for l in "$E/liborcacore.so" "$S/build/deskkit-linux/release/libdeskkit.so" "$S/build/lookkit-linux/release/liblookkit.so"; do "$H/root.sh" run llvm-strip-19 --strip-unneeded -o "/w/${D#"$S"/}/lib/$(basename "$l")" "/w/${l#"$S"/}"; done
  cp -a "$(readlink -f "$E/python")" "$D/lib/python"; cp -a "$S/build/resources-linux" "$D/share/resources"; cp "$S/build/assets-linux/settings_layout.json" "$D/share/"
  # Java: only the parts the program uses
  "$JDK/bin/jlink" --add-modules java.base,java.desktop,java.logging,java.management,java.naming,java.net.http,java.xml,jdk.crypto.ec,jdk.unsupported,jdk.zipfs --strip-debug --no-man-pages --no-header-files --compress=zip-6 --generate-cds-archive --output "$D/jre"
  cp "$S/app/LICENSE" "$D/share/LICENSE.txt"
  [ -x "$S/dl-linux/uv/uv" ] && mkdir -p "$D/share/resources/tools/uv" && cp "$S/dl-linux/uv/uv" "$D/share/resources/tools/uv/"
  find "$D" -name __pycache__ -prune -exec rm -rf {} +
  ! grep -rlF "$HOME" "$D" | head -5 | grep . || { echo "a private path is in the files above"; exit 1; }
  desktop > "$D/share/$FOLDER.desktop"; du -sh "$D"
}
# the icon in every size a desktop asks for (lookkit/src/bin/logo.rs draws them); usage: icons ROOT
icons() {
  local h=$1/usr/share/icons/hicolor i=$A/desk/src/resources/icon p n; mkdir -p "$h"/{scalable,symbolic}/apps
  for p in "$i"/*.png; do n=$(basename "$p" .png); install -Dm644 "$p" "$h/${n}x$n/apps/$FOLDER.png"; done
  install -m644 "$i/icon.svg" "$h/scalable/apps/$FOLDER.svg"; install -m644 "$i/symbolic.svg" "$h/symbolic/apps/$FOLDER-symbolic.svg"
}
desktop() { cat <<X
[Desktop Entry]
Type=Application
Name=$NAME
GenericName=3D printing
Comment=Prepare models for 3D printing
Exec=$FOLDER %U
Icon=$FOLDER
Categories=Graphics;3DGraphics;Engineering;
Keywords=3D;slicer;printing;gcode;stl;
MimeType=model/stl;model/x.stl-ascii;model/x.stl-binary;application/sla;model/3mf;application/vnd.ms-package.3dmanufacturing-3dmodel+xml;model/obj;application/prs.wavefront-obj;model/step;application/step;x-scheme-handler/orcaslicer;x-scheme-handler/prusaslicer;x-scheme-handler/bambustudio;x-scheme-handler/bambustudioopen;x-scheme-handler/cura;x-scheme-handler/crealityprintlink;
StartupWMClass=$FOLDER
StartupNotify=true
Terminal=false
X
}
appimage() {
  local a=$OUT/AppDir; rm -rf "$a"; mkdir -p "$a/usr/share/applications"; cp -a --reflink=auto "$D" "$a/usr/$FOLDER"
  cp "$D/share/$FOLDER.desktop" "$a/"; cp "$D/share/$FOLDER.desktop" "$a/usr/share/applications/"; cp "$A/desk/src/resources/icon/256.png" "$a/$FOLDER.png"; ln -s "$FOLDER.png" "$a/.DirIcon"; icons "$a"
  printf '#!/bin/sh\nexec "$(dirname "$(readlink -f "$0")")/usr/%s/bin/%s" "$@"\n' "$FOLDER" "$FOLDER" > "$a/AppRun"; chmod 755 "$a/AppRun"
  ARCH=x86_64 "${APPIMAGETOOL:-$HOME/portbox/bin/appimagetool}" --no-appstream --runtime-file "${APPIMAGE_RUNTIME:-$(ls "$HOME"/portbox/store/appimage-runtime-*/runtime-x86_64 | tail -1)}" "$a" "$OUT/$NAME-$VERSION-x86_64.AppImage" 2>&1 | tail -2
  rm -rf "$a"; ls -la "$OUT"/*.AppImage | awk '{print $5, $9}'
}
deb() {
  local a=$OUT/debroot; rm -rf "$a"; mkdir -p "$a"/{DEBIAN,opt,usr/bin,usr/share/applications}; cp -a --reflink=auto "$D" "$a/opt/$FOLDER"
  ln -s "/opt/$FOLDER/bin/$FOLDER" "$a/usr/bin/$FOLDER"; cp "$D/share/$FOLDER.desktop" "$a/usr/share/applications/"; icons "$a"
  cat > "$a/DEBIAN/control" <<X
Package: $FOLDER
Version: $VERSION
Architecture: amd64
Maintainer: $NAME
Installed-Size: $(du -sk "$a/opt" | cut -f1)
Depends: libc6 (>= 2.36), libstdc++6, libegl1, libgles2, libgl1, libfontconfig1, libx11-6, libxext6, libxi6, libxrender1, libxtst6, liblzma5, ca-certificates
Recommends: libgl1-mesa-dri, xdg-utils, xdg-desktop-portal
Section: graphics
Priority: optional
Description: Prepares models for 3D printing
 Based on OrcaSlicer, with its own screens. AGPL-3.0.
X
  "$H/root.sh" run dpkg-deb --root-owner-group -Zzstd --build "/w/${a#"$S"/}" "/w/out/linux/${FOLDER}_${VERSION}_amd64.deb" | tail -1; rm -rf "$a"; ls -la "$OUT"/*.deb | awk '{print $5, $9}'
}
case ${1:-} in folder) folder ;; appimage) appimage ;; deb) deb ;; all) folder; appimage; deb ;; *) sed -n '2,5p' "$0"; exit 2 ;; esac

#!/usr/bin/env bash
# The app. usage: app.sh assets | apk arm64-v8a|x86_64 [debug|release]
set -euo pipefail
S=$(cd "$(dirname "$0")/../.." && pwd); W=${WORK:-$S/../oneslicer-build}; M=$S/mobile; O=$S; ST=$M/app/app/build/staging; NDK=${NDK:-$HOME/Android/Sdk/ndk/28.2.13676358}; L=$NDK/toolchains/llvm/prebuilt/linux-x86_64
export JAVA_HOME=${JAVA_HOME:-$(ls -d "$HOME"/.local/share/jdk/jdk-21* | head -1)} ANDROID_HOME=$HOME/Android/Sdk PATH=/usr/bin:/bin:$PATH; unset CONDA_PREFIX
# set SLICER_KEYSTORE (alias "slicer") and SLICER_KEY_PASSWORD to sign with a key of your own, else the release APK is unsigned
mkdir -p "$ST/assets"
case ${1:-} in
assets) R=$W/resources; rm -rf "$R"; mkdir -p "$R"; cp -a --reflink=auto "$O/resources/." "$R/"; cp -a "$M/branding/." "$R/"
  for d in "$O"/localization/i18n/*/; do l=$(basename "$d"); [ -f "$d/OrcaSlicer_$l.po" ] && { mkdir -p "$R/i18n/$l"; cp "$d/OrcaSlicer_$l.po" "$R/i18n/$l/"; }; done
  P=$W/deps/arm64-v8a/usr/local/libpython/lib/python3.14; mkdir -p "$R/python/lib/python3.14" "$R/python/lib/python3.12/encodings"
  tar -C "$P" -cf - --exclude=./test --exclude=./idlelib --exclude=./tkinter --exclude=./turtledemo --exclude=./ensurepip --exclude='./config-3.14*' \
    --exclude=./lib-dynload --exclude=__pycache__ . | tar -C "$R/python/lib/python3.14" -xf -
  echo "the stdlib is in ../python3.14" > "$R/python/lib/python3.12/encodings/README"; cp "$P"/ensurepip/_bundled/pip-*-py3-none-any.whl "$R/python/pip.whl"
  python3 "$M/tools/make_resources_zip.py" "$R" "$ST/assets/resources.zip"
  python3 "$M/tools/gen_settings_layout.py" "$O" "$ST/assets/settings_layout.json" "$M/layout/layout_overrides.json"; ls -l "$ST/assets" ;;
apk) ABI=$2; T=${3:-debug}; B=$W/engine-$ABI/mobile-core; Y=$W/deps/$ABI/usr/local/libpython/lib; J=$ST/jni/$ABI; mkdir -p "$J" "$ST/assets-$ABI"
  case $ABI in arm64-v8a) t=aarch64 F=Arm64;; x86_64) t=x86_64 F=X86;; esac
  for f in liborcacore libpython3_exe libuv_exe; do "$L/bin/llvm-strip" --strip-unneeded -o "$J/$f.so" "$B/$f.so"; done
  "$L/bin/llvm-strip" --strip-unneeded -o "$J/libc++_shared.so" "$L/sysroot/usr/lib/$t-linux-android/libc++_shared.so"
  cp "$Y"/{libpython3.14,libcrypto_python,libssl_python,libsqlite3_python}.so "$J/"; rm -f "$ST/assets-$ABI"/python-dynload*.zip; (cd "$Y/python3.14" && zip -qr "$ST/assets-$ABI/python-dynload-$ABI.zip" lib-dynload _sysconfigdata*.py)
  cd "$M/app"; ./gradlew --no-daemon -q "assemble$F${T^}"; find app/build/outputs/apk -name '*.apk' -printf '%TT %s %p\n' ;;
*) echo "usage: $0 assets | apk ABI [debug|release]"; exit 2 ;;
esac

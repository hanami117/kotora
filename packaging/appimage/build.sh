#!/usr/bin/env bash
# Builds Kotora-<release>-x86_64.AppImage from this checkout. Runs on Linux x86_64.
# Adapted from Uzumaki's packaging/appimage/build.sh (Kotora has no Electron bridge: just the two binaries).
#
#   packaging/appimage/build.sh
#
# Needs: cargo (stable), git, pkg-config, the libxkbcommon development files, patchelf, curl and file.
# It downloads appimagetool (https://github.com/AppImage/appimagetool, "continuous") unless $APPIMAGETOOL
# points at one; appimagetool in turn downloads the AppImage runtime (https://github.com/AppImage/type2-runtime,
# "continuous") unless $APPIMAGE_RUNTIME points at one. For a release, download both yourself and check them
# against the sha256 GitHub shows for the asset (the appimage workflow pins them):
#   gh api repos/AppImage/<repo>/releases/tags/continuous --jq '.assets[] | .name + " " + .digest'
# The update information (for AppImageUpdate) and the .zsync file need zsyncmake (package zsync):
# appimagetool -u fails without it, so without it the AppImage is built with no update information.
#
# Build it on an OLD distribution: the AppImage runs only where glibc is at least as new as on the build
# machine. Ubuntu 22.04 (glibc 2.35) covers Ubuntu 22.04+, Debian 12+, Fedora 36+, Arch.
# From any x86_64 machine with Docker or Podman:
#   packaging/appimage/container.sh                       this checkout's HEAD
#   packaging/appimage/container.sh kotora-0.5.3.tar.gz   a release's source tarball, with this checkout's
#                                                         packaging/appimage scripts
# (ubuntu:22.04; the result lands in target/appimage/, owned by you).
#
# <release> is <version> for build 1 and <version>-<build> after it (BUILD, as in release.sh).
# Out: target/appimage/
#   Kotora-<release>-x86_64.AppImage (+ .sha256)   the release file
#   Kotora-x86_64.AppImage (+ .sha256)             the same file under a stable name, for
#                                                   releases/latest/download/ links (the site's button)
#   Kotora-x86_64.AppImage.zsync                   for AppImageUpdate (the embedded update information)
#
# Layout inside:
#   AppRun                                  starts usr/bin/kotora (or kot, see AppRun)
#   io.github.hanami117.kotora.desktop, .png, .DirIcon
#   usr/bin/kotora, usr/bin/kot             the binaries (kotora's RUNPATH: $ORIGIN/../lib/kotora)
#   usr/lib/kotora/                         the two libraries we bundle (below)
#   usr/share/applications, icons/hicolor, licenses/kotora
#
# Tool choice: appimagetool with a hand-picked library list, not linuxdeploy. The binaries link only glibc
# and libgcc_s. The rest of what the window needs (Vulkan or GL, Wayland, X11, libxkbcommon) winit and wgpu
# load with dlopen, and it must be the desktop's own (the GPU driver above all). What some desktops lack is
# libxkbcommon-x11.so.0 (X11 sessions; winit panics without it) and its dependency libxcb-xkb.so.1: those two
# are bundled, and only kotora's RUNPATH points at them, so no LD_LIBRARY_PATH leaks into the browser or the
# media players the app opens.
#
# No compile-time channel (KOTORA_CHANNEL): the app finds out at run time that it runs from an AppImage
# (APPIMAGE and APPDIR set, its binary under APPDIR; core/src/update.rs), so the update notice offers the new
# AppImage.
#
# The AppImage runtime (type2-runtime, static) mounts itself with FUSE (fusermount or fusermount3).
# Without FUSE: ./Kotora-x86_64.AppImage --appimage-extract-and-run (or set APPIMAGE_EXTRACT_AND_RUN=1).
set -euo pipefail

cd "$(dirname "$(readlink -f "$0")")/../.."
say() { printf '\033[1;35m==>\033[0m %s\n' "$*"; }
die() { printf 'appimage/build.sh: %s\n' "$*" >&2; exit 1; }

[[ $(uname -s) == Linux && $(uname -m) == x86_64 ]] || die "runs on Linux x86_64 only (or use container.sh)"
for tool in cargo git pkg-config patchelf curl file strip; do
    command -v "$tool" >/dev/null || die "missing $tool"
done

APP_ID=io.github.hanami117.kotora
version=$(sed -n '/^\[workspace\.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
[[ -n $version ]] || die "no version in Cargo.toml's [workspace.package]"
build=$(tr -d '[:space:]' <BUILD)
[[ $build =~ ^[1-9][0-9]*$ ]] || die "BUILD must hold a whole number above 0 (got '$build')"
if ((build == 1)); then release=$version; else release=$version-$build; fi
target=${CARGO_TARGET_DIR:-target}
out=$target/appimage
appdir=$out/Kotora.AppDir
# AppImageUpdate reads this from the file and fetches the .zsync from the latest GitHub release.
update_info="gh-releases-zsync|hanami117|kotora|latest|Kotora-x86_64.AppImage.zsync"

# --- Build --------------------------------------------------------------------------------------
say "Building Kotora $version (build $build, release profile)"
unset KOTORA_CHANNEL
# The home folder and the checkout are remapped so the binaries carry no path of the builder's (as release.sh).
RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build --remap-path-prefix=$PWD=/src" \
    cargo build --release --locked -p kotora -p kotora-ctl

# --- AppDir -------------------------------------------------------------------------------------
say "Assembling $appdir"
mkdir -p "$out"
rm -rf "$appdir"
bin=$appdir/usr/bin
lib=$appdir/usr/lib/kotora
install -Dm755 "$target/release/kotora" "$bin/kotora"
install -Dm755 "$target/release/kot" "$bin/kot"
strip --strip-unneeded "$bin/kotora" "$bin/kot"

# Libraries winit dlopens that some desktops lack (see the top). Copied from this build machine.
install -dm755 "$lib"
for so in libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
    # Not a pipe: awk exits at the first match, and with pipefail ldconfig's SIGPIPE kills the script.
    path=$(awk -v n="$so" '$1 == n && /x86-64/ { print $NF; exit }' <(ldconfig -p))
    [[ -n $path ]] || die "$so not found on this machine (install libxkbcommon-x11-0 and libxcb-xkb1)"
    install -m644 "$(readlink -f "$path")" "$lib/$so"
done
patchelf --set-rpath '$ORIGIN' "$lib/libxkbcommon-x11.so.0"
patchelf --set-rpath '$ORIGIN/../lib/kotora' "$bin/kotora"

# Anything else the binaries link must be on every desktop.
unexpected=$(for b in "$bin/kotora" "$bin/kot"; do patchelf --print-needed "$b"; done | sort -u |
    grep -v -E '^(libc|libm|libdl|libpthread|librt|libgcc_s|ld-linux-x86-64)\.so' || true)
[[ -z $unexpected ]] || die "the binaries link libraries that aren't bundled or guaranteed: $unexpected"

install -Dm644 "packaging/linux/$APP_ID.desktop" "$appdir/usr/share/applications/$APP_ID.desktop"
cp "packaging/linux/$APP_ID.desktop" "$appdir/$APP_ID.desktop"
install -Dm644 "assets/icons/$APP_ID.svg" "$appdir/usr/share/icons/hicolor/scalable/apps/$APP_ID.svg"
for icon in assets/icons/hicolor/*/apps/"$APP_ID".png; do
    size=$(basename "$(dirname "$(dirname "$icon")")")
    install -Dm644 "$icon" "$appdir/usr/share/icons/hicolor/$size/apps/$APP_ID.png"
done
cp "assets/icons/hicolor/256x256/apps/$APP_ID.png" "$appdir/$APP_ID.png"
ln -s "$APP_ID.png" "$appdir/.DirIcon"

lic=$appdir/usr/share/licenses/kotora
install -Dm644 LICENSE "$lic/LICENSE"
install -Dm644 THIRD_PARTY_NOTICES.md "$lic/THIRD_PARTY_NOTICES.md"
for f in "$lib"/*.so.*; do
    printf '%s: copied from the build machine (%s); MIT licence (libxkbcommon, libxcb)\n' \
        "$(basename "$f")" "$(. /etc/os-release && echo "$PRETTY_NAME")" >>"$lic/BUNDLED_LIBRARIES"
done

cat >"$appdir/AppRun" <<'APPRUN'
#!/bin/sh
# Kotora's AppImage entry point.
#   ./Kotora-x86_64.AppImage [options]      the app (--version, --hidden, --snap ..., as the plain binary)
#   ./Kotora-x86_64.AppImage kot [args]     the kot command line
#   a link named kot to the AppImage         kot as well (see "name" below)
HERE=$(dirname "$(readlink -f "$0")")
# The name the AppImage was started under, so that a link named kot runs kot. The runtime puts it in
# ARGV0. AppImageLauncher, which takes over every AppImage through binfmt_misc, starts the runtime with
# TARGET_APPIMAGE set, and the runtime then puts that resolved path in ARGV0. The name is still the
# runtime's argv[0], which names the FUSE mount point ($TMPDIR/.mount_ + its first 6 characters + 6
# letters or digits) or, with --appimage-extract-and-run, is argv[0] of the runtime that waits for this
# script.
name=${ARGV0##*/}
if [ -n "${TARGET_APPIMAGE:-}" ]; then
    case "${APPDIR##*/}" in
        .mount_kot??????|.mount_kot.*) name=kot ;;
        appimage_extracted_*)
            name=$(tr '\0' '\n' <"/proc/$PPID/cmdline" 2>/dev/null | head -n 1)
            name=${name##*/}
            ;;
    esac
fi
case "$name" in
    kot|kot.*) exec "$HERE/usr/bin/kot" "$@" ;;
esac
if [ "${1:-}" = kot ]; then
    shift
    exec "$HERE/usr/bin/kot" "$@"
fi
# Settings > Startup writes an autostart entry that runs the program that wrote it. Up to 0.5.3 that
# was the binary inside this image's temporary mount (/tmp/.mount_...), gone after a logout: point
# such an entry at the AppImage itself.
if [ -n "${APPIMAGE:-}" ]; then
    conf=${XDG_CONFIG_HOME:-}
    case "$conf" in /*) ;; *) conf=$HOME/.config ;; esac
    entry=$conf/autostart/io.github.hanami117.kotora.desktop
    if [ -f "$entry" ] && grep -q '^Exec=.*/\.mount_[^/]*/usr/bin/kotora' "$entry"; then
        hidden=
        grep -q '^Exec=.* --hidden$' "$entry" && hidden=' --hidden'
        # Always quoted (Desktop Entry spec): \ " ` $ take a backslash, then every \ is doubled for
        # the key file's own escapes, and % is doubled.
        exe=$(printf '%s' "$APPIMAGE" | sed -e 's/[\\"`$]/\\&/g' -e 's/\\/\\\\/g' -e 's/%/%%/g')
        exe="\"$exe\""
        tmp=$entry.tmp
        if awk -v e="Exec=$exe$hidden" '/^Exec=/ { print e; next } { print }' "$entry" >"$tmp"; then
            mv "$tmp" "$entry"
        else
            rm -f "$tmp"
        fi
    fi
fi
exec "$HERE/usr/bin/kotora" "$@"
APPRUN
chmod 755 "$appdir/AppRun"

# --- AppImage -----------------------------------------------------------------------------------
tool=${APPIMAGETOOL:-}
if [[ -z $tool ]]; then
    tool=$out/appimagetool-x86_64.AppImage
    if [[ ! -x $tool ]]; then
        say "Downloading appimagetool"
        curl -fL --retry 3 -o "$tool" \
            https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
        chmod +x "$tool"
    fi
fi
say "appimagetool: $(sha256sum "$tool" | cut -d' ' -f1)"

name=Kotora-$release-x86_64.AppImage
stable=Kotora-x86_64.AppImage
rm -f "$out/$name" "$out/$stable" "$out"/*.sha256 "$out"/*.zsync
# No AppStream metainfo yet (Kotora ships none, like Uzumaki).
opts=(--no-appstream)
[[ -n ${APPIMAGE_RUNTIME:-} ]] && opts+=(--runtime-file "$(readlink -f "$APPIMAGE_RUNTIME")")
if command -v zsyncmake >/dev/null; then
    opts+=(-u "$update_info")
else
    say "Warning: no zsyncmake (package zsync): building without update information or .zsync"
fi
# Extract-and-run: works without FUSE (containers, CI).
# Absolute paths only: run this way, appimagetool resolves relative ones in its own temporary folder (the
# AppDir isn't found, or the AppImage lands there and is deleted with it). It writes the .zsync into the
# current folder, hence the cd.
tool=$(readlink -f "$tool")
appdir=$(readlink -f "$appdir")
(cd "$out" && ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 "$tool" "${opts[@]}" "$appdir" "$PWD/$name")
# The .zsync is named after the output; AppImageUpdate looks for the stable name.
if [[ -f $out/$name.zsync ]]; then
    mv "$out/$name.zsync" "$out/$stable.zsync"
else
    say "No .zsync written: AppImageUpdate can't update this file (fine for a test build, not a release)"
fi
cp "$out/$name" "$out/$stable"
for f in "$name" "$stable"; do
    (cd "$out" && sha256sum "$f" >"$f.sha256")
done

say "Done: $out/$name ($(du -h "$out/$name" | cut -f1))"
cat "$out/$name.sha256"

#!/bin/bash
# Optional JarBrowser build environment.
#
# You do NOT need this on a normal Debian/Ubuntu box — `apt install
# libgtk-3-dev libwebkit2gtk-4.1-dev librsvg2-dev pkg-config` is enough.
# It exists for sandboxes where the webkit dev packages were downloaded and
# unpacked into a local sysroot instead of installed system-wide.
#
# Usage:  source scripts/env.sh
#
# Env:
#   JARBROWSER_SYSROOT  sysroot with the unpacked .deb tree
#                       (default: <repo>/linux-root/sysroot)
#   JARBROWSER_NO_SYSROOT=1  skip the sysroot entirely (use system packages)

# NOTE: this script never touches $HOME — an earlier version exported
# HOME=/home/z, which broke cargo/rustup/git for every other user.

if [ -n "$JARBROWSER_NO_SYSROOT" ]; then
  return 0 2>/dev/null || exit 0
fi

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
SYSROOT="${JARBROWSER_SYSROOT:-$REPO_ROOT/linux-root/sysroot}"

if [ ! -d "$SYSROOT" ]; then
  echo "scripts/env.sh: no sysroot at $SYSROOT (set JARBROWSER_SYSROOT or JARBROWSER_NO_SYSROOT=1)" >&2
  # never hard-fail a shell that merely sourced us
  return 0 2>/dev/null || exit 0
fi

export PKG_CONFIG_PATH="$SYSROOT/usr/lib/x86_64-linux-gnu/pkgconfig:$SYSROOT/usr/share/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR="$SYSROOT"
export LD_LIBRARY_PATH="$SYSROOT/usr/lib/x86_64-linux-gnu:$SYSROOT/usr/lib${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
export LIBRARY_PATH="$SYSROOT/usr/lib/x86_64-linux-gnu"
export C_INCLUDE_PATH="$SYSROOT/usr/include"
export CPLUS_INCLUDE_PATH="$SYSROOT/usr/include"

# rustc needs unversioned .so link stubs for -lwebkit2gtk-4.1 etc.; runtime
# packages only ship versioned files. Create the stubs (idempotent).
SOLIB="$SYSROOT/usr/lib/x86_64-linux-gnu"
SYSLIB="/usr/lib/x86_64-linux-gnu"
if [ ! -d "$SOLIB" ]; then
  echo "scripts/env.sh: $SOLIB missing — is the sysroot complete?" >&2
  return 0 2>/dev/null || exit 0
fi
for name in webkit2gtk-4.1 javascriptcoregtk-4.1 gtk-3 gdk-3 soup-3.0 gobject-2.0 \
            glib-2.0 gio-2.0 gdk_pixbuf-2.0 pango-1.0 pangoft2-1.0 pangocairo-1.0 \
            cairo cairo-gobject gmodule-2.0 harfbuzz harfbuzz-gobject atk-1.0 \
            atk-bridge-2.0 epoxy freetype fontconfig xml2 sqlite3 dbus-1 z; do
  [ -e "$SOLIB/lib${name}.so" ] && continue
  target=""
  for v in "$SOLIB/lib${name}.so."*; do
    [ -e "$v" ] && target="$v" && break
  done
  if [ -z "$target" ]; then
    for v in "$SYSLIB/lib${name}.so."* /lib/x86_64-linux-gnu/lib${name}.so.*; do
      [ -e "$v" ] && target="$v" && break
    done
  fi
  [ -n "$target" ] && ln -sf "$target" "$SOLIB/lib${name}.so"
done

true

#!/bin/bash
# JarBrowser build environment (replicates the previous session's setup).
# Usage: source scripts/env.sh
export HOME=/home/z
export PATH="$HOME/.cargo/bin:$PATH"

SYSROOT=/home/z/my-project/JarBrowser/linux-root/sysroot
export PKG_CONFIG_PATH="$SYSROOT/usr/lib/x86_64-linux-gnu/pkgconfig:$SYSROOT/usr/share/pkgconfig"
export PKG_CONFIG_SYSROOT_DIR="$SYSROOT"
export LD_LIBRARY_PATH="$SYSROOT/usr/lib/x86_64-linux-gnu:$SYSROOT/usr/lib"
export LIBRARY_PATH="$SYSROOT/usr/lib/x86_64-linux-gnu"
export C_INCLUDE_PATH="$SYSROOT/usr/include"
export CPLUS_INCLUDE_PATH="$SYSROOT/usr/include"

# rustc needs to find unversioned .so link stubs for -lwebkit2gtk-4.1 etc.
# Runtime packages ship versioned .so files only; create the dev-style
# unversioned symlinks so the linker can resolve -l flags. The versioned lib
# may live in the sysroot (downloaded) OR on the system (already installed
# there — then link absolutely to the system copy).
SOLIB=$SYSROOT/usr/lib/x86_64-linux-gnu
SYSLIB=/usr/lib/x86_64-linux-gnu
for name in webkit2gtk-4.1 javascriptcoregtk-4.1 gtk-3 gdk-3 soup-3.0 gobject-2.0 glib-2.0 gio-2.0 gdk_pixbuf-2.0 pango-1.0 pangoft2-1.0 pangocairo-1.0 cairo gmodule-2.0 harfbuzz harfbuzz-gobject atk-1.0 atk-bridge-2.0 dbus-1 z; do
  target=""
  for v in "$SOLIB/lib${name}.so."*; do
    [ -e "$v" ] && target="$v" && break
  done
  if [ -z "$target" ]; then
    for v in "$SYSLIB/lib${name}.so."* /lib/x86_64-linux-gnu/lib${name}.so.*; do
      [ -e "$v" ] && target="$v" && break
    done
  fi
  if [ -n "$target" ] && [ ! -e "$SOLIB/lib${name}.so" ]; then
    ln -sf "$target" "$SOLIB/lib${name}.so"
  fi
done

# always succeed when sourced
true

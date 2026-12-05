#!/usr/bin/env bash
# Run the built jarbrowser binary under Xvfb and screenshot it.
# usage: run_ui.sh <exe-name> [url] [seconds] [out.png]
set -u
EXE="$1"; URL="${2:-}"; WAIT="${3:-8}"; OUT="${4:-/tmp/shot.png}"
ROOT=/tmp/jarb-run
export JARBROWSER_HOME="$ROOT/home"
mkdir -p "$ROOT/bin" "$JARBROWSER_HOME"
cp -f target/debug/jarbrowser "$ROOT/bin/$EXE"
printf 'JARBROWSER-INSTANCE-MARKER-v1' >> "$ROOT/bin/$EXE"

# local web server + a hostname that is NOT loopback (WebKit/Chromium bypass
# the proxy for 127.0.0.1, so the proxy path would not be exercised)
if ! grep -q jarbtest.local /etc/hosts; then
  echo "127.0.0.1 jarbtest.local" | sudo tee -a /etc/hosts >/dev/null
fi
if ! curl -s -m 2 -o /dev/null http://127.0.0.1:8123/; then
  mkdir -p "$ROOT/www"
  cat > "$ROOT/www/index.html" <<'HTML'
<!doctype html><html><head><meta charset=utf-8><title>Proxy test page</title>
<style>body{font:16px system-ui;background:#123;color:#fff;padding:40px}
h1{color:#ffd166}</style></head><body>
<h1>jarbtest.local works</h1><p id=out>loaded through the local proxy</p>
</body></html>
HTML
  ( cd "$ROOT/www" && setsid python3 -m http.server 8123 --bind 127.0.0.1 \
      >"$ROOT/http.log" 2>&1 < /dev/null & )
  sleep 1
fi

if ! pgrep -f "Xvfb :99" >/dev/null; then
  rm -f /tmp/.X11-unix/X99
  setsid Xvfb :99 -screen 0 1400x1000x24 -ac >"$ROOT/xvfb.log" 2>&1 < /dev/null &
  sleep 2
fi
export DISPLAY=:99
export JARB_DEBUG_PROXY=1
export WEBKIT_DISABLE_DMABUF_RENDERER=1 WEBKIT_DISABLE_COMPOSITING_MODE=1 GDK_BACKEND=x11 WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1
pkill -f "$ROOT/bin/$EXE" 2>/dev/null
sleep 0.4
if [ -n "$URL" ]; then
  setsid "$ROOT/bin/$EXE" "$URL" >"$ROOT/app.log" 2>&1 < /dev/null &
else
  setsid "$ROOT/bin/$EXE" >"$ROOT/app.log" 2>&1 < /dev/null &
fi
sleep "$WAIT"
xwd -root -silent > /tmp/jarb-run/screen.xwd 2>/dev/null
convert xwd:/tmp/jarb-run/screen.xwd "$OUT" 2>/dev/null
echo "--- app.log ---"; head -30 "$ROOT/app.log"
echo "--- http.log ---"; tail -5 "$ROOT/http.log" 2>/dev/null
echo "shot: $OUT"

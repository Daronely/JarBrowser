#!/usr/bin/env bash
# Exercise the frameless window on Linux under Xvfb: caption buttons, drag,
# edge resize. Prints PASS/FAIL lines.
set -u
cd "$(dirname "$0")/.."
export DISPLAY=:99
for p in $(pgrep -f "jarb-run/[b]in"); do kill -9 "$p" 2>/dev/null; done
sleep 0.5
bash scripts/run_ui.sh Zephyr42 "" 9 /tmp/shotW.png >/tmp/runW.log 2>&1
WID=$(xdotool search --name "Zephyr42 — JarBrowser" | head -1)
[ -z "$WID" ] && { echo "FAIL no window"; exit 1; }

MAXED=0
refresh() {
  local g pos sz
  pos=$(xdotool getwindowgeometry "$WID" | awk '/Position/{print $2}')
  sz=$(xdotool getwindowgeometry "$WID" | awk '/Geometry/{print $2}')
  X=${pos%,*}; Y=${pos#*,}; W=${sz%x*}; H=${sz#*x}
  g=6; [ "$MAXED" = 1 ] && g=0
  ROW_Y=$(( Y + g + 44 - 2 - 15 ))
  CLOSE_X=$(( X + W - g - 6 - 21 ))
  MAX_X=$(( CLOSE_X - 44 ))
  MIN_X=$(( MAX_X - 44 ))
}
geo() { xdotool getwindowgeometry "$WID" | tr '\n' ' '; echo; }
# press, wait, move in small steps, wait, release — GTK's begin_*_drag needs
# the button to still be down when the drag starts
drag() {
  xdotool mousemove "$1" "$2" mousedown 1
  sleep 0.35
  xdotool mousemove "$3" "$4"
  sleep 0.25
  xdotool mousemove "$5" "$6"
  sleep 0.25
  xdotool mouseup 1
  sleep 0.8
}
refresh
echo "start: $(geo)"

xdotool mousemove "$MAX_X" "$ROW_Y" click 1
sleep 1.2
MAXED=1; refresh
echo "after maximize: $(geo)"
[ "$W" -gt 1300 ] && echo "PASS maximize grows the window" || echo "FAIL maximize ($W)"

xdotool mousemove "$MAX_X" "$ROW_Y" click 1
sleep 1.2
MAXED=0; refresh
echo "after restore: $(geo)"
[ "$W" = 1220 ] && echo "PASS restore returns to 1220x820" || echo "FAIL restore (${W}x${H})"

# drag the caption filler
BEFORE="$X,$Y"
drag $(( X + 700 )) $(( Y + 6 + 20 )) $(( X + 760 )) $(( Y + 50 )) $(( X + 820 )) $(( Y + 80 ))
refresh
echo "drag: $BEFORE -> $X,$Y"
[ "$BEFORE" != "$X,$Y" ] && echo "PASS dragging the caption moves the window" || echo "FAIL drag"

# resize from the LEFT gutter (try 1..4 px inside the edge)
BSIZE="$W"
for off in 1 2 3 4; do
  drag $(( X + off )) $(( Y + 400 )) $(( X + off + 40 )) $(( Y + 400 )) $(( X + off + 90 )) $(( Y + 400 ))
  refresh
  [ "$BSIZE" != "$W" ] && break
done
echo "resize left: ${BSIZE} -> ${W}"
[ "$BSIZE" != "$W" ] && echo "PASS the left gutter resizes the window" || echo "FAIL resize left"

# resize from the BOTTOM gutter
BSIZE="$H"
for off in 1 2 3 4; do
  drag $(( X + W / 2 )) $(( Y + H - off )) $(( X + W / 2 )) $(( Y + H - off + 30 )) $(( X + W / 2 )) $(( Y + H - off + 70 ))
  refresh
  [ "$BSIZE" != "$H" ] && break
done
echo "resize bottom: ${BSIZE} -> ${H}"
[ "$BSIZE" != "$H" ] && echo "PASS the bottom gutter resizes the window" || echo "FAIL resize bottom"

xdotool mousemove "$MIN_X" "$ROW_Y" click 1
sleep 1.2
echo "after minimize: $(geo)"
echo "done"

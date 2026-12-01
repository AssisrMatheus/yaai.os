#!/bin/sh
# Run the X11 SDR composition experiment on a private display.
# spec: docs/research/platform-spikes.md#linux-video-and-controls
set -eu

if [ "$#" != 2 ]; then
    echo "usage: sh video.sh OVERLAY_BINARY OUTPUT_DIRECTORY" >&2
    exit 2
fi

overlay=$(realpath "$1")
mkdir -p "$2"
out=$(realpath "$2")
# xvfb-run selects a free display and authenticates clients with a temporary cookie.
env -u WAYLAND_DISPLAY xvfb-run -a -s '-screen 0 960x600x24 +extension Composite -nolisten tcp' \
    dbus-run-session -- sh -s -- "$overlay" "$out" <<'PROBE'
set -eu
overlay=$1
cd "$2"
ffmpeg -nostdin -loglevel error -y -f lavfi -i 'color=c=red:s=640x360:r=30:d=90' -c:v mpeg4 -q:v 8 clip.mp4
xcompmgr -n >compositor.log 2>&1 &
compositor=$!
trap 'kill "$compositor" "${player:-}" "${control:-}" 2>/dev/null || true' EXIT
vlc --ignore-config -I dummy --no-audio --no-video-title-show --no-embedded-video --vout=xcb_x11 "$PWD/clip.mp4" >player.log 2>&1 &
player=$!
video=$(timeout 20 xdotool search --sync --onlyvisible --name '^VLC media player$' | head -1)
test -n "$video"
xdotool windowmove "$video" 60 60
sleep 1
import -silent -window root video-only.png
"$overlay" >overlay.log 2>&1 &
control=$!
window=$(timeout 20 xdotool search --sync --onlyvisible --pid "$control" | head -1)
test -n "$window"
xdotool windowmove "$window" 60 60 windowraise "$window" windowfocus "$window"
sleep 1
import -silent -window root overlay-before.png
xdotool key Right Return
sleep 1
import -silent -window root overlay-after.png
xdotool key Escape
sleep 1
import -silent -window root overlay-back.png

# Confirm exposed picture pixels and the control state from the composited output.
for capture in video-only overlay-before overlay-after overlay-back; do
    magick "$capture.png" -crop 1x1+250+180 +repage -format '%[hex:p{0,0}]' info: | grep -Eiq '^FE0000(FF)?$' || exit 2
done
for pair in 'overlay-before 00FF00' 'overlay-after 0000FF' 'overlay-back 00FF00'; do
    set -- $pair
    magick "$1.png" -crop 1x1+80+80 +repage -format '%[hex:p{0,0}]' info: | grep -Eiq "^$2(FF)?$" || exit 2
done
echo 'pass video=visible input=right,enter,escape captures=4'
PROBE

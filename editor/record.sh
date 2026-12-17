#!/usr/bin/env bash
# Run from the repository root under Xvfb with no window manager.
set -euo pipefail
export XDG_RUNTIME_DIR
XDG_RUNTIME_DIR=$(mktemp -d)
export WGPU_BACKEND=vulkan
mkdir -p captures
editor/target/debug/simulation-editor &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
for _ in {1..60}; do
  kill -0 "$pid"
  win=$(xdotool search --onlyvisible --name '^Simulation$' | head -1 || true)
  if [[ -n "$win" ]]; then break; fi
  sleep .5
done
[[ -n "$win" ]]
xdotool windowfocus "$win"
xdotool mousemove 1400 900
sleep 1
import -window "$win" captures/editor.png
xdotool key Home
sleep .5
ffmpeg -loglevel error -y -f x11grab -draw_mouse 0 -video_size 1280x820 -framerate 15 -i "$DISPLAY" -t 9 -c:v libx264 -preset ultrafast -crf 15 "$XDG_RUNTIME_DIR/take.mkv" &
capture=$!
sleep .5
xdotool key space
sleep 3.9
xdotool key F3
sleep .5
import -window "$win" captures/springs.png
xdotool key space
wait "$capture"
kill -0 "$pid"
ffmpeg -loglevel error -y -i "$XDG_RUNTIME_DIR/take.mkv" -filter_complex 'fps=12,scale=960:-1:flags=lanczos,split[a][b];[a]palettegen=max_colors=192:stats_mode=diff[p];[b][p]paletteuse=dither=bayer:bayer_scale=4:diff_mode=rectangle' -loop 0 captures/editor.gif
changed=$(compare -metric AE captures/editor.png captures/springs.png null: 2>&1 || true)
[[ ${changed%% *} -gt 1000 ]]
du -h captures/*

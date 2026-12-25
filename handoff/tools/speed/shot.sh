#!/bin/bash
# shot.sh page.html out.png [width height]
"/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" --headless=new --disable-gpu --no-first-run --user-data-dir="$(dirname "$0")/chrome-profile" --window-size=${3:-1500},${4:-1100} --virtual-time-budget=3000 --screenshot="$2" "file://$1" 2>/dev/null

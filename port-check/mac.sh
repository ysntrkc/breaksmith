#!/bin/bash
failed=0
check() { if eval "$2"; then echo "PASS: $1"; else echo "FAIL: $1"; failed=$((failed+1)); fi; }
show() { screencapture -x -t jpg "$1.jpg"; sips -Z 1300 "$1.jpg" >/dev/null; echo "IMAGE $1 $(base64 -i "$1.jpg" | tr -d '\n') END"; }
swiftc -O port-check/click.swift -o click & swiftc -O port-check/windows.swift -o windows & wait
until_true() { for i in $(seq 1 $(($2 * 5))); do eval "$1" && return 0; sleep 0.2; done; return 1; }
count() { ./windows | wc -l | tr -d ' '; }
front() { lsappinfo info -only name "$(lsappinfo front)"; }
app=/Applications/Breaksmith.app; bin=$app/Contents/MacOS/Breaksmith
data="$HOME/Library/Application Support/Breaksmith"; config="$data/config.json"; log=~/Library/Logs/Breaksmith/main.log
sw_vers; mkdir -p "$data"
echo '{"language":"tr","isFirstRun":false,"monitorDnd":false,"openAtLogin":true,"_migratedOpenAtLogin":true,"miniBreakDuration":8000,"longBreakInterval":4}' > "$config"

echo "== Replace the Electron version"
hdiutil attach electron/*.dmg -mountpoint /tmp/a -nobrowse -quiet; cp -R /tmp/a/Breaksmith.app /Applications/; hdiutil detach -quiet /tmp/a
open $app; sleep 6; pkill -x Breaksmith; sleep 2; rm -f "$log"
hdiutil attach old/*.dmg -mountpoint /tmp/b -nobrowse -quiet; rm -rf $app; cp -R /tmp/b/Breaksmith.app /Applications/; hdiutil detach -quiet /tmp/b
check 'signature is valid' "codesign --verify --deep --strict $app"
check 'command answers' "$bin version | grep -q 2.0.0"

echo "== Run"
node port-check/serve.mjs > server.txt & server=$!
open -a TextEdit; sleep 3
open -g $app
check 'offers the update' 'until_true "[ \$(count) = 1 ]" 30'
sleep 2; ./windows; show update
check 'has no Dock icon' "lsappinfo info -only ApplicationType Breaksmith | grep -q UIElement"
check 'settings are kept' "grep -q '\"longBreakInterval\": 4' '$config'"

osascript -e 'tell application "TextEdit" to activate'; sleep 1; before=$(front)
$bin mini
check 'shows a break' 'until_true "[ \$(count) = 2 ]" 15'
sleep 2; ./windows; show break
check "break leaves the focus alone ($before / $(front))" '[ "$before" = "$(front)" ]'
check 'break ends by itself' 'until_true "[ \$(count) = 1 ]" 15'

sed -i '' 's/"fullscreen": false/"fullscreen": true/' "$config"; sleep 3
$bin mini; until_true '[ $(count) = 2 ]' 15; sleep 2; ./windows; show fullscreen
until_true '[ $(count) = 1 ]' 15; sleep 1
check "focus is back after a full screen break ($before / $(front))" '[ "$before" = "$(front)" ]'

$bin preferences
check 'shows preferences' 'until_true "[ \$(count) = 2 ]" 15'
sleep 3; show preferences
check "preferences take the focus ($(front))" 'front | grep -q Breaksmith'
osascript -e 'tell application "System Events" to keystroke "w" using command down'
check 'preferences close' 'until_true "[ \$(count) = 1 ]" 5'

icon=$(osascript -e 'tell application "System Events" to tell process "Breaksmith" to get {position, size} of menu bar item 1 of menu bar 2' 2>&1); echo "icon at $icon"
IFS=', ' read ix iy iw ih <<< "$icon"
./click $((ix + iw / 2)) $((iy + ih / 2))
sleep 2; show menu
osascript -e 'tell application "System Events" to key code 53'; sleep 1

echo "== Update"
read x y w h layer <<< "$(./windows | awk '$3 == 400' | head -1)"
./click $((x + 90)) $((y + 145)); sleep 1; show updating
check 'installs the update' 'until_true "$bin version | grep -q 2.0.1" 40'
sleep 6
check 'starts again' 'pgrep -x Breaksmith'
check 'signature is still valid' "codesign --verify --deep --strict $app"
check 'nothing else is offered' '[ $(count) = 0 ]'

echo "== Memory in the menu bar"
ps -axo rss,comm | grep -iE "Breaksmith|WebKit"; du -sh $app
footprint -p Breaksmith 2>/dev/null | grep -i "footprint" | head -3

echo "== Desk question"
node -e '
  const fs = require("fs"), file = process.argv[1]
  fs.writeFileSync(file, JSON.stringify({ ...JSON.parse(fs.readFileSync(file)), naturalBreaksInactivityResetTime: 12000, naturalBreaksAnswerTime: 6000 }))' "$config"
input() { osascript -e 'tell application "System Events" to key code 123'; }
pmset -g assertions
check 'video keeps the question away (something here keeps the display on)' '! until_true "[ \$(count) = 1 ]" 20'
for id in $(pmset -g assertions | grep -E "PreventUserIdleDisplaySleep|NoDisplaySleep" | sed -nE 's/.*pid ([0-9]+)\(.*/\1/p' | sort -u); do ps -p $id -o comm=; sudo kill $id; done
sleep 1; pmset -g assertions | head -14
input
check 'asks when there is no input' 'until_true "[ \$(count) = 1 ]" 25'
input
check 'input closes the question' 'until_true "[ \$(count) = 0 ]" 4'
check 'asks again' 'until_true "[ \$(count) = 1 ]" 25'
show asking
check 'counts no answer as a break' 'until_true "[ \$(count) = 0 ]" 10'
sleep 5; input
check 'tells it on return' 'until_true "[ \$(count) = 1 ]" 8'
sleep 1; show returned
kill $server; cat server.txt
pkill -x Breaksmith; cat "$log"
grep '\[error\]' "$log" | grep -v 'DND detection error' && failed=$((failed+1))
exit $failed

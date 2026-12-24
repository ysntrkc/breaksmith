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

(osascript -e 'with timeout of 3 seconds' -e 'tell application "System Events" to tell process "Breaksmith" to click menu bar item 1 of menu bar 2' -e 'end timeout' 2>&1 ||
 osascript -e 'with timeout of 3 seconds' -e 'tell application "System Events" to tell process "Breaksmith" to click menu bar item 1 of menu bar 1' -e 'end timeout' 2>&1) &
sleep 3; show menu
osascript -e 'tell application "System Events" to key code 53'; sleep 1

echo "== Update"
read x y w h layer <<< "$(./windows | awk '$3 == 400' | head -1)"
./click $((x + 90)) $((y + 165)); sleep 1; show updating
check 'installs the update' 'until_true "$bin version | grep -q 2.0.1" 40'
sleep 6
check 'starts again' 'pgrep -x Breaksmith'
check 'signature is still valid' "codesign --verify --deep --strict $app"
check 'nothing else is offered' '[ $(count) = 0 ]'
kill $server; cat server.txt
pkill -x Breaksmith; cat "$log"
grep '\[error\]' "$log" | grep -v 'DND detection error' && failed=$((failed+1))
exit $failed

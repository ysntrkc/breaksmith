# Configuration file

This section covers preferences editable via the app, as well as options and values available only in the preferences file.

All preferences are saved in a JSON file, so you can set Breaksmith in the way you need. Use the `Ctrl/Cmd + D` shortcut while viewing the About section of Preferences, to show debug info and display a clickable link to the preferences file.

It's recommended to Quit *Breaksmith* before editing the preferences file.

To make sure that all works as expected, it's always good idea to check that format of the preferences file is correct, ie. by using [jsonformatter](https://jsonformatter.curiousconcept.com/).

After you make changes to preferences files, some of the values being shown in Preferences or elsewhere might show incorrect value, as the UI is expecting specific values and is not handling cases where user makes manual changes to preferences file.

Some extra preferences can be edited on the Advanced Preferences page of Preferences, also available from the tray or menu bar. These preferences are marked with *(Advanced Preferences)*.

Preferences marked with ![Not Reliable](https://img.shields.io/badge/Not_Reliable-β-yellow) might not work correctly and might break *Breaksmith*. Use at own risk.

**Note:** Mini break preferences use the `miniBreak` prefix; Long break preferences use the `longBreak` prefix.

## Preferences editable in Preferences

Here are the preferences editable in Preferences. If values in Preferences do not suit your style, you could edit them manually:

- `miniBreakDuration` - duration of Mini break (ms); Preferences offers 5-600 s in 5 s steps
- `miniBreakInterval` - interval of Mini break (ms); Preferences offers 5-180 min in 5 min steps
- `longBreakDuration` - duration of Long break (ms); Preferences offers 10-3600 s in 10 s steps
- `longBreakInterval` - number of Mini breaks between two Long breaks. Preferences shows this plus one: `3` is "every 4 breaks"
- `longBreakNotification` - show notification before Long break
- `miniBreakNotification` - show notification before Mini break
- `miniBreak` - enable Mini breaks
- `longBreak` - enable Long breaks
- `miniBreakStrictMode` - enable strict mode for Mini breaks
- `longBreakStrictMode` - enable strict mode for Long breaks
- `longBreakColor` - theme color code for Long breaks,
- `miniBreakColor` - theme color code for Mini breaks,
- `transparentMode` - show break windows as transparent
- `longBreakEndSound` - sound at the end of Long breaks
- `miniBreakEndSound` - sound at the end of Mini breaks
- `fullscreen` - show breaks in fullscreen mode
- `breakInCorner` and `breakCorner` - show breaks in a corner of the screen, see [below](#breaks-in-a-corner-of-the-screen)
- `roundedBreakWindow` - round the corners of break windows. Full screen breaks and regular windows stay as they are
- `ideas` - show a text in breaks: break ideas, or your own text if `useFixedText` is on
- `useFixedText` - show `fixedText` in all breaks instead of break ideas
- `fixedText` - your own text for breaks, as plain text
- `naturalBreaks` - monitor idle time
- `naturalBreaksAsk` - ask whether you are at your desk before idle time counts as a break
- `allScreens` and `screen` - which monitors show breaks, see [below](#monitor-to-show-breaks-on)
- `language` - language
- `useMonochromeTrayIcon` - use monochrome icon
- `trayIconStyle` - icon style for the tray or menu bar: default, time to break, or progress to break
- `silentNotifications` - enable sounds
- `monitorDnd` - monitor Do Not Disturb mode
- `checkNewVersion` - check for new versions

## Editing break ideas
In the preferences file, change `useIdeasFromSettings: false,` to `useIdeasFromSettings: true,` and edit `longBreakIdeas` and `miniBreakIdeas`.

Note that when a new *Breaksmith* version with new break ideas is out, your custom ideas will not be overwritten nor new break ideas will be added to your custom ones. You can reset break ideas to the latest defaults when you "Restore defaults" from Preferences window.

### Using HTML in break ideas
You can use simple HTML formatting in custom break ideas to enhance their appearance:

**Allowed HTML elements:**
- `<a>` - links (only `https://` and `mailto:` URLs are allowed)
- `<b>` - bold text
- `<i>` - italic text
- `<br>` - line breaks
- `<p>` - paragraphs
- `<h1>`, `<h2>`, `<h3>` - headings
- `<img>` - local images (filenames only, see below)

**Using links:**
```json
"longBreakIdeas": [
  {
    "data": ["<b>Stretch Time!</b>", "Try this <a href=\"https://example.com/stretch\">stretching routine</a>"],
    "enabled": true
  }
]
```

**Using local images:**

Place your images in the `images` folder inside Breaksmith's user data directory (see Preferences → About → Debug info for the exact location). Then reference them by filename only:

```json
"longBreakIdeas": [
  {
    "data": ["<b>Desk Yoga</b>", "Try this pose: <img src=\"yoga-pose.png\" width=\"200\">"],
    "enabled": true
  }
]
```
Supported image formats: PNG, JPEG, WebP, GIF. Only images from the local `images` folder are allowed - remote URLs will be blocked for security.

Breaksmith sanitizes all HTML to keep break windows secure by removing any unsupported tags or unsafe content.

## Editing break notification interval *(Advanced Preferences)*
In the preferences file, change `longBreakNotificationInterval: 30000,` to whatever value you want. 30000 is 30 seconds. Same goes for Mini breaks.

## Editing sunrise time to pause breaks until morning
In the preferences file you can set the `morningHour` setting to pause until that hour today or the next day
Otherwise, you can set `morningHour: "sunrise"` and set `posLatitude`, `posLongitude` in
preferences to pause until the actual sunrise in your area.
E.g. if you live in Boston you would set:
`morningHour: "sunrise",`
`posLatitude: 42.3,`
`posLongitude: 71`

## Editing postpone functionality *(Advanced Preferences)*
In the preferences file, you can edit `miniBreakPostpone` and `longBreakPostpone` to enable or disable the ability to postpone breaks, `miniBreakPostponeTime` and `longBreakPostponeTime` to change the postpone time in milliseconds, `miniBreakPostponesLimit` and `longBreakPostponesLimit` to change the number of allowed postpones per break, and finally, `miniBreakPostponableDurationPercent` and `longBreakPostponableDurationPercent` to change the percentage of the break during which the user can postpone it.

## New version notification *(Advanced Preferences)*
In the preferences file, set `notifyNewVersion: false,` to disable new version notification.

## Sounds at the start of breaks *(Advanced Preferences)*
To configure the sound when a break starts, set for example `"miniBreakStartSound": "crystal-glass"`. Same for `longBreakStartSound`. Built-in values: `silence`, `crystal-glass`, `wind-chime`, `tic-toc`, `harp`, `koto`, `bell`, `cloud`, `temple`, `calm`, `sparkle`, `sonar`, `doorbell`, `flute`. Setting the value to `silence` means no sound will be played.

## Different sound for Mini and Long breaks
To use a different end sound for Mini breaks, set `miniBreakEndSound` to your desired value, e.g. `wind-chime`. Use `longBreakEndSound` for Long breaks. Choosing a sound in Preferences sets both end sounds. In manual-finish mode, the end sound plays when the configured duration is reached.

## Custom sounds

To use your own sounds, put WAV files in the `audio` folder inside Breaksmith's user data directory. Open it from Preferences → About by pressing `Ctrl/Cmd + D` and clicking `audioFolder`.

To replace a sound from Preferences, give your file the name of a built-in sound from the list above. For example, save it as `crystal-glass.wav` and select Crystal Glass. Breaksmith will use your file whenever that sound plays, including previews. Delete the file to get the original sound back.

You can also use your own filename, for example `my-sound.wav`. In the preferences file, set `"miniBreakEndSound": "my-sound"` or `"longBreakEndSound": "my-sound"`. The same works for `miniBreakStartSound` and `longBreakStartSound`. Leave out `.wav` in these settings. These sounds won't appear as new choices in Preferences. If you delete the file, change the setting back to a built-in sound.

Filenames can contain letters (`a-z`, `A-Z`), numbers, dots, underscores, and hyphens. Only `.wav` files are supported. The `silence` option always stays silent.

## Different color theme for Mini and Long breaks
To use a different theme for Mini breaks, set `miniBreakColor` in the preferences file to your desired color, e.g. `#123456`. Use `longBreakColor` for Long breaks. Choosing a theme in Preferences sets both colors to the selected preset.

## Natural breaks inactivity time *(Advanced Preferences)*
In the preferences file, set `naturalBreaksInactivityResetTime` to your preferred value (in milliseconds greater than than 20000ms). This is an idle time length, after which *Breaksmith* breaks will be paused until the user resumes activity.

Before that, *Breaksmith* asks whether you are at your desk. Any mouse or keyboard input keeps the timer running as if it never stopped. No answer within `naturalBreaksAnswerTime` milliseconds (default `20000`) counts as a break, and the timer starts over when you return. If you were at your desk after all, `I was at my desk` brings the earlier timer back. Set `naturalBreaksAsk` to `false` to pause breaks without asking.

On Windows and macOS, idle time does not add up while an app keeps the screen on, as browsers do during a video or a call. The inactivity time starts when the video ends. A video that keeps playing while you are away therefore keeps the timer running too.

There is no prompt on the lock screen, during a break, or while breaks are paused. Locking the computer pauses breaks right away, unless `pauseForSuspendOrLock` is `false`.

You can also set `naturalBreaksCheckInterval` in milliseconds: how often idle time is checked. A higher number means lower CPU and energy usage, but slightly less responsive detection. Default value is `2000` which is 2 seconds.

## Do Not Disturb check interval
In the preferences file, set `monitorDndCheckInterval` in milliseconds: how often Do Not Disturb status is checked. A higher number means lower CPU and energy usage, but slightly less responsive detection. On macOS and Linux this check can be relatively expensive, so increasing it can noticeably lower energy usage. Default value is `2000` which is 2 seconds.

## Volume for break sounds *(Advanced Preferences)*
In the preferences file, set `volume` to your preferred value. Default value is `1`, which is 100% volume. Set it, for example, to `0.61` for 61% volume. This applies to both start and end break sounds.

## Available shortcuts
A shortcut is zero or more modifiers and one key, joined with `+`, such as `CmdOrCtrl+Shift+P`.

- Modifiers: `Ctrl`, `Cmd`, `CmdOrCtrl`, `Alt`, `Option`, `Shift`, `Super`
- Keys: `A` to `Z`, `0` to `9`, `F1` to `F24`, punctuation such as `,` and `/`, `Space`, `Tab`, `Enter`, `Escape`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `Up`, `Down`, `Left`, `Right`, `num0` to `num9`, and media keys such as `MediaPlayPause`

## Postpone/finish break shortcut
In the preferences file, set `endBreakShortcut` to your preferred value. We do not validate this input, so please check [Available shortcuts](#available-shortcuts). A shortcut that another application already uses does not work, and the log says so.

If you'd like to disable the shortcut, set value to empty string `""`.

Default value is `CmdOrCtrl+X`.

## Manual finish break mode
If you want breaks to wait for you to finish them manually instead of automatically when the countdown reaches zero, set:

```
"miniBreakManualFinish": true,
"longBreakManualFinish": true
```

Once enabled, the break behaves normally until it reaches 100%, then the window switches to showing elapsed time since the break started. You must press the Finish button or use the `endBreakShortcut` to close the break.

## Toggle breaks shortcut

Toggling between Pause breaks and running breaks.

In the preferences file, set `pauseBreaksToggleShortcut` to your preferred value. We do not validate this input, so please check [Available shortcuts](#available-shortcuts). A shortcut that another application already uses does not work, and the log says so.

If you'd like to disable the shortcut, set value to empty string `""`. That's the default value as well.

## Pause breaks durations and shortcuts

In the preferences file, set `pauseBreaksDurations` to define the timed options in the Pause breaks menu, in the listed order. Each entry has a `duration` in milliseconds and an optional global `shortcut`. For example, for 30 minutes and 90 minutes:

```json
"pauseBreaksDurations": [
  { "duration": 1800000, "shortcut": "" },
  { "duration": 5400000, "shortcut": "CmdOrCtrl+Shift+P" }
]
```

The defaults are 30 minutes, 1 hour, 2 hours and 5 hours, with shortcuts disabled. Use positive multiples of `60000` up to `2147460000`. Invalid entries are skipped; a value that isn't a list falls back to the defaults. Set `[]` to remove timed options and their shortcuts. Until morning and Indefinitely remain available.

Omit `shortcut` or set it to `""` to disable it. See [Available shortcuts](#available-shortcuts). Shortcuts already used by other applications may be unavailable. Existing fixed-duration shortcut preferences are migrated automatically into this list.

The separate `pauseBreaksUntilMorningShortcut` preference sets the Until morning shortcut and defaults to `""` (disabled).

## Skip to the next break shortcut

In the preferences file, set `skipToNextScheduledBreakShortcut`, `skipToNextMiniBreakShortcut`, `skipToNextLongBreakShortcut` to your preferred value. We do not validate this input, so please check [Available shortcuts](#available-shortcuts). A shortcut that another application already uses does not work, and the log says so.

If you'd like to disable the shortcut, set value to empty string `""`. That's the default value as well.

## Reset breaks shortcut

In the preferences file, set `resetBreaksShortcut` to your preferred value. We do not validate this input, so please check [Available shortcuts](#available-shortcuts). A shortcut that another application already uses does not work, and the log says so.

If you'd like to disable the shortcut, set value to empty string `""`. That's the default value as well.

## Start last break again shortcut

In the preferences file, set `startLastBreakAgainShortcut` to your preferred value. Like the `breaksmith last` command, it starts the last Mini or Long break again, with the same idea, even if that break was skipped or postponed. It does nothing while a break is running or breaks are paused. We do not validate this input, so please check [Available shortcuts](#available-shortcuts). A shortcut that another application already uses does not work, and the log says so.

If you'd like to disable the shortcut, set value to empty string `""`. That's the default value as well.

## Appearance *(Advanced Preferences)*
In the preferences file, change `themeSource: 'system'` to either `'light'` or `'dark'` to always use the specified theme.

In the preferences file, change `trayIconThemeSource: 'system'` to either `'light'` or `'dark'` to force the light or dark variant of the tray or menu bar icon instead of following the system theme. On Windows, `'system'` follows the Windows mode used by the taskbar. On macOS and Linux, it follows the same light/dark theme as the rest of Breaksmith (the OS theme, or whatever `themeSource` is set to). On macOS this affects colour icons only; monochrome icons are tinted by the system.

## Break window color
In the preferences file, set `miniBreakColor` or `longBreakColor` to a six-digit hex color, such as `#123456`. Custom colors use the existing default text styling; text contrast is not selected automatically.

## Welcome window *(Advanced Preferences)*
To show the Welcome window again on the next start, change `"isFirstRun"` to `true`.

## Theme transparency *(Advanced Preferences)*
To specify how solid the break window should be when Theme transparency is enabled, set the value of `opacity` from `0` to `1` (which is in turn 0 to 100%). If you want the break window to have a blurred background, set the value of `blurredBackground` to `true` (for macOS only).

## Break background images

To show local images behind Mini and Long breaks, set these preferences:

```json
"breakBackgroundImage": true,
"breakImageFolder": "C:\\Users\\YourName\\Pictures\\Breaks"
```

Use an absolute folder path, such as `/Users/YourName/Pictures/Breaks` on macOS or `/home/yourname/Pictures/Breaks` on Linux. Escape Windows backslashes as `\\` in JSON. By default, `breakBackgroundImage` is `false` and `breakImageFolder` is empty.

Breaksmith loads the list of PNG, JPG, JPEG and WebP files in that folder at startup, without searching subfolders. The list is refreshed on restart.

Images rotate randomly, with one image shared by all screens during each break. A dark overlay keeps the text readable. Opaque images cover theme transparency and macOS background blur.

If a selected file is unavailable, Breaksmith tries one other image. Empty or unreadable folders and failed image loads keep the original background and write an error to the log.

## Break window size *(Advanced Preferences)*
To specify the size of the break window, set the value of `breakWindowHeight` and `breakWindowWidth` from `0` to `0.99` (which is in turn 0 to 99% of the size of the screen). Don't set 100% as that's fullscreen.

## Breaks in a corner of the screen
With `breakInCorner: true`, a break is a small card in the corner that `breakCorner` names: `"top-left"`, `"top-right"`, `"bottom-left"` or `"bottom-right"`. The question whether you are at your desk and the one about an update use the same corner.

- The card never takes the keyboard. Clicks go to the app below it, except on its buttons and links, and on a text that is too long and has to be scrolled.
- Strict mode, skipping and postponing work as in other breaks: in strict mode the card stays until the break is over, but the rest of the screen can be used.
- It appears on the monitors chosen for breaks. If `breakContentScreen` names one monitor, only that one shows it.
- Windows turns on Do Not Disturb by itself while a game or another app is in full screen. These breaks appear anyway. Without a full screen app, Do Not Disturb holds them back after 10 seconds, unless `monitorDnd` is `false`.
- `fullscreen`, `showBreaksAsRegularWindows` and the size of the break window have no effect.

Some games use exclusive full screen, where Windows may show no other window above them. Choose borderless or windowed full screen in the game if the card does not appear.

## Make Breaksmith show breaks as regular windows *(Advanced Preferences)* ![Not Reliable](https://img.shields.io/badge/Not_Reliable-β-yellow)

If you want Breaksmith breaks to act as regular windows (have a titlebar, turn off always on top, be minimizable and focusable) set `showBreaksAsRegularWindows` to `true`.

## Kiosk mode for full screen breaks on macOS *(Advanced Preferences)*

On macOS, full screen breaks use kiosk mode (native full screen), which moves breaks to their own Space with the system slide animation when a break starts and ends. To show full screen breaks in a window covering the whole screen instead, without any animation, uncheck "Use kiosk mode for full screen breaks" in Advanced Preferences, or set `useKioskMode` to `false` in the preferences file. Breaks then open on the current Space, the same way as breaks in a window, also above apps in native full screen, and cover the menu bar and Dock.

This is macOS only, and only applies when breaks are shown in Full screen and `showBreaksAsRegularWindows` is `false`. Setting `breakWindowWidth` and `breakWindowHeight` to `1` for breaks in a window is not the same: macOS keeps such a window below the menu bar.

Without kiosk mode, the app that was active before the break stays active behind the break window, so keyboard input still reaches it during the break. In kiosk mode it doesn't.

## Show break countdown only on one screen

By default, when breaks are shown on all screens (`allScreens: true`), the countdown and break idea are shown on every screen. If you'd rather keep the other screens blanked and show the countdown and idea on a single screen only, set `breakContentScreen` in the preferences file to one of:

- `"all"` - show the content on all screens (default)
- `"primary"` - show the content only on the primary screen
- `"cursor"` - show the content only on the screen where the cursor is when the break starts
- a screen index (e.g. `0`, `1`) - show the content only on that screen

This option has no effect when `allScreens` is `false` or when `showBreaksAsRegularWindows` is `true`. Invalid values fall back to `"all"`.

## Control break reminders based on running programs

By editing `appExclusions` in the preferences file, you can automatically control when Breaksmith schedules break reminders based on running programs.

To pause break reminders while any of the listed programs are running, use `"rule": "pause"`:

Linux
```
"appExclusions": [
    {
        "rule": "pause",
        "active": true,
        "commands": [
            "/usr/bin/vlc",
            "signal-desktop"
        ]
    }
]
```

Windows
```
"appExclusions": [
    {
        "rule": "pause",
        "active": true,
        "commands": [
            "librewolf.exe",
            "masseffectlauncher.exe"
        ]
    }
]
```

To allow break reminders only while at least one listed program is running, use `"rule": "resume"`. Break reminders are paused when none of the listed programs are running:

Linux
```
"appExclusions": [
    {
        "rule": "resume",
        "active": true,
        "commands": [
            "/usr/bin/vlc",
            "signal-desktop"
        ]
    }
]
```

Windows
```
"appExclusions": [
    {
        "rule": "resume",
        "active": true,
        "commands": [
            "librewolf.exe",
            "masseffectlauncher.exe"
        ]
    }
]
```

The `active` setting enables or disables a rule. You can specify multiple rules in `appExclusions`. Breaksmith uses only the first rule marked `"active": true`; all later rules are ignored, even if the selected rule matches no running program. Both `pause` and `resume` rules can be present in the file, but they are not combined. If no rule is active, running programs do not affect break reminders.

Within the selected rule, any matching entry in `commands` is enough. Matching uses case-sensitive substrings of the process name or command line reported by the operating system. Match the capitalization as reported, which may differ from the program's display name. For example, `"exe"` matches any process whose reported name or command line contains `"exe"`.

On Windows, use process names such as `librewolf.exe`, without paths. The process-listing API used by Breaksmith reports only process names on Windows, so paths will not match.

Manually pausing Breaksmith stops monitoring running programs for the duration of that pause. When you resume, or a timed pause ends, monitoring restarts and the selected rule applies again. Resuming does not disable the rule.

You can also specify `appExclusionsCheckInterval` in milliseconds: lower number means more often checks, but also higher CPU usage. Default value is `2000` which is 2 seconds.

## Pause breaks on Suspend/Lock ![Not Reliable](https://img.shields.io/badge/Not_Reliable-β-yellow)
If you don't want to reset breaks once system is back from Suspend/Lock, set `pauseForSuspendOrLock` to `false`.

## Monitor to show breaks on
Choose the monitor in Preferences > Settings. In the file, `allScreens: true` shows breaks on every monitor. With `allScreens: false`, `screen` is one of:
- `"primary"` - the primary monitor as given by the OS
- `"secondary"` - the first monitor that is not the primary one
- `"cursor"` - the monitor where the cursor is
- `"id:<number>"` - a specific monitor, written by Preferences when more than two monitors are connected
- `"0"`, `"1"`, ... - monitor by position in the OS list; the order can change, so prefer the options above

`"secondary"` and `"id:..."` are looked up at the start of each break. If that monitor is not connected, the break is shown on the primary monitor.

## Show current time in breaks *(Advanced Preferences)*
To show current time in breaks, set the value of `currentTimeInBreaks` from `false` to `true`.

To change the clock's font size, set `currentTimeInBreaksFontSize` to a number in pixels, for example `48`. The default is `28`.

To change how the time is shown, set `currentTimeInBreaksFormat` to a [Luxon format string](https://moment.github.io/luxon/#/formatting?id=table-of-tokens). The default is `"tt"` (localized time with seconds). For example, `"cccc, D, tt"` also shows the weekday and date.

## Break Health Mode
Inspired by the screen-edge vignette used in video games to indicate low health, this mode adds a visual indicator around the edges of your break screen. The effect starts subtle and grows more intense each time you skip or postpone a break, and fades back down when you let breaks complete naturally. To enable it, set `breakHealthMode` to `true`.

## Hide the tray or menu bar icon *(Advanced Preferences)*
To hide the *Breaksmith* icon in the tray or menu bar, set the value of `showTrayIcon` from `true` to `false`.

Note that this will disable graphical way of opening Breaksmith Preferences. To access Preferences, you will have to use command line options (ie: `breaksmith preferences` on Linux).

## Tray or menu bar access in Strict mode
If you want to open the *Breaksmith* menu from the tray or menu bar even in Strict mode, set `showTrayMenuInStrictMode` to `true`.

## Show custom message in Preferences
If you want to show custom message in Preferences, set `customPreferencesMessage` to string of your liking.

This might be useful for corporate installations.

## Disable app update functionality
If you want to disable functionality around app updates, set `disableAppUpdateFeatures` to `true`. This will make Breaksmith not to check for new versions and hide related elements from the app. This value takes preference over `checkNewVersion` and `notifyNewVersion`.

This might be useful for corporate installations.

## Hide location of preferences file in Debug info
If you want to hide location of preferences file in Debug info, set `hidePreferencesFileLocation` to `true`.

This might be useful for corporate installations.

## Hide Strict Mode preferences
If you want to hide Strict Mode preferences section from the Preferences window, set `hideStrictModePreferences` to `true`.

This might be useful for corporate installations.

## Use X11 backend on Wayland
Wayland does not let apps choose where their windows go or keep them on top. On Linux Wayland sessions, Breaksmith therefore uses X11 (XWayland) if it is there. To use Wayland itself, set `forceX11OnWayland` to `false` and restart it; all break windows can then open on one monitor, and small windows in the middle of the screen. Starting it with the environment variable `GDK_BACKEND=wayland` does the same once; Breaksmith never changes that variable if it is already set.

X11 does not fully fix global keyboard shortcuts. On GNOME, for example, they register but only work while an X11 window has focus.

## Sync
The Sync page of Preferences connects computers with a code. Everything is encrypted with it before it goes to the server; [server/README.md](../server/README.md) says what the server can see.

These preferences stay separate on each computer: `allScreens`, `screen`, `breakContentScreen`, `breakInCorner`, `breakCorner`, `openAtLogin`, `breakBackgroundImage`, `breakImageFolder`, `appExclusions`, `useKioskMode`, `syncServer` and those that hide parts of Preferences.

`syncServer` is empty for Breaksmith's own server. To use yours, set its address, such as `"syncServer": "wss://breaksmith-sync.example.workers.dev"`.

The code and what sync has to remember are in `sync.json`, in the same folder as the preferences file. Do not share this file.

## Statistics file
Breaks are remembered in `statistics.db`, an SQLite file in the same folder as the preferences file. "Restore defaults" does not touch it. To start over, quit *Breaksmith* and delete the file. While sync is on, the other computers bring the breaks back.

A break that was postponed counts once, with how it ended. Time away from the desk (an unanswered "Are you at your desk?", or a locked screen for at least a minute) is counted separately; absences of more than 4 hours are not shown. Locking the screen during a break and staying away until its end counts as a taken break.

## Set automatic start from config file
If you want autostart to work based on the value from config file, set `openAtLogin`.

This might be useful for corporate installations.

## Known issues
- On Linux Wayland sessions, global shortcuts can appear configured but fail to work. Use the *Breaksmith* icon in the tray and the break controls.
- On Linux Wayland sessions, all break windows can open on one monitor when X11 is turned off. See [`forceX11OnWayland`](#use-x11-backend-on-wayland).

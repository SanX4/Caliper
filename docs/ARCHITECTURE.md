# Architecture

```
AI apps (Claude, Cursor, Codex)        you
        | MCP over stdio                |
  caliper-cli.exe                 window (Svelte in WebView2)
        | named pipe, this Windows user | Tauri commands and events
        +--------------+----------------+
                       v
             caliper.exe, the only writer
     commands, timer, reminders, repeats, undo, tray
                       v
                 SQLite (WAL)
```

Everything that changes data is a method name with JSON parameters, handled by one function in
`crates/core/src/store.rs`. The window, the command line and AI apps all use it, so what one can do
the others can, except for a short list that only a person may do: emptying the trash and working
with backups.

## Folders

| Folder | Holds |
|---|---|
| `crates/core` | The data and all rules. Knows nothing about windows, pipes or Tauri |
| `crates/protocol` | The contract between the programs, the named pipe, and the product's names |
| `crates/cli` | `caliper-cli.exe`: the command line and the MCP server |
| `crates/shell` | What both apps say outside their screens: notifications, the task at hand, files, what a release has for them |
| `crates/sync` | The link between a phone and the computer: pairing, encryption, finding each other |
| `crates/mobile` | The core as the Android app calls it, and what Android is to show and when |
| `src-tauri` | `caliper.exe`: window, tray, notifications, shortcuts, the small window, connecting AI apps |
| `ui` | The interface, in Svelte 5. Translations are in `ui/src/i18n` |
| `android` | The Android app in Kotlin: the web view, alarms, notifications, the widget, tiles, files |
| `installer` | The setup program and `package.ps1`, which makes a release |
| `scripts` | Building, checks that drive the real app, measurements |
| `brand` | The logo kit |

## Core

- `store.rs` runs each request in a transaction and `history.rs` records what it changed, row by row,
  through triggers in `db.rs`. Undo puts those rows back, except for fields that were edited again
  since. The record names who made the change.
- A `request_id` makes a repeated request harmless: an AI that asks twice gets the first answer.
- `quick_add/` reads typed tasks. `recurrence.rs` says when a repeating task is due. Both are checked
  in `tests/golden.rs` against answers from Super Productivity's own code, which
  `scripts/golden/build.mjs` can make again.
- Dates are stored as Gregorian. `calendar.rs` decides what a month or a year means, in the Gregorian
  or the Jalali calendar.
- The timer is a start time, not a tick. Time is booked when it stops and at a checkpoint every
  minute, so a crash loses a minute at most.
- Reminders compute the next moment to wake up and sleep until then.

## Window

Closing the window hides it and keeps its web view for 60 seconds, so that opening it again is
instant. Then the web view is destroyed, and one process stays in the tray. The small always-on-top
window with the task at hand is drawn with Windows' own functions, because a second web view would
take a hundred megabytes.

## On Android

The same screens run in the system's web view and reach the core through `crates/mobile` instead of
Tauri. The app has no server and no service, and uses the network only for the user's own computer and
for its own updates.

- After every change, and whenever Android wakes the app, the core is asked for a `look`
  (`crates/mobile/src/look.rs`): what to notify of, what the running timer and the widget show, and
  when the next thing is due. `Outside.kt` hands that to Android and sets one exact alarm. In
  between nothing runs. A test for each promise is in `look.rs`.
- The timer and focus sessions are moments in the database. The clock in the notification and on the
  widget is Android's own.
- `Store::open_unattended` is for an app that is not there all the time. A timer goes on while the
  process is gone, even over a restart of the phone, and is booked when somebody asks. On Windows a
  gap of more than 150 seconds still counts as sleep.
- Nobody can tell whether a person still works, so after two hours a notification asks. "Take that
  time off" takes all since the timer was last known to be right.
- 30 seconds after the app is left, its process ends: the web view gives its memory back in no other
  way. Buttons outside the app start it again without the web view.
- `Assistant.kt` is an app function: Android starts the app for it without the web view. It reaches the
  core as `assist`, which is `add_tasks` in the name of an AI and nothing else. To try it:
  `adb shell cmd app_function execute-app-function` with `app.caliper.Assistant#addTask`.
- The language of the app decides what is said. Only the names that Android's own lists show follow
  the phone; Gradle takes them from the same translations.

## Phone and computer

`crates/core/src/sync.rs` decides what is sent and what stays, and knows no network. `crates/sync` is
the rest.

- Triggers note the moment of each changed field, in a clock that never goes back. A batch holds the
  rows changed since the last one that the other side confirmed. For each field the later moment
  wins; a deleted row stays noted as deleted. A link that breaks off at any point only means that
  something is sent twice. `sync/tests.rs` lets three devices do random things and lose their link at
  random, and compares them.
- Steps of AIs go along with their old values, so that either device can show and undo them.
- The timer belongs to the device that started it, which books its time. Others show it, and can
  stop it.
- The computer listens on port 47315 while it has a phone or shows a code. The phone calls the
  addresses it knows, and asks around in its network when none answers. Keys are in `devices.json`
  beside the database, never in a backup.
- The first time, both use a code of 60 bits in a Noise `XXpsk0` handshake, and somebody says yes on
  the computer. Later it is `IK` with the keys from then. A backup is made on both before the lists
  come together.
- While the app is open the link stays open and changes go over at once. While it is closed,
  `Sync.kt` calls once an hour as an Android job.
- An app made for Android 17 (`targetSdk` 37) has to ask the user for `ACCESS_LOCAL_NETWORK` before it
  may do this. With 36 Android gives it by itself.

## Updates

Every release has a list of its files with their sums, `SHA256SUMS.txt`. Its names tell the version, so
this one small file says all there is to know; `crates/shell/src/updates.rs` reads it. An older version
is never taken.

- On Windows the list needs a signature by the key of the releases, whose public half is in
  `src-tauri/release-key.bin`. List, signature and file wait in `update` in the data folder and are
  checked again before anything runs. Then a second run of `caliper.exe` runs the setup without
  questions, or changes the files of a portable copy, and starts the app again, the old one if it did
  not work. A version that has failed is not tried again by itself.
- On Android `Updates.kt` hands the file to Android, which itself refuses another key.
- `scripts/update-check.mjs` goes through all of it on Windows with releases of its own.

`scripts/android-release.ps1` makes the app for others, and signs the list. Run it after
`installer/package.ps1`; `scripts/release-check.mjs` says whether all files of a release are there. The key stays outside the
repository: whoever has the app can only be given a version signed with the same one.

`node scripts/link-check.mjs` connects the packaged Windows app and the phone's screens.

## AI apps

`caliper-cli.exe mcp` is a hand-written MCP server over stdio. Its tools and their schemas are in
`crates/cli/src/tools.json` and `defs.json`. It starts `caliper.exe` when it is not running.

AI apps keep the server running for days. An update renames the running file and puts the new one in
its place. The old process then starts the new program and only passes messages on, and tells the AI
that the tools have changed. `update.rs` does this.

`src-tauri/src/clients.rs` knows where each AI app keeps its settings and changes only the entry
called `caliper`.

## Data

`%USERPROFILE%\.caliper` holds the database, the backups and the web view's files. When
`portable.txt` or a folder `data` is beside the programs, `data` is used instead. `--data-dir` and
`CALIPER_DATA_DIR` go before both.

`backup.rs` makes a copy on each day with changes and one before each restore, import and new
database version. 7 daily, 5 weekly and 12 monthly copies are kept. A damaged database is set aside
at the start, and the newest good copy is used.

## Setup

`installer/caliper.iss` is an Inno Setup script. Its texts come from the `setup.` entries of the
app's own translations, and those of Inno Setup's Persian file are in `installer/Farsi.isl`.

- It asks a running Caliper to leave with `caliper.exe --quit`, which returns when the data is safe.
- It renames programs that are in use. The app deletes the old files when it next starts.
- If Setup fails, the programs of before are put back.
- Uninstalling runs `caliper.exe --uninstall`, which takes back what the app has set outside its
  folder, or `--uninstall-with-data`.

## Building

`scripts/build.ps1` builds the interface and both programs. It puts the C runtime inside them, so a
fresh Windows needs nothing more, and fails if a program names a folder of the computer it was built
on.

## Names

The product's name and id are in `crates/protocol/src/product.rs`, `src-tauri/tauri.conf.json` and the
two `Cargo.toml` files of the programs. The test `product_names_agree` fails when they differ.
Translations write `{app}` for the name.

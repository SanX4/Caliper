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
| `src-tauri` | `caliper.exe`: window, tray, notifications, shortcuts, the small window, connecting AI apps |
| `ui` | The interface, in Svelte 5. Translations are in `ui/src/i18n` |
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

# Contributing

Bug reports and pull requests are welcome.

## Reporting a bug

Open an issue with your Windows version, the Caliper version, whether you use the installed or the
portable copy, the language and calendar you use, what you did, and what happened. Remove task
titles, paths or anything else you would not want public.

## Changing the code

1. Build as described in the [README](README.md#build-from-source).
2. Make the change, with a test that fails without it.
3. Run the checks below. They must pass.

```powershell
. .\scripts\env.ps1                  # keeps downloads and temp files in the project
cargo test --workspace
cargo clippy --workspace --all-targets
npm run check --prefix ui
node scripts\e2e-mcp.mjs release     # an AI's session over MCP, with the app closed at first
node scripts\ui-check.mjs            # uses the real window like a person would
node scripts\ui-check-lists.mjs      # the same for projects, tags, inbox, upcoming
node scripts\ui-check-more.mjs       # and reminders, focus, settings
node scripts\ui-check-plan.mjs       # planner, calendar, boards, habits, history, both languages
node scripts\ui-check-data.mjs       # backups, import, start with Windows, widget
node scripts\installer-check.mjs     # installs, updates and uninstalls, in .cache
node scripts\portable-check.mjs      # the portable copy, after installer\package.ps1
node scripts\update-check.mjs        # updates both kinds of copy, from releases of its own
node scripts\ui-motion.mjs           # frame times of the main movements with 500 tasks
node scripts\link-check.mjs          # a phone's screens and the Windows app with one list
node scripts\phone-check.mjs         # the phone's screens, without a phone
node scripts\phone-check-screens.mjs # every one of them, and what the guide promises
node scripts\phone-check-access.mjs  # room for a finger, contrast, names, large text
```

The scripts use throwaway data in `.cache` and never your own. Their windows open on the second
monitor, if there is one, and do not take the focus. Run `ui-check-data` and `installer-check` one
after the other: they share a registry key.

Rules that decide a review:

- **Tasks must never be lost.** A change that weakens undo, the trash or the backups is not accepted.
- An AI gets no way to do what cannot be undone.
- Nothing works or moves while the app is at rest.
- `crates/core` knows nothing about Tauri or the window.
- Code and file names are in English. Other languages are in data files such as `ui/src/i18n/fa.json`.
- Colours, distances and movements come from `ui/src/styles/tokens.css`.
- New third-party code needs a licence that fits GPL-3.0-only. Run `node scripts\licenses.mjs` after
  changing dependencies.

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) describes the layout, and
[docs/DESIGN.md](docs/DESIGN.md) how the program looks and moves.

By contributing you agree that your work is licensed under GPL-3.0-only.

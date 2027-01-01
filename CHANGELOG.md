# Changelog

All notable changes to Caliper are listed here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Before 1.0, any
release may change how things work.

## [Unreleased]

## [0.5.0] - 2027-01-01

### Added

- **Caliper updates itself**, on Windows and on Android. Once a day it looks on GitHub for a new
  version, gets it and checks it. One click puts it in place; on Windows it also happens by itself
  when Caliper starts with Windows. **Settings > Updates** has a switch for it.

### Fixed

- A repeating task reminds the day before every time, not only the first, and a
  reminder that is changed later counts for the ones to come.
- A repeating task still reminds when the computer comes on after its time.

## [0.4.0] - 2026-12-29

### Added

- **Caliper for Android**, with every screen of the Windows app made for touch,
  reminders that ring with the app closed, a timer in the notifications, a
  small widget with the task at hand, two tiles, and sharing to Caliper from any app.
- **One list on the phone and the computer.** They talk to each other directly
  and encrypted, with no server and no account. Connect a phone under
  **Settings > Phone**. The computer opens a port only for that.
- What an AI did on the computer shows on the phone, and can be undone there.
- The assistant of an Android 16 phone can add a task, and only that. Google does not let Gemini use
  it yet, see [what Caliper cannot do](docs/LIMITATIONS.md).

### Changed

- An empty Today shows how far the day is: the sun on the scale of a caliper, and a moon at night.

## [0.3.1] - 2026-12-25

### Added

- **Redo** with **Ctrl+Y** and from the search.
- Archived habits are listed below the others and can be restored.
- A message with **Undo** when a project or a habit goes to the archive.
- The menu of a task can move it to any section, and a subtask opens its own
  details, with a way back to its task.
- The window opens where it was and as large as it was.
- The days of a week are chosen the same way for habits and repeating tasks.

### Changed

- The calendar opens at eight in the morning, shows three all-day tasks a day
  and the rest on demand, and marks the present time.
- Columns of the planner and the boards have equal gaps on both sides.
- Panels of a board are called columns, and many texts are clearer in both
  languages.
- Text in the light look and red buttons are easier to read.
- The search in the archive and the trash is there only when there is something
  to search.

### Fixed

- Boards, Habits and Notes no longer read their data over and over while they are
  open. That kept the processor busy, froze a card that was just put down, and
  could keep it from being taken again.
- Dragging a task to the end of a long list scrolls it, and a quick hand no
  longer loses the task.
- Long titles no longer widen the page, push controls away or leave the middle
  of the focus screen.
- Undoing with the keyboard takes away the message about that change, so that it
  is not undone twice.
- The keys for the list rest while a form is open.
- A setting that could not be saved goes back to what is really stored.
- "Done around" names the day when the work reaches into tomorrow.
- The time of the running task takes the colour of its project everywhere.
- The small always-on-top window has the icons of the app, on Windows 10 too.
- Focus rings are no longer cut off, and Tab follows the order on the screen.
- Dates in another year show their year, and numbers and plurals are right in
  both languages.

## [0.3.0] - 2026-12-25

The first public release.

### Added

- **Tasks** with subtasks, Markdown notes, attachments, priorities, estimates,
  due days and times, deadlines and repeats, in projects, folders, sections and
  tags.
- **Quick add.** `Call Sam @tomorrow 10:00 #calls 30m` sets everything in one
  line, in English and in Persian.
- **AI apps can work in it.** Claude Desktop, Claude Code, Cursor and Codex
  connect with one click and get 18 tools over MCP. Every change they make is
  shown, listed and can be undone.
- **A command line**, `caliper-cli`, with the same tools.
- **Today, upcoming, planner, calendar and boards** to plan with, and an end of
  the day that tidies up.
- **A timer**, Pomodoro, Flowtime and countdown sessions, break reminders, and a
  small always-on-top window with the task at hand.
- **Habits, notes and a history** with a worklog, charts and CSV export.
- **English and Persian**, with a right-to-left layout and the Gregorian or the
  Jalali calendar.
- **Daily backups**, and import of Super Productivity backups.
- **A setup program** in English and Persian that lets you choose the folder,
  needs no administrator rights and updates Caliper while it is in use.
- **A portable copy** that keeps its data beside the program.

### Fixed

- `caliper-cli.exe` no longer needs the Visual C++ runtime, which a fresh Windows
  does not have.

[Unreleased]: https://github.com/SanX4/Caliper/compare/v0.5.0...HEAD
[0.5.0]: https://github.com/SanX4/Caliper/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/SanX4/Caliper/compare/v0.3.1...v0.4.0
[0.3.1]: https://github.com/SanX4/Caliper/compare/v0.3.0...v0.3.1
[0.3.0]: https://github.com/SanX4/Caliper/releases/tag/v0.3.0

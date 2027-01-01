<p align="center">
  <img src="brand/png/caliper-app-icon-256.png" width="128" height="128" alt="Caliper icon: a blue check mark shaped like the jaws of a caliper, on a dark tile">
</p>

<h1 align="center">Caliper</h1>

<p align="center">
  <b>A free, open-source task manager and planner for you and your AI, written in Rust.</b><br>
  Plan the day, track the time, and let Claude, Cursor or Codex work in the same list.
</p>

<p align="center">
  <img alt="Written in Rust" src="https://img.shields.io/badge/written%20in-Rust-b7410e?style=flat-square&logo=rust">
  <img alt="Windows 10 and 11, 64-bit" src="https://img.shields.io/badge/Windows%2010%20%C2%B7%2011-x64-2f7bf5?style=flat-square">
  <img alt="Android 10 and newer" src="https://img.shields.io/badge/Android-10%2B-2f7bf5?style=flat-square">
  <img alt="License: GPL-3.0-only" src="https://img.shields.io/badge/license-GPL--3.0--only-3a3a3a?style=flat-square">
  <img alt="Status: early release" src="https://img.shields.io/badge/status-early%20release-d69e2e?style=flat-square">
  <br>
  <a href="https://github.com/SanX4/Caliper/releases/latest"><img alt="Latest release" src="https://img.shields.io/github/v/release/SanX4/Caliper?style=flat-square&label=release&color=3d6fe0"></a>
  <a href="https://github.com/SanX4/Caliper/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/SanX4/Caliper/total?style=flat-square&color=3d6fe0"></a>
  <a href="https://github.com/SanX4/Caliper/actions/workflows/checks.yml"><img alt="Checks" src="https://img.shields.io/github/actions/workflow/status/SanX4/Caliper/checks.yml?style=flat-square&label=checks"></a>
</p>

<p align="center">
  <a href="https://github.com/SanX4/Caliper/releases/latest"><b>⬇ Download for Windows and Android</b></a> ·
  <a href="#features">Features</a> ·
  <a href="#everything-in-the-box">Everything in the box</a> ·
  <a href="#careful-with-your-tasks">Your tasks</a> ·
  <a href="#under-the-hood">Under the hood</a> ·
  <a href="#build-from-source">Build</a>
</p>

<br>

<p align="center">
  <img src="docs/images/caliper.webp" alt="Moving preview: a task is typed and added, another is ticked off, an assistant adds two tasks, then the planner, the calendar, a card dragged across a board, and the history" width="100%">
  <br>
  <sub>The real app, driven by a script, with made-up tasks.</sub>
</p>

<br>

<p align="center">
  <img src="docs/images/today.png" alt="The Today screen: overdue and today's tasks, one with its timer running, and the details of a task with notes and subtasks on the right" width="100%">
  <br>
  <sub>Today, with a timer running and a task open beside the list.<br>
  Every screenshot here is the real app, with made-up tasks.</sub>
</p>

<br>

<table>
  <tr>
    <td width="25%" valign="top">
      <h3>🤖 Made for your AI too</h3>
      Claude, Cursor and Codex can open Caliper and add, change or finish tasks. You see each change as it happens.
    </td>
    <td width="25%" valign="top">
      <h3>🪶 Light</h3>
      Programs of about 6 MB. With the window closed, one process with about 6 MB of memory keeps the timer and reminders going.
    </td>
    <td width="25%" valign="top">
      <h3>🛡️ Safe to use</h3>
      Undo for every change, a trash, and daily backups that no AI can reach. Your data stays on your computer.
    </td>
    <td width="25%" valign="top">
      <h3>🎒 Install or carry</h3>
      A setup program that needs no administrator rights, or a portable folder that keeps everything inside itself.
    </td>
  </tr>
</table>

<br>

## Features

<table>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/light.png" alt="The Today screen in the light look, with the message: Your Assistant added Book the train to Hamburg, and an Undo button" width="100%">
      <br>
      <sub>An assistant has added a task. Undo is one click away.</sub>
      <h3>Tell your AI, see it here</h3>
      “Add three tasks for the website, the first one tomorrow at 10, and start its timer.” Caliper gives AI apps 18 tools over MCP, opens by itself when it is closed, and says who changed what.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/connect.png" alt="The Connect an AI page with Claude Desktop, Claude Code, Cursor and Codex, two of them connected" width="100%">
      <br>
      <sub>Two apps connected, two to go.</sub>
      <h3>Connected in one click</h3>
      Press <b>Connect</b> beside your AI app. Only Caliper's own entry in that app's settings changes. No account, no key and no network port.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/quick-add.png" alt="The line for a new task with Call Sam @tomorrow 10:00 #calls 30m, the date, tag and length marked in colour" width="100%">
      <br>
      <sub>One line, and the date, tag and estimate are set.</sub>
      <h3>Type it once</h3>
      <code>Call Sam @tomorrow 10:00 #calls 30m</code> is a whole task. Projects, priorities, deadlines and repeats work the same way, in English and in Persian.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/planner.png" alt="The planner with a column for overdue tasks and one for each day, each with the sum of its estimates" width="100%">
      <br>
      <sub>The coming days, with the hours each one asks for.</sub>
      <h3>Plan days that fit</h3>
      Drag tasks from day to day and see the sum of their estimates before the day is too full. <b>Finish the day</b> moves what is left and keeps a note of how it went.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/calendar.png" alt="The week in the calendar, with timed tasks as blocks" width="100%">
      <br>
      <sub>A week, with tasks at their hours.</sub>
      <h3>See it on the clock</h3>
      Day, week and month. Drag a block to move it, pull its edge to change the estimate, or click an hour to write a task there.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/boards.png" alt="A board with the columns To do, In progress and Done" width="100%">
      <br>
      <sub>A board for work.</sub>
      <h3>Boards your way</h3>
      Start with a Kanban board or an Eisenhower matrix, or set up columns of your own that collect tasks by tag, project and state.
    </td>
  </tr>
  <tr>
    <td width="50%" valign="top">
      <img src="docs/images/history.png" alt="The history: time worked this week as bars, by project, and a year of days as a heat map" width="100%">
      <br>
      <sub>Where the week went.</sub>
      <h3>Know where time goes</h3>
      One key starts the timer on a task. Pomodoro, Flowtime and countdown sessions run along with it, and the history adds it all up, with a worklog to correct and export as CSV.
    </td>
    <td width="50%" valign="top">
      <img src="docs/images/persian.png" alt="The Today screen in Persian, laid out from right to left, with a Jalali date" width="100%">
      <br>
      <sub>The same screen in Persian.</sub>
      <h3>English and Persian</h3>
      A true right-to-left layout, Persian digits, and new tasks typed in Persian, with words such as those for tomorrow and every Monday. Dates, months and repeats follow the Gregorian or the Jalali calendar, as you choose.
    </td>
  </tr>
</table>

<br>

## Everything in the box

<table>
  <tr>
    <td width="33%" valign="top">
      <h4>✅ Tasks</h4>
      Subtasks · Markdown notes · links and files · priorities · estimates · due days, times and deadlines · repeats · projects, folders, sections and tags · inbox
    </td>
    <td width="33%" valign="top">
      <h4>⏱️ Time</h4>
      Timer · time per day · Pomodoro, Flowtime and countdown · break reminders · a question about time you were away · a small always-on-top window with the task at hand
    </td>
    <td width="33%" valign="top">
      <h4>🗓️ Planning</h4>
      Today and upcoming · day planner · calendar by day, week and month · boards · end of the day with a note and a mood
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top">
      <h4>🌱 Habits and notes</h4>
      Habits by count or by time · habits to cut down on · chosen weekdays · streaks and months at a glance · Markdown notes, pinned or in a project
    </td>
    <td width="33%" valign="top">
      <h4>🤖 AI and command line</h4>
      MCP server for AI apps on your computer · the same tools from a terminal · a list of what AIs changed, each with its own undo
    </td>
    <td width="33%" valign="top">
      <h4>⚙️ On your desktop</h4>
      Tray icon · reminders · global shortcuts · command palette · dark and light looks · less motion · daily backups · import from Super Productivity
    </td>
  </tr>
  <tr>
    <td width="33%" valign="top" colspan="3">
      <h4>📱 On your phone</h4>
      The same screens on Android, made for touch · the same tasks as on the computer, straight from one to the other and encrypted · reminders with the app closed · a widget · tiles in the quick settings · share from any app
    </td>
  </tr>
</table>

If you know [Super Productivity](https://github.com/super-productivity/super-productivity), you will feel at home: Caliper is modelled on it. See [License and credits](#license-and-credits).

<a id="how-to-use-it"></a>

## How to use it

1. Press **N** and type a task, such as `Water the plants @every sunday`. **Enter** adds it.
2. **T** starts the timer on the selected task, **Space** completes it and **Ctrl+K** finds anything.
3. Open **Connect an AI**, press **Connect** beside your app and restart that app. Then ask it: “What is on my list today?”

The [guide](docs/GUIDE.md) covers typing tasks, planning, focus sessions, connecting an AI, the command line, backups and the shortcuts.

## Careful with your tasks

- **Every change can be undone**, yours with **Ctrl+Z** and an AI's from its message or its list of changes. Undoing an AI's change keeps what you have edited since.
- What is deleted goes to the **trash**. An AI cannot empty it.
- A **backup** is made on every day you change something: 7 daily, 5 weekly and 12 monthly ones are kept. An AI cannot list, restore or delete them. If the data file is ever damaged, Caliper sets it aside and opens the newest good backup.
- Files an AI attaches are **not run**: only plain documents, pictures, sound and video open with a click. Anything else is shown in its folder.
- Caliper has **no account and no telemetry**. It goes online for one thing: once a day it asks GitHub for a new version of itself. That can be switched off, and nothing about you or your tasks is sent. What a connected AI app reads from your list does go to that app and its provider.

## Download

Get Caliper from the [latest release](https://github.com/SanX4/Caliper/releases/latest). It needs
64-bit Windows 10 (version 1809) or 11, or a 64-bit ARM phone with Android 10 or newer.

| File | What it is |
|---|---|
| `Caliper-<version>-windows-x64-setup.exe` | Installs for your user in a folder you choose, without administrator rights, in English or Persian. Adds a Start menu entry and an uninstaller, which asks whether to keep your tasks. They are in `%USERPROFILE%\.caliper`. |
| `Caliper-<version>-windows-x64-portable.zip` | Unzip and run `caliper.exe`, also from a USB drive. While `portable.txt` is beside it, your tasks stay in the folder. |
| `Caliper-<version>-android-arm64.apk` | The app for Android. Open it on the phone and allow the install. [How to connect it](docs/GUIDE.md#connect-a-phone) to the computer. |
| `SHA256SUMS.txt` | Checksums of the files above. Its signature, `SHA256SUMS.txt.sig`, is for the updates of the app. |

What changed in each version is in the [changelog](CHANGELOG.md). From 0.5.0 on, Caliper
[updates itself](docs/GUIDE.md#updates). To come from an older version, run the new setup over the old
one: it closes Caliper by itself, and connected AI apps carry on.

> [!NOTE]
> The downloads for Windows are not code-signed, so Windows SmartScreen may warn the first time you run them
> ("More info", then "Run anyway"). To check a file against `SHA256SUMS.txt`, run
> `Get-FileHash` on it in PowerShell.

> [!IMPORTANT]
> **This is an early release**, still before version 1.0. Caliper has been tried on Windows 11
> and on one phone, a Galaxy S24+.
> Please [report what breaks](https://github.com/SanX4/Caliper/issues).

<a id="what-it-cannot-do-yet"></a>

### Known gaps

- Windows and Android only, and no code signing for Windows.
- A computer can have the same tasks as a phone, but not as another computer.
- No connections to GitHub, Jira or calendars, and no plugins.
- Only AI apps that run on your computer can connect, not the web versions of ChatGPT or Claude.

The [full list](docs/LIMITATIONS.md) says exactly where the edges are.

## Under the hood

- **One small process:** everything runs in Rust. Closing the window ends its web view after a minute, and what stays is a single process with about 6 MB of memory.
- **One way in:** the window, the command line and AI apps send the same commands to the same core, so they all get the same checks, the same undo and the same history.
- **No server:** a phone gets its tasks straight from the computer, encrypted. The computer opens a port only once you connect a phone.
- **A pipe for AI:** AI apps start `caliper-cli.exe`, which reaches the app through a named pipe that only your Windows user can open.
- **Quiet at rest:** no ticking timers and no endless animations. Reminders sleep until the next one is due.
- **Tested as it is used:** quick add and repeats are compared with Super Productivity's own code on thousands of inputs, and scripts drive the real window, a real MCP session and the real setup program.

With the window open, WebView2 brings the total to about 170 MB of reserved memory, 80 of them
actually in use in RAM.

[`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) describes the layout, [`docs/DESIGN.md`](docs/DESIGN.md) the look and motion, [`docs/DECISIONS.md`](docs/DECISIONS.md) the choices behind both, and [`ROADMAP.md`](ROADMAP.md) what comes next.

## Build from source

You need Rust 1.100 or newer, the MSVC build tools with the Windows SDK, and Node.js 24 or newer.

```powershell
npm ci --prefix ui
.\scripts\build.ps1
.\target\release\caliper.exe
```

The scripts keep downloads and temporary files in `.cache` inside the project.

To make the setup program, the portable zip and `SHA256SUMS.txt` in `target\dist\release`, with
[Inno Setup](https://jrsoftware.org/isinfo.php) 6.6 or later:

```powershell
powershell -ExecutionPolicy Bypass -File installer\package.ps1
```

For the Android app, with a JDK 17 or newer: the first script gets the Android SDK and NDK (1 GB) and
accepts their licence, the second one builds the app and signs it with a key of yours.

```powershell
.\scripts\android-tools.ps1
.\scripts\android-release.ps1
```

Run the tests with `cargo test --workspace`. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Security

Please report vulnerabilities privately; see [SECURITY.md](SECURITY.md).

## License and credits

Caliper is free software under the [GNU General Public License, version 3](LICENSE) (GPL-3.0-only),
with no warranty. Copyright © 2026 SanX4. Your tasks are yours.

Its features, colours and many of its rules follow
[Super Productivity](https://github.com/super-productivity/super-productivity) by Johannes Millan and
its contributors, which is MIT-licensed. Caliper is a new program in Rust and Svelte: parts of its
logic, such as reading typed tasks and repeats, were rewritten from the original's source. If you need
an iPhone app, sync between computers or connections to other services, use the original: it has them.

It stands on [Tauri](https://github.com/tauri-apps/tauri), [Svelte](https://github.com/sveltejs/svelte),
[SQLite](https://sqlite.org), [Vazirmatn](https://github.com/rastikerdar/vazirmatn) and
[Material Symbols](https://github.com/google/material-design-icons). See
[ATTRIBUTION.md](ATTRIBUTION.md). The full licences of everything built in are in
[`THIRD-PARTY-LICENSES.txt`](THIRD-PARTY-LICENSES.txt), which comes with each download.

<sub>Caliper is an independent project, not affiliated with or endorsed by Super Productivity, Anthropic,
Anysphere, OpenAI or Microsoft. Claude, Cursor, Codex, Windows and other product names belong to their
owners and are used only to say what Caliper works with.</sub>

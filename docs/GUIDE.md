# Caliper guide

## Write a task

Press **N**, or the shortcut for all of Windows that you can set in **Settings**. One line can hold
everything:

| Write | Means | Examples |
|---|---|---|
| `@` | When to do it | `@tomorrow` `@fri 3pm` `@in 3 days` `@next week` |
| `@every` | Repeat it | `@every day 9:15` `@every monday and friday` |
| `!` | The deadline | `!friday` |
| `#` | A tag; a new one is made | `#calls` |
| `+` | A project you have | `+website` |
| `30m`, `1.5h` | The estimate | `Read the contract 50m` |
| `p1` to `p3` | Priority, from high to low | `Pay rent p1` |

What Caliper understood is marked in colour while you type. In Persian the same signs work with
Persian words, digits and Jalali months.

A click on a task opens its details: notes in Markdown, subtasks, links and files, a repeat rule and a
reminder.

## Plan

- **Today** shows what is due and what is overdue. **Finish the day** moves what is
  left to other days, asks how the day went and archives what is done.
- **Upcoming** lists the coming days. **Planner** puts them side by side, with the sum of the
  estimates: drag tasks between them.
- **Calendar** shows a day, a week or a month. Drag a block to another hour, pull its lower edge to
  change the estimate, or click an empty hour to write a task there.
- **Boards** collect tasks by tag, project and state. Dragging a card into a column gives it that
  column's tags.
- **Inbox** holds tasks without a project.

## Track time

**T** starts and stops the timer on the selected task. Only one runs at a time. **Focus** adds
sessions:

- **Pomodoro:** rounds of work with a break after each.
- **Flowtime:** work as long as it flows, then rest a fifth of that time.
- **Countdown:** one stretch of a length you choose.

If you were away while the timer ran, Caliper asks what to do with that time. **History** adds up the
hours by day and project, and its worklog can be corrected and saved as a CSV file.

## Habits

A habit counts, or takes time, towards a goal for the day. It can be for some weekdays only, or one to
stay under, such as three coffees. The month and the days in a row are shown beside it.

![Habits with the last seven days, some reached and some not](images/habits.png)

## Connect an AI

Open **Connect an AI** and press **Connect** beside your app: Claude Desktop, Claude Code, Cursor or
Codex. Restart that app. Then just ask:

- “What is overdue?”
- “Add a task to call Sam tomorrow at 10, 30 minutes, and tag it calls.”
- “Move everything I did not finish today to Monday.”
- “How much time did I spend on the website this week?”
- “Undo that.”

Caliper starts by itself when it is closed. Each change shows a message with **Undo**.

Another app that speaks MCP can be set up by hand, with this command:

```json
{
  "mcpServers": {
    "caliper": {
      "command": "C:\\path\\to\\caliper-cli.exe",
      "args": ["mcp"]
    }
  }
}
```

**Set up by hand** on the same page shows it with the right path. What an AI reads goes to its
provider, so connect only ones you trust with your list.

## Command line

`caliper-cli.exe` is beside `caliper.exe`.

```powershell
caliper-cli add "Call Sam @tomorrow 10:00 #calls 30m"
caliper-cli today
caliper-cli search invoice
caliper-cli undo
caliper-cli tools          # everything AI apps can do, with the parameters
caliper-cli call get_report
```

`caliper-cli help` lists all commands.

## Shortcuts

| Key | Does |
|---|---|
| **N** | New task |
| **Ctrl+K** | Search and commands |
| **Ctrl+B** | Show or hide the sidebar |
| **Space** | Complete the task |
| **Enter** | Open its details |
| **T** | Start or stop the timer |
| **Alt+↑**, **Alt+↓** | Move the task |
| **Del** | Delete it |
| **Ctrl+Z** | Undo |
| **Ctrl+Y** | Redo |

Two more for all of Windows, to show Caliper and to write a task, can be set in **Settings**.

## Connect a phone

With Caliper for Android, the phone and the computer have the same tasks, straight from one to the
other and encrypted.

1. On the computer, open **Settings > Phone** and press **Show the code**. If Windows asks, allow
   Caliper in private networks.
2. Point the camera of the phone at the code and open the link, or type the code in Caliper on the
   phone under **More > My computer**. Press **Connect**.
3. Say yes on the computer. Both make a backup, and then the two lists become one.

Both have to be in the same Wi-Fi or in Tailscale, and Caliper has to run on the computer. With the
app open, changes go over at once. With it closed, about once an hour, which can be switched off.
When both changed the same task, the newest value of each field stays.

What an AI does on the computer shows on the phone too. **My computer > What the AI did** lists it all
with **Undo**. **Disconnect**, on either side, ends it and leaves the tasks on both.

## On an Android phone

Caliper for Android has the same screens. What is different:

- **Install:** open the `.apk` file on the phone and allow the app you opened it with to install apps.
  It needs Android 10 or newer on a 64-bit ARM phone. A new version goes over the old one and keeps
  the tasks.
- **Getting around:** the bar at the bottom has Today, the calendar, habits and **+** for a new task.
  Everything else is under **More**.
- **A task:** push it to one side to complete it, to the other to give it another day. Rest a finger
  on it for its menu, or move it while you hold it.
- **Reminders** ring with the app closed and after a restart, once the phone has been unlocked. They
  can be put off or completed in the notification.
- **The timer** is a notification with a clock. After two hours it asks whether you are still at it.
- **The widget** is small: the task whose time runs with its clock, or the next one. A touch opens
  the app.
- **Two tiles** for the quick settings: one adds a task, the other starts and stops the timer.
- **Share** a text or a link from any app to Caliper to make a task of it.
- **The phone's assistant** can add a task, with a day, a time and how long it takes, on Android 16 or
  newer. It can do nothing else and cannot read your tasks. What it adds shows its name and can be
  undone. So far Google lets Gemini do this only with apps in its preview, and Caliper is
  [not among them yet](LIMITATIONS.md).
- Other AI apps work with Caliper on the computer, and what they do arrives with everything else.

If reminders come late, take Caliper out of the apps that the phone puts to sleep: on Samsung under
**Settings > Battery > Background usage limits**.

## Backups and import

**Settings > Data and backups** makes a backup, restores one and opens their folder. A backup is made
by itself on each day you change something.

**Bring in a file** reads a JSON backup of Super Productivity. It comes in as one change that can be
undone. Not brought in: links to issues, attachments that are commands, sections outside projects,
some filters of boards, and focus sessions.

## Updates

Once a day Caliper looks on GitHub for a new version, gets it and checks its signature. Then
**Update to ...** shows above **Search** in the sidebar, or on the phone behind **More**.

- **On Windows** a click restarts Caliper with the new version, and the timer goes on with the same
  task. If you do nothing, it goes in place the next time Windows starts Caliper.
- **On Android** a tap hands it to Android, which asks you the first time and closes Caliper for it.
- **Settings > Updates** has a button to look now, and a switch to stop looking every day.

This works for the setup, the portable copy and the app for Android, not for a copy built from the
source.

## Closing, updating, removing

- Closing the window leaves Caliper next to the clock, for reminders and the timer. Right-click its
  icon there to quit.
- To update by hand, run the new setup. The folder used before is filled in, and Caliper is closed for you. A
  portable copy is updated by quitting it and unzipping the new version over its folder.
- Remove Caliper in **Windows Settings > Apps > Installed apps**. It asks whether to keep your tasks.

## Setup without questions

```powershell
.\Caliper-0.4.0-windows-x64-setup.exe /VERYSILENT /DIR="D:\Apps\Caliper"
& "D:\Apps\Caliper\unins000.exe" /VERYSILENT                # keeps your tasks
& "D:\Apps\Caliper\unins000.exe" /VERYSILENT /DELETEDATA    # deletes them and all backups
```

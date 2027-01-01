# What Caliper cannot do yet

- Windows and Android only. A computer can have the same tasks as phones, but not as another
  computer.
- No connections to GitHub, Jira, CalDAV or other services, and no plugins.
- Only AI apps that run on this computer can connect, and only those that speak MCP or can run a
  command. The web versions of ChatGPT and Claude cannot.
- Android asks before the first update of Caliper from inside the app. From Android 12 on, later ones
  can go in place without a question, while the app is closed.
- With the window open, WebView2 reserves about 170 MB of memory, most of it for the graphics card. A
  low-memory mode in the settings lowers that to about 100 MB, with slower drawing.
- A crash can lose up to a minute of running time.
- Tasks inside a board's panel cannot be ordered by hand.
- Notes show headings, lists, boxes, quotes, code, links, bold, italic and struck-out text. Tables and
  pictures stay as typed.
- The colours and the size of the small window with the task at hand are fixed.
- "Start with Windows", notifications and connected AI apps remember where the program is. After
  moving a portable folder, set them again.
- Phone and computer meet only while the computer is on with Caliper running, and both are in the same
  network or in Tailscale. Some VPNs on the phone hide the network at home.
- With the app closed, the phone looks for the computer about once an hour, when Android lets it. A
  reminder made on the computer rings on the phone only after that.
- A timer that runs on the computer shows in the phone's app, but not in its notifications: nobody
  would tell the phone when it has stopped.
- With the app open, the phone's web view and its pictures take 220 to 250 MB of memory; an empty page
  takes as much. Half a minute after it is left, the app ends and takes none.
- "Hey Google" does not add tasks to Caliper yet. The app offers it to the phone as an
  [app function](https://developer.android.com/ai/appfunctions), and that works, but Gemini calls the
  functions of apps only within a preview that Google admits apps to, and only for apps from its Play
  Store.
- Other AI apps on the phone cannot reach Caliper, and there is no command line there. The app cannot
  notice that you are away from your work.
- After a restart of the phone, reminders ring once it has been unlocked for the first time.
- Files attached on the computer open only there.
- Undo takes back steps of an AI from either device, but other steps only where they were made.
- An import from Super Productivity leaves out links to issues, attachments that are commands,
  sections outside projects, some filters of boards and focus sessions. Caliper says so when it
  happens. The import was tested with a file written after the original's format, not with one from
  its export.

## Not tried yet

- Windows 10, a computer with 60 pictures a second or a slow processor, and use by touch.
- A screen reader. On Android every button has a name for one, and texts stay whole at 130 % size.
- Phones other than a Galaxy S24+ with Android 17. Some makers end apps in the background, which can
  hold reminders back.
- Scanning the QR code with the camera of a phone. The rest of the connecting has been tried on one; the
  code can also be typed.
- Updating the Android app from inside the app, on a real phone. If it does not work, install the new
  version by hand as before. On Windows it has been tried, with releases of our own.
- Waking from sleep with a reminder due, and a clock that is changed while Caliper runs.
- Every AI app: Claude Code has been used for real. Claude Desktop, Cursor and Codex were checked
  only as far as their settings file.

# Security policy

## Reporting a vulnerability

Please do not open a public issue. Use GitHub's private reporting instead:
[Report a vulnerability](https://github.com/SanX4/Caliper/security/advisories/new).

Say what an attacker can do, how to reproduce it and which version you tried. This is a small
project, so there is no promised response time.

## Supported versions

Only the latest release gets fixes.

## Good to know

- Caliper opens a network port only while a phone is connected or a code for one is shown. Everything
  on it is encrypted and only phones that you said yes to get in. A connected phone can read and
  change all tasks, as you can. Take a lost one off under **Settings > Phone**.
- `caliper-cli.exe` reaches the app through a named pipe that only your Windows user can open. Any
  program running as you can use it, as it can read your files.
- A connected AI can read, add, change and delete everything in Caliper except the backups, and what
  it reads goes to that AI's provider. Every change can be undone. It cannot empty the trash, and it
  cannot list, restore or delete backups.
- The assistant of an Android phone can add tasks and nothing else: it cannot read, change or delete
  one. Android decides which assistants may.
- Text in a task may have been written by somebody else, or by an AI. Caliper tells AI apps to treat
  titles and notes as data, but whether they do is up to them.
- A click on an attached file opens it only if it is a plain document, picture, sound or video. All
  other kinds are shown in their folder, because an AI may have attached them.
- Your data is not encrypted. It is a SQLite file in your user profile, or in the portable folder.
  On Android it is where no other app can read it, and Android does not copy it to the cloud.
- Caliper itself goes online only to talk to a phone of yours and to look for a new version on GitHub,
  once a day unless you switch that off. On Windows it takes one only with the signature of the key
  that also signs the Android app; Android checks that by itself. Its window is drawn by Microsoft Edge WebView2, a part of
  Windows with its own updates.
- The programs for Windows are not code-signed. Check downloads against `SHA256SUMS.txt` from the release.

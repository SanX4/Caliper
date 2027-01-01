# Caliper decisions

Short records of choices that shape the program. A changed decision gets a new entry that replaces
the old one.

## 1. Rust and Tauri, with all rules in Rust
The window only shows things. With it closed, the timer, reminders and AI apps work on, in one
process with about 6 MB of memory.

## 2. Svelte with hand-written CSS
The interface is small, and looks like itself and not like a kit of parts.

## 3. The web view is destroyed when the window is closed
It is by far the largest part in memory. Opening the window again within a minute is instant, and
later takes a moment.

## 4. An AI may do anything that can be undone
Asking before each change would make an AI useless as a helper. Instead every change is shown,
listed with the name of the AI, and can be taken back. What cannot be undone, such as emptying the
trash, is for people only.

## 5. MCP over a named pipe, with no port
Only programs of the same Windows user can reach the app. A local web server would be open to every
program, and to pages in a browser.

## 6. Features and colours follow Super Productivity
Its way of working is proven, and people who know it can start at once. The code is new. Typed tasks
and repeats must give the same answers as the original, and tests compare them.

## 7. Two calendars, one kind of date
Dates are stored as Gregorian. Whether a task that repeats monthly follows Gregorian or Jalali months
is the person's choice.

## 8. Installed for one person
Tasks belong to a person, and no step of the setup needs administrator rights.

## 9. GPL-3.0-only
Whoever passes on a changed Caliper passes on its source too.

## 10. The default drawing engine of WebView2 is switched off
Without Graphite, and with the network service inside the browser's process, the window takes about
30 MB less. Scrolling is as fast.

## 11. The Android app is the same core and the same screens in a thin shell
Two sets of rules or screens would drift apart. The shell holds only what needs Android.

## 12. On a phone nothing stays running
No service and no regular waking: one exact alarm for whatever comes next, and Android's own clock
for running time. That is what keeps the battery out of it.

## 13. Phone and computer talk to each other, with no server
Tasks stay with their owner, and nothing has to be paid for or kept running. The price is that both
have to be in reach of each other.

## 14. The phone's assistant can only add
What an assistant hears and reads goes to its maker. So it gets one function, to add a task, and none
that reads the list. Android lets only assistants it trusts call it.

## 15. The computer opens a port only for those who connect a phone
This changes decision 5 for them alone, and only while a phone is connected or invited. Who has no
key gets no answer but a closed door: every message is encrypted with Noise, a key comes into the
list only through a code of five minutes and a yes on the computer, and AI apps still cannot get in
this way.

## 16. The newest value of each field stays
Comparing whole tasks would lose a new title to a new date. Time that was worked is added up instead,
as both have worked it. A repeating task has the same id on both, so a day has it once.

## 17. Caliper looks for new versions of itself
Those who never look at GitHub would stay with old faults. It is on from the start and has a switch,
because it is the one thing the app goes online for by itself. It asks for a file of the latest
release and sends nothing but its own version. A signature is needed as well as the sums, so that who
gets into the GitHub account still cannot put a program on everybody's computer.

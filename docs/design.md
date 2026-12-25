# Design rules

What I decided so far about how GuiOS looks, behaves and is built. Follow this for everything new, and add new decisions here. The [README](../README.md) says what GuiOS is and what the hard limit is; [app.md](app.md) says how the code works.

## Events

- Everything that happens is an activity (`activity.rs`), also what the user does. It is only kept in memory, never in a file.
- Each one has two texts:
  - **short**, for the sidebar: at most 19 letters, says what happened and no details. "NTP update"
  - **long**, for the app "Logs": who it was, a colon, and one sentence with all details, such as addresses, sizes and differences. "NTP: got the latest time from 192.0.2.1, delta is -0.4 ms"
- Each one has a topic (System, Linux, Network, Files, Web, UX), so that "Logs" can filter it. A new topic goes into `Topic::ALL`.
- What the user does, or sees at once, is flagged as visible: moving, resizing or closing a window, saving a file. The sidebar only shows the rest, which would go unnoticed otherwise.
- Problems are orange, and the long text says the reason.
- Messages of the Linux kernel are never shown as they are. Only those on the list in `platform/known.rs` become activities, in simple words; the command `dmesg` has all of them.
- What GuiOS does regularly is a task of the scheduler, never a timer somewhere else, and each run is an activity.

## Windows and apps

- The bars and effects are drawn with the canvas's own primitives. Windows, menus and widgets come from `egui`; the canvas draws its triangles, with the graphics card or the CPU.
- Everything the user works with is an app in a window. There are no tabs; the top bar has a numbered entry for each window, also for minimized ones.
- Every app with an interface has to be in the application menu. The menu shows the list `apps::ALL`, so an app that is missing there cannot be opened. "Exit" stays the last item, below a line.
- Every app has a name and an icon.
- Windows can be minimized, maximized and closed. A maximized one has no frame and fills everything between the bars. Back in its window, it is where it was before.
- Windows stay where they are when the scale changes.
- Windows are dark, except for those to read and write longer texts, such as the editor: these are light grey with dark letters (`ui::paper`), never black or white.
- An app that works with files looks like the simple ones of GNOME: a bar at the top with "Open" and the last files on the left, "Save" and a menu with everything else on the right, and a line at the bottom that says whether it is saved.
- Questions and names are asked for in a line below the bar, not in another window.
- Nothing is lost without asking: neither text that is not saved, nor files, because there is no undo.

## Screen

- The top bar, the status bar and the sidebar are always on top of the windows. The sidebar has the full height, and the bars end at its edge.
- The sidebar and the status bar can be switched off, and the rest then uses the space.
- Texts in the bars are as short as possible: "171MB" and not "memory in use: 171 MB". The status bar has the speed and the memory on the left, the time in the middle, and the version of Linux and the size of the screen on the right.
- The sidebar has a label with an icon and the value on top of each graph. Graphs move from the left to the right.
- Times are in UTC, with 24 hours: "15:04:05". There are no time zones.
- Icons come from Lucide only, through the list in `icons.rs`.
- Blue is for what is active or new, orange for problems.
- Effects may be playful, but must have a purpose: the wheel shows what is new by turning.

## Keys

- Like in i3: Alt or Super with a number or the left and right arrow keys switches windows. Tab completes commands.
- Print saves a picture of the whole screen in `/data/screenshots`, also while typing or with a menu open. The time is its name, and none is ever replaced.

## Terminal

- Each setting can be changed in both places, with `config <name> <value>` and in the config window. `config` alone lists them.
- There are no users, so nothing shows any.
- Commands never replace or remove something silently.

## Scale and speed

- Positions and sizes are always in interface pixels and work with every scale from 1 to 4, also 1.25 and so on.
- 60 frames per second in 4K, always. Nothing may block the interface: what has to wait works in the background.
- Everything also has to work without a graphics card, only slower. The browser is the exception.

## Code

- Files must not grow too large: beyond about 400 lines, split them by topic, or move the tests to a `tests.rs` next to it.
- Things of the same kind that share an interface, such as commands, apps or tasks, get a folder of their own with one file for each; `mod.rs` holds the interface and the list of all.
- Code that is not needed any more is removed, not kept for later. The same goes for settings and commands that something else replaced.
- Only IPv4 for now.
- A comment says what the code cannot: a constraint that breaks something, or the contract of a module or trait. What a good name says needs none.
- Each test proves one behavior, and its name says which. A failing or flaky test is fixed at its cause, never by a longer timeout.
- Everything is ASCII, with `-` as the only dash.
- The docs and comments say "I", never "we": GuiOS is the project of one person. Better still is to name the part that does something.

## Scripts

- All of them are in `tools/`, whatever they work on. The `justfile` only calls them.
- An empty line follows the first one, `#!/usr/bin/env bash`.
- They read like a list of steps for a human: a comment that says what comes, then one simple command, then an empty line.
- What has to be true comes first, as one check after the other. Each one stops with a sentence that says what is wrong and what to do:

```bash
# check if the C compiler is available
command -v cc >/dev/null || stop "cc is missing, install: gcc"
```

- No clever Bash: no arrays, no nested functions, no commands that need a second look. If it gets complicated, make two scripts of it, or use Python.

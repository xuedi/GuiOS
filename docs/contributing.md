# Contributing

> GuiOS is source code that everybody builds for themselves. There are no releases, no versions and
> no images to download: `main` is what there is.

## Before the first commit

```bash
just dependencies   # what is missing on this computer
just hooks          # git runs the unit tests before each commit from now on
just test           # the same by hand
```

`just fix` formats the code and applies what clippy can fix. After a change of what is visible, look
at it with `just run`; the Print key saves a picture, which `just mount` makes available.

GitHub runs the unit tests again and builds the image from nothing, also once a week, because Alpine
Linux deletes old packages.

Read [design.md](design.md) before adding something new: the interface, texts and code follow it.
A new decision of that kind goes in there. [technology.md](technology.md) says what a library has to
be content with, and gets a line for each new one.

## A commit message is one line that starts with its kind

`feature: added an image viewer` - lowercase, past tense, no details.

| Kind | For |
|---|---|
| `feature:` | something new for the user |
| `bug:` | a defect fixed |
| `security:` | hardening, a closed hole |
| `perf:` | speed |
| `ui:` | look, layout, texts |
| `deps:` | other versions of what GuiOS uses |
| `ops:` | build, emulator, tools |
| `refactor:` | the same behavior in other code |
| `test:` | only tests |
| `docs:` | only documentation |

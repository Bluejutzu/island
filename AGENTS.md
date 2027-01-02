# For agents working on Island

A dynamic island for Windows, written in Rust. It draws itself with Direct2D in layered
windows; there's no UI framework and no web view. [README.md](README.md) says what it does and
lists every setting. This file says how to work on it.

To see what's under way, look at the open pull requests, which may build on each other, and at
`## Next` in [CHANGELOG.md](CHANGELOG.md), which holds what isn't released yet.

## Where things are

`src/*.rs` is everything that doesn't need Windows: what to show when, where it sits, what a
click lands on. It's tested on any system. `src/win` is Windows itself. Put logic in the first
and keep the second thin. Each file starts with a line saying what it's for.

Both have the same folders, so what belongs together is easy to find. A new file goes into the one it's
about, and into the `mod.rs` there:

| Folder | What's in it |
| --- | --- |
| `shape` | How the island looks and moves, and where things sit. In `src/win` that's `draw` |
| `music` | Songs, their words, what's known about them, and sound |
| `connect` | Apps and sites someone can connect, such as GitHub and Google |
| `chats` | Claude Code, Codex and Copilot |
| `day` | The calendar, reminders, timers, the weather and maps |
| `desk` | The shelf, notes, what was copied, downloads and the quick bar |
| `pc` | Other apps, calls, devices and notifications |
| `setup` | Settings, shortcuts, profiles, privacy and the tour |
| `program` | Backups, updates, the log and the `island` command |

| For | Look at |
| --- | --- |
| Which shape the island has right now | `src/shape/brain.rs`, `src/shape/stage.rs` |
| Where everything sits, and what a click hits | `src/shape/places.rs`, `src/shape/large.rs` for the big player |
| Settings: their names, limits and the file | `src/setup/settings.rs` |
| The settings window: pages, rows, search | `src/setup/panel.rs`, drawn by `src/win/draw/panel.rs` |
| Shortcuts | `src/setup/keys.rs` |
| What it saves, and how that's encrypted | `src/win/program/store.rs`, `src/win/program/lock.rs` |

| The main loop, and what a click does | `src/win/app.rs`, `src/win/app/` |
| Everything drawn on the island | `src/win/draw/ink.rs`, `src/win/draw/canvas.rs` |
| The privacy page | `src/setup/privacy.rs`, which `PRIVACY.md` is made from |
| The cloud for backups | `cloud`, and `src/win/program/cloud.rs` on this side |
| The `island` command | `src/bin/island-command.rs`, `src/program/talk.rs`, `src/win/program/pipe.rs` |

## Building and testing

On Windows, with Rust installed:

```
cargo run --release
cargo build --profile checks
cargo test --lib
cargo test --profile checks
cargo clippy --profile checks --all-targets -- -D warnings
cargo fmt --check
```

Everything that isn't made by the *Release* workflow or `tools/package.ps1` is a dev build: it
says *dev* instead of a version, and has a badge in the settings. `tools/dev.ps1` builds one and
puts it in place of the island that's installed, where the next release can be installed over it.
It quits the island and starts it again, so ask first.

`checks` is nearly a release and builds in a fraction of the time, so use it while trying things.
`cargo test --lib` is the quick one and runs on any system. The rest needs Windows, or the
target `x86_64-pc-windows-gnu` with Wine. Wine has no icon font, so icons are boxes there.

### Look at what you draw

Every view can be drawn into `pictures/` as a BMP without starting the island. In PowerShell:

```
$env:PICS = "big-"
cargo test --profile checks --bin island canvas::tests::pictures -- --ignored
cargo test --profile checks --bin island panel_pictures -- --ignored
```

`PICS` draws only the views of the island with that in their name; without it, it's all of them.
The second test draws the menu and the settings. New views go into the lists in
`src/win/draw/canvas.rs` and `src/win/draw/panel.rs`. Always look at the pictures after changing a layout,
also those of a narrow window.

### On a real desktop

`tools/smoke.ps1` starts the island, clicks through it, and takes pictures. It moves the real
pointer, presses keys and changes the clipboard, so ask before running it on someone's PC, and
quit their island first. GitHub runs it for every pull request, in the parts `first`, `music`,
`settings`, `keys`, `chats`, `more` and `crash`, and keeps what it saw as `pictures-<part>`.

In the settings it clicks things by the name of their `Part` in `src/setup/panel.rs`, such as
`Click-Setting "Toggle(Song)"` or `Click-Setting "Pick(Paused, 2)"`, on the page that `Open-Page` opened.
`examples/places.rs` works out where that is, so a new row moves nothing away from it. What's picked
is counted from 0, so a new choice in the middle of a list still changes the number. On the island
itself it clicks on fixed positions.

What it prints comes from `tools/checks.ps1`, which the checks for the installer and the Store
use too. It reads the names of all checks from the script, so a new `Check "it does this" $ok $saw`
is counted by itself. `$saw` is what was there instead, so make it say enough to find out why it
failed. Failures and the slowest checks are in the summary of the run on GitHub.

## Adding a setting

Everything new can be changed by the user, or switched off. A setting needs all of these, and
tests catch most of what's missing:

1. A field, its default, and reading and writing it in `src/setup/settings.rs`.
2. A row in `src/setup/panel.rs`, on the page where someone would look for it. Its name is unique
   across the whole window. Give it other words to be found by, and say why if it does nothing
   right now. Words that mean the same go into `src/setup/alike.txt`.
3. If it's about looks, its name in `LOOKS` in `src/setup/profiles.rs`.
4. Its line in the table of the README.
5. A preview: changing it shows the part of the island it changes.
6. If it's about someone, such as a place or an app, its name in `PERSONAL` in `src/setup/settings.rs`,
   so it's encrypted. Anything else personal goes through `Store::keep`, never into a plain file.

If it reads, keeps or sends anything new, say so in `src/setup/privacy.rs`, then write the page again
with `UPDATE` set to 1: `cargo test --lib the_page_says_the_same`.

### What others made

Everything others made is on https://islandapp.dev/legal/credits, with its licence and a link: a
library, icon, font, picture or list, or a site the island asks. So when you add, swap or remove one:

1. A library: run `python tools/notices.py`. The page takes it from `THIRD-PARTY.txt` by itself,
   but say what it's for in `libraries()` in `site/legal/credits.ts`.
2. Anything else: add it to its list in `site/legal/credits.ts`. If it ships with the island, say it
   in `assets/notices.txt` too and run `python tools/notices.py`.
3. Run `bun run build` in `site`. It stops at a licence it doesn't know, or a source in the notices
   that isn't on the page.

The privacy, licence and credits pages are made from `PRIVACY.md`, `LICENSE` and `THIRD-PARTY.txt`
when the site is built, so never copy their text into `site`.

## How it should feel

- Controls say what they do and fit what they change: a dropdown for a choice, a counter for a
  number, a switch for on and off. No rows of tabs. What's risky, such as deleting, is red.
- Pages have room, and things are where a person would look for them. Nothing flies in or
  redraws on every click.
- Things move with springs, and can be interrupted halfway. Nothing jumps.
- Sounds are Windows' own, and quiet. None of our own making.
- No guesses shown as facts: no made-up timing for lyrics, no estimated numbers.
- Everything stays on the PC unless a feature needs the internet. Then only what's needed is
  sent, over HTTPS, and the privacy page says so.
- The icon stays as it is.
- Words are short and plain, for people rather than programmers, also in comments, commits and
  the changelog. No em dashes in texts of the app. It's in English only.

## Branches, pull requests and releases

- One branch and one pull request per topic, squashed into one commit on `main`. Never push to
  `main` directly. Several related ideas in one pull request are welcome.
- Open pull requests as you like, but merge and release only when the owner says so.
- If someone using the island would notice a change, it gets a line under `## Next` in
  `CHANGELOG.md`, below `### New`, `### Improved` or `### Fixed`, in that order. Fixed is only what
  was wrong in a version that's out. A release and https://islandapp.dev/changelog take their text
  from there, so write it for them: what they can do now, not what changed in the code.
- *Next* starts with a sentence on what the version is about. A picture goes below its line, from
  `docs` with a copy in `site/public/pictures`, and `tools/pictures.py` makes them.
- When a check fails, find out why. Don't skip or weaken it. If nothing in the change explains
  it, run that part again once.
- Changes only to `README.md`, `CHANGELOG.md` or `docs/` don't run the checks.
- When pull requests build on each other, merge the lowest first, then move the next one onto
  `main` without the commits that were squashed.
- Releases are the *Release* workflow, run on `main` with `patch`, `minor` or `major`. It raises
  the version, tags it and pushes to `main` itself, so merge nothing meanwhile. Never raise the
  version by hand. It stays at 0.x until the owner says it's time for 1.0.

## Never in here

The repository is public. Keep out keys, tokens, names, addresses and home towns, also in
examples, tests and pictures. Signing keys live only in the repository's secrets and with the
owner; `/island-keys` is ignored for that reason. The Spotify client ID in the code is no
secret. A client secret would be, and isn't needed.

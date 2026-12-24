# Island

A dynamic island for Windows.

It waits as a thin lip on the top edge of the screen, swells as the pointer gets
close, opens when you click it and closes when you leave.

- **Music** from any app that shows up in Windows' own media controls: cover,
  title, progress, previous, pause and next. Middle-click pauses at any size.
- **Volume**: scroll on the island. It also shows when something else changes it.
- **Timers**: right-click the island and pick one. Click it for a minute more or
  to stop it.
- **Battery**: a short note when you plug in or out, and at 20 and 10 percent.

## Settings

Right-click the island, or the peach icon near the clock, to start a timer, switch
between growing from the edge and floating, keep the island small while music
plays, pick a screen, hide it for an hour, start it with Windows, or quit.

*Open settings file* has the rest. Saving the file applies it straight away.

| Name     | What it does                                           | Default      |
| -------- | ------------------------------------------------------ | ------------ |
| `bounce` | How far it overshoots, from 0 to 0.6                   | 0.30         |
| `length` | Seconds a movement takes, from 0.1 to 3                | 0.42         |
| `song`   | `show`, or `hide` to keep it small while music plays   | show         |
| `timers` | The minutes to choose from in the menu                 | 1, 5, 10, 25 |

It hides while a full-screen game, film or presentation is in front, and doesn't
animate if animation effects are turned off in Windows.

## Building

On Windows, with [Rust](https://rustup.rs) installed:

```
cargo run --release
```

`src` holds the parts that don't need Windows (springs, outline, what to show when),
which `cargo test` checks on any system. `src/win` holds the windows, the drawing,
the sound and the media controls.

`tools/smoke.ps1` tries the whole thing on a real desktop, with a pretend music
player from `examples`. GitHub runs it on every push and keeps the pictures.

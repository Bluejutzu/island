# Island

A dynamic island for Windows. This is the first step: an empty island that moves
the way it should. Music, volume, timers and the rest come next.

It waits as a thin lip on the top edge of the screen, swells as the pointer gets
close, opens when you click it and closes when you leave.

## Settings

Right-click the peach icon near the clock to switch between growing from the edge
and floating, pick a screen, hide it for an hour, start it with Windows, or quit.

*Open settings file* has two numbers for the feel. Saving the file applies them
straight away.

| Name     | What it does                           | Default |
| -------- | -------------------------------------- | ------- |
| `bounce` | How far it overshoots, from 0 to 0.6   | 0.30    |
| `length` | Seconds a movement takes, from 0.1 to 3 | 0.42   |

It hides while a full-screen game, film or presentation is in front, and doesn't
animate if animation effects are turned off in Windows.

## Building

On Windows, with [Rust](https://rustup.rs) installed:

```
cargo run --release
```

`src` holds the parts that don't need Windows (springs, outline, when to open),
which `cargo test` checks on any system. `src/win` holds the windows, the drawing
and the tray icon.

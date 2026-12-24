# Island

A dynamic island for Windows.

It waits as a thin lip on the top edge of the screen, swells as the pointer gets
close, opens when you click it and closes when you leave.

The first time it shows you around and lets you choose how it looks. *Show me
around* in the settings does that again.

- **Music** from any app that shows up in Windows' own media controls: cover,
  title, progress, previous, pause, next, shuffle and repeat, with bars that move
  to what you hear, bass on the left. The cover's colours flow behind it, and the
  icon of the app sits on its corner. Click the cover to get to the app,
  or the Genius mark for the song's page there. Middle-click the island to pause at any size.
  Long titles glide by, and you choose which apps count.
- **Shelf**: drop files on the island to hold them, and drag them out wherever you
  need them. New screenshots land there too. It only remembers where files are, and
  never moves or deletes them. Right-click one for more, including converting
  pictures with [bmux](https://github.com/bluejutzu/bmux) if that's installed.
- **Clock**: pick a timer or type one, such as `tea 5` or `90s`, or start a
  stopwatch. While music plays it splits off into a second island.
- **Controls**: volume, brightness, a volume for each app that makes sound (click its
  name to mute it), muting the microphone for every app, keeping
  the PC awake, and the batteries of Bluetooth devices.
- **Short notes** when you plug in or out, the battery runs low, a Bluetooth device
  connects, Caps Lock is switched, an app starts using the microphone or camera, or you
  copy a colour or a link. Click a link's note to open it.

Four dots on the bottom edge stand for its pages. Move there and they turn into tabs.

Scroll on the island for the volume, of the PC or only of the app that plays, or on the shelf for more files. A dot on the
lip is amber while an app listens, green while one uses the camera, and grey while
there's something on the shelf.

## Settings

Right-click the island, or the peach icon near the clock, for its menu: timers,
keeping the PC awake, hiding it for an hour, and *Settings*. Those have a window of
their own, where everything applies right away. They're kept in a text file, which
*General* opens. Saving that applies it straight away too.

| Name          | What it does                                             | Default      |
| ------------- | -------------------------------------------------------- | ------------ |
| `look`        | `edge` or `floating`                                     | edge         |
| `bounce`      | How far it overshoots, from 0 to 0.6                     | 0.30         |
| `length`      | Seconds a movement takes, from 0.1 to 3                  | 0.42         |
| `song`        | `show`, or `hide` to keep it small while music plays     | show         |
| `peek`        | `show` a new song for a moment even then, or `hide`      | show         |
| `titles`      | `glide` when they're too long, or `cut`                  | glide        |
| `paused`      | A song you pause can `leave`, `linger` for 8 seconds or `stay` | linger |
| `apps`        | Whose songs show: `all`, `no browsers` or `picked`       | all          |
| `with`, `without` | Apps that always or never count, such as `Spotify.exe` | none       |
| `bars`        | `few`, `normal` or `many`                                | normal       |
| `rise`        | Bars grow from the `middle` or the `bottom`              | middle       |
| `lively`      | How easily they jump, from 0 to 1                        | 0.50         |
| `volume`      | What scrolling changes: `pc`, or `player` for the app that plays | pc   |
| `mixer`       | `show` the volume of each app with the controls, or `hide` | show       |
| `caps`        | `show` when Caps Lock goes on or off, or `hide`          | show         |
| `colours`     | Behind the song: `flow`, `still` or `off`                | flow         |
| `strength`    | Of those colours, from 0 to 1                            | 0.85         |
| `speed`       | How fast they flow, from 0 to 5                          | 1.00         |
| `waves`       | How much their top edge moves, from 0 to 1               | 0.60         |
| `player`      | Around a song: `bars`, `volume`, `progress`, `shuffle`, `genius`, `icon` | all |
| `screenshots` | `keep` new ones on the shelf, or `ignore`                | keep         |
| `copied`      | `show` copied colours and links, or `hide`               | show         |
| `tabs`        | `hover` to have them come out at the bottom edge, or `always` | hover |
| `timers`      | The minutes to choose from                               | 1, 5, 10, 25 |

Genius only hears of a song when you click its mark. The bars listen to what the PC plays, never to the microphone, and only while they
show. Of your keys, it only ever asks whether Caps Lock is on. What you copy is only looked at on your PC, and never when a password manager marks
it as private.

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

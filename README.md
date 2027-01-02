<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/wordmark-dark.png" />
    <source media="(prefers-color-scheme: light)" srcset="docs/wordmark-light.png" />
    <img src="docs/wordmark-dark.png" width="400" alt="Island" />
  </picture>
</p>

<p align="center">A dynamic island for Windows. Your music, timers, files and AI chats, at the top of the screen.</p>

<p align="center">
  <a href="https://github.com/Bluejutzu/island/releases/latest"><strong>Download</strong></a> ·
  <a href="#install">Install</a> ·
  <a href="#what-it-does">What it does</a> ·
  <a href="#screenshots">Screenshots</a> ·
  <a href="#settings">Settings</a> ·
  <a href="#the-island-command">Command</a> ·
  <a href="#building">Building</a>
</p>

<p align="center">
  <a href="https://github.com/Bluejutzu/island/releases/latest"><img src="https://img.shields.io/github/v/release/Bluejutzu/island?label=release&color=ef5b58" alt="Latest release" /></a>
  <a href="https://github.com/Bluejutzu/island/actions/workflows/release.yml"><img src="https://github.com/Bluejutzu/island/actions/workflows/release.yml/badge.svg" alt="Release checks" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licence-MIT-ff9a66" alt="MIT" /></a>
</p>

<p align="center">
  <img src="docs/hero.webp" width="100%" alt="Pages of the island leaning over a sea at sunset: a song, what Claude is doing, a question it asks, the settings and short notes" />
</p>

It waits as a thin lip on the edge of the screen, the top one unless you pick another, swells as the pointer gets close,
opens when you click it and closes when you leave.

## What you get

- **Everything in one place.** Music, timers, files, volume, your scripts, Claude Code and
  Codex. When several things go on at once, a second island splits off, and a swipe
  switches between them.
- **Light.** A program of under 2 MB, drawn by Windows itself, with no browser inside. It
  sleeps while nothing moves.
- **Yours.** The look, the movement, the colours, the buttons, who may use it: nearly
  everything can be changed or turned off, in a window or in a text file.
- **Out of the way.** It makes room for games and films by itself. If it covers your tabs,
  throw it at the edge, and rest the pointer there to get it back.
- **Private.** No account, no ads, no tracking. A history shows you which apps used it
  and what for, and [PRIVACY.md](PRIVACY.md) says what it looks at and what it saves.

## Install

Download **Island-Setup.exe** from the [newest release](https://github.com/bluejutzu/island/releases/latest)
and run it. It installs for you only, so it needs no administrator, and shows up in
*Installed apps* to uninstall it again. Windows doesn't know who made it, so it may warn
about an unknown publisher: click *More info*, then *Run anyway*.

It looks for a new version once a day and tells you. A click gets it, while the island fills
up in green, and a click on the restart button beside it switches over. In
*Settings › Updates* it can also do that by itself, or never look. It only installs what was
signed with the key of this project.

`island.exe` from the same page is the program alone, which runs from anywhere but
doesn't install its updates. To build it yourself, see [Building](#building).

## What it does

The first time it shows you around and lets you choose how it looks. *Show me
around* in the settings does that again.

- **Music** from any app that shows up in Windows' own media controls: cover,
  title, progress, previous, pause, next, shuffle and repeat, with bars that move
  to that app alone, so a call doesn't shake them. Bass is on the left. The cover's colours flow behind it, and the
  icon of the app sits on its corner. Click the cover to get to the app,
  or the Genius mark for the song's page there. Middle-click the island to pause at any size.
  A long title glides by once, or as often as you like, and you choose which apps count.
- **Pages for songs, albums and artists.** Click the bars beside the Genius mark and see how
  often a song was streamed, when it came out, who's on it and what it's about. From there go
  on to its album, the songs on that, or an artist with their most popular songs. The arrow
  takes you back, the cross to the player. Each page links to
  [where it's from](#where-the-numbers-come-from).
- **Lyrics** that light up word by word, line by line, or show one big word at a time. Put
  them on the small island or in the player, under *Settings › Lyrics*. They come
  from [lrclib.net](https://lrclib.net) or [Lastwave Lyrics](https://clashgram.org),
  whichever has more of the song.
  Nothing is guessed: if nobody knows when each word of a song is sung, its lines light up
  as a whole. Adlibs such as (yeah) can wait beside the line until they're called out, and
  rude words can turn into stars. If they come too early or too late, set all of them right, or
  only the song that plays, which the island remembers.
- **The big player**, for when you want to lean back: a large cover on the left, and all of the
  lyrics on the right, which move along with the song. Adlibs have a small line of their own.
  Click a line to start from there, scroll to read ahead, and it stays open while you do
  something else. Its button is at the bottom left of the player.
- **Next up**: the next song on a small island of its own with its cover and colours, always
  or shortly before the end. Joined to the first, the colours of both songs run into each
  other. Click it to go there. It needs [Spotify connected](#the-next-song), or an album you
  play in order.
- **Like songs and fill playlists** without opening Spotify: the heart in the player likes the song, and
  the plus in the big one lists your playlists, where you type a few letters to find one. Both can have
  [shortcuts](#shortcuts), and need [Spotify connected](#the-next-song).
- **Weather**, once you turn it on under *Settings › Weather*: now, by the hour and for the
  next days, with daylight, UV and air quality. Add places by typing a town, name them and drag
  them into order. *Where you are* comes from Windows. The island finds the town on your PC and tells
  [Open-Meteo](https://open-meteo.com) only that, or where you are to about a kilometre if you
  choose *Precise*. It can also show beside the time, and say so before it rains.
- **Your own layout**: cover, title, lyrics, bars and time go where you want them on the
  small island, and the player lets you choose what's in its corner and at the bottom.
- **Shelf**: drop files on the island to hold them, and drag them out wherever you
  need them. New screenshots land there too. It only remembers where files are, and
  never moves or deletes them. Right-click one for a large preview, or to zip it or
  everything there: the new zip lands on the shelf. You can also convert pictures with
  [bmux](https://github.com/bluejutzu/bmux) if that's installed, and nearly anything else
  with [Press](https://press.bluejutzu.dev), in your browser.
- **The big island**: give it a shortcut, and any page opens as large as the big player. While a
  song is on the small island, that is the big player. Both stay until you close them, until you
  click elsewhere, or for as many seconds as you like: pick that for each of them.
- **A quick bar** from anywhere with <kbd>Ctrl</kbd> + <kbd>K</kbd>. Type `12*8`, `5 km in miles`,
  `time in Tokyo` or a colour and see the answer while you type; Enter copies it. It counts days as
  well, as in `days until 1 March` or `today + 6 weeks`, and turns `20 usd in eur`. `tea 5 min`
  starts a timer, `call Sam at 6` reminds you, and `next song` or anything else that can have a
  shortcut runs. It also finds your snippets, notes, copied text and settings by a word in them: a switch
  flips right there, and copied text is copied again. Longer text becomes a note, and <kbd>Ctrl</kbd> + <kbd>Enter</kbd> keeps whatever you
  typed as one. If an app of yours needs these keys, pick others under *Settings › Shortcuts*.
- **Snippets**: type `;mail = sam@example.com` in the quick bar to save a text, and `;mail` to copy it.
  With only `;` you see them all. They're encrypted, and you delete them in the settings.
- **Notes** on the shelf: type a line, and it stays until you tick it off.
- **Voice notes**: click the microphone next to that line, or give it a [shortcut](#shortcuts), and talk
  for up to five minutes. The same again ends it. Its bars show when you spoke: click in them to listen
  from there, at up to twice the speed. It's kept encrypted with your notes until you tick it off.
- **Reminders** are notes with a time: `call Sam at 6`, `trash every Monday at 9` or
  `stretch in 20 minutes`. They come out when it's time, and can wait another 10 minutes.
- **Pick a colour** from anywhere on the screen with a magnifier. Click to copy it as hex, RGB or
  HSL. Scroll to see closer. The last 8 stay on the shelf.
- **Copy text from the screen**: drag a box around it, even in a picture or a video. Windows reads it
  on your PC, in the languages you have there. It may mix up a 0 and an O, so check long numbers.
- **What you copied**: the last 50 texts and pictures, if you turn that on. A click copies one again,
  and you can search them. They're gone once the island quits, except for those you pin, which are
  kept encrypted. What a password manager copies is skipped.
- **Downloads** of your browser: how much is there and how fast, and the last ones on the
  shelf. A browser that's closed stops downloading, so the island can put yours out of sight
  instead, and closes it when the file is there.
- **Your calendar**: your week at a glance, and on the big island a day, a week, a month or a map
  of where you're going. Each event has a page with its notes, guests and place, which opens in Google
  Maps, Apple Maps, Bing Maps or OpenStreetMap. Type `lunch with Sam tomorrow at 1` to add your own. The next meeting
  counts down, with a button to join for Teams, Zoom, Meet and others. Connect Google Calendar to
  change your events right there, or use [the link of any calendar](#your-calendar), or none.
- **Calls** in Discord, Teams, Zoom, your browser or any other app: a small island beside your
  song shows its icon, whether your microphone is on and how long you've been talking. Click the
  microphone to mute yourself, or the rest to go to the call. In Discord that's the same as its
  own mute button. Other apps don't tell what theirs does, so there the island goes by whether
  the app still listens, and mutes the microphone it uses in Windows.
- **Your week in music**: the songs and artists you listened to most, if you turn that on.
  Counted on your PC, and it stays there.
- **Clock**: pick a timer or type one, such as `tea 5` or `90s`, or start a
  stopwatch. While music plays it splits off into a second island. Up to five run at once: the plus
  starts another, or just type it. They go on while the island is closed. `sleep 30`
  pauses the music at the end instead of ringing. *Focus* goes from 25 minutes of work
  to a break of 5 and back, with a longer break every fourth time. `focus 50 10` picks
  other lengths.
- **An overview** opens while nothing is going on, with up to eight cards: the time, the
  weather, your song, a timer, what's going on, the shelf, batteries, your next meeting, notes, week in music, up to three world
  clocks or how busy the PC is. You choose which, how wide each is, and drag them to where you like.
  A click on one goes to its page.
- **How busy your PC is**: the processor with each core, memory, drive, network and the apps that
  need the most, on a page of their own. It looks like Windows or like a terminal (*Settings ›
  Pages*), and the big island shows more of it.
- **Always there**: the time, the day, the weather, a battery, or how busy the processor, memory or
  network is can stay on small islands of their own, to the left and right of the main one.
- **From the keyboard**: <kbd>Win</kbd> + <kbd>Alt</kbd> + <kbd>I</kbd> opens it from
  anywhere, and closes it again. Then <kbd>Tab</kbd> goes to the next page, the arrows go
  from button to button and <kbd>Enter</kbd> presses one. <kbd>Space</kbd> on a file on the
  shelf shows it up close, and the arrows go on to the next. 47 more things can have keys of
  their own, from the next song to a timer: see [shortcuts](#shortcuts).

- **Several things at once**: a song, a timer, Claude, Codex and what runs in your
  terminal. Swipe the island to switch between them: drag it, use two fingers on a
  touchpad, or the wheel with Shift. A second island beside it shows the next one, or
  whoever needs you, or joins the first with the song's colours flowing across (*Settings ›
  Side islands*). The *Going on* page lists them all. A click there goes to the window.
- **Claude Code and Codex** show whose turn it is: working, waiting for you, done or
  stopped by an error. Then a page opens with what you asked, the answer, the time it
  took, the steps, and how many files and lines changed. While they work it shows what
  they do right now. They can also [ask on the island](#claude-code-and-codex).
- **Copilot CLI** has the same page once you connect it. It keeps asking [in the terminal](#copilot-cli),
  and the island tells you when it does.
- **Tasks and questions** from your own scripts: see [the command](#the-island-command).
- **Controls**: volume, brightness, a volume for each app that makes sound (click its
  name to mute it), what sound comes out of, muting the microphone for every app, keeping
  the PC awake, and the batteries of Bluetooth devices.
- **Notifications of your apps**, if you turn that on under *Settings › Notifications*: who
  wrote and what, for a moment, and a click opens the app. You choose which apps may, and whether it
  shows what they say. Windows shows its own as well until you turn its banners off. What you **missed**
  waits next to what's going on, sorted by app: go to its app, be reminded in an hour, or take it off.
- **Outlook, To Do, OBS, Twitch, ntfy, Home Assistant and GitLab**, [if you connect them](#apps-you-connect):
  your calendar and tasks, how long you've been recording or live, who's live of those you follow, messages
  from your own scripts, a card about your home, and who waits for your review.
- **Short notes** when Spotify, GitHub or Claude Code has to be connected again, where a click
  does that, or when you plug in or out, the battery runs low, a Bluetooth device
  connects, Caps Lock is switched, an app starts using the microphone or camera, or you
  copy a colour or a link. Click a link's note to open it.

The dots on the bottom edge stand for its pages. Move there and they turn into tabs. The
dots can go as well, and then the tabs are out of sight until you move there. Leave out the pages
you never use under *Settings › Pages*. If there are still more than fit, they move along.

Scroll on the island for the volume, of the PC or only of the app that plays, or on the shelf for more files. A dot on the
lip is amber while an app listens, green while one uses the camera, and grey while
there's something on the shelf.

## Screenshots

### A song and a timer

<img src="docs/song-and-timer.webp" width="720" alt="A song, with a timer beside it" />

### The big player

<img src="docs/big-player.webp" width="720" alt="A large cover on the left, and all of the lyrics on the right" />

### The overview

<img src="docs/overview.webp" width="720" alt="The time and the weather side by side" />

### Everything about a song

<img src="docs/song-page.webp" width="720" alt="The page of a song: streams, release date, album and artists" />

### And who sings it

<img src="docs/artist-page.webp" width="720" alt="The page of an artist: banner, numbers and popular songs" />

### Everything going on

<img src="docs/going-on.webp" width="720" alt="A song, two chats and a timer in a list" />

### Claude asks first

<img src="docs/question.webp" width="720" alt="Allow, deny, or answer in the terminal" />

### What it's doing

<img src="docs/turn.webp" width="720" alt="Time, steps, files and lines of a chat" />

### The shelf

<img src="docs/shelf.webp" width="720" alt="Five files waiting on the shelf" />

### Timers

<img src="docs/clock.webp" width="720" alt="Type a timer or pick one" />

### The weather

<img src="docs/weather.webp" width="720" alt="Now, the next hours and the next days" />

### Controls

<img src="docs/controls.webp" width="720" alt="Volume, brightness, microphone and batteries" />

### The first start

<img src="docs/first-start.webp" width="720" alt="Connecting apps" />

### Apps

<img src="docs/settings-apps.webp" width="720" alt="The directory of apps in the settings" />

### Colours that follow the song

<img src="docs/settings-colours.webp" width="720" alt="The page for the colours behind a song" />

### Hiding until you need it

<img src="docs/settings-hiding.webp" width="720" alt="The page for hiding the island" />

## Settings

Right-click the island, or its icon near the clock, for its menu: timers,
keeping the PC awake, hiding it for an hour, and *Settings*. Those have a window of
their own, where everything applies right away, with all of its pages at the left. Those about the player show how it
looks at the top, with the song that plays and its lyrics. The button at its top left folds the
names of the pages in. The settings are kept in a text file, which *General* opens.
Saving that applies it straight away too. What's about you in there, such as places,
repositories, apps and profiles, is encrypted in a file of its own. You can still write such a
line into the text file, and the island moves it over. Starting the island a second time opens them as
well.

Changed something by accident? *Undo* comes up at the lower edge after every change, and
Ctrl and Z goes back further, even after *Reset all*.

**Profiles** (*Settings › Profiles*) give the island another look and other rules for hiding while
you play, work or listen to music. Choose one there, or let it go by the app you're in. While
one is in use, whatever you change about the look and hiding is kept in it, and everything
else stays the same for all of them.

**Share how it looks** on the same page: *Copy* gives you a line to send to anyone, who only
has to copy it and click *Paste*. It's in plain words, such as `island-look look=floating;
cover=record #1a2b`, so you see that nothing about you is in it. It also works as a file.

**Apps** is a directory of what works with the island. Type to search it. A card says *Connect* or
*Connected* if an app can be connected, and those you connected come first. The others have a plus
or a tick, for whether they may show something. A click on the card opens the page of that app,
where you connect it, and see what it may do and what it did lately. Claude Code, Codex and Copilot
CLI can also be connected while it shows you around.

You can also start from [the website](https://islandapp.dev/apps): *Connect* on the page of an app opens
the island, which asks you before it connects anything.

**Privacy** says what the island looks at, what it saves and what goes over the internet,
always with HTTPS. The same is in [PRIVACY.md](PRIVACY.md). *Delete all* disconnects Claude Code, Codex and Copilot CLI and removes everything
the island ever saved, except for your own files. Whatever it saves about you is encrypted for
your Windows account, so another account, or someone with a copy of the files, can't read it.

**Backups** are at the end of *General*. *Save* puts your settings, history, notes, events, snippets and
what you pinned into one encrypted file, for another PC or just to be safe. Your **recovery key** opens
it: *Copy* it once and keep it in your password manager, as nobody can open a backup without it. You can also
add a **passkey** from your phone or a security key, which opens the backups you save from then on. It
needs a phone that's up to date. To restore one, copy the key and choose *Open*, or open it and say yes with
your passkey. The island then starts again, with the backup in place of what was there. Files on the shelf
and connected apps aren't in it.

It can also go **to the cloud**, at `cloud.islandapp.dev`, once or every day. There's no account: your recovery key
or passkey finds it on another PC, and nobody else can open it, us included. It takes up to 20 MB, and is
deleted after a year without a new one. If two PCs save with the same key, the second is told before it
replaces what the first one saved. *Delete all* only clears this PC, so choose *Delete from the cloud* first. The code of
the server is in [cloud](cloud).

**History** lists which apps used the island: what they showed or asked, in which folder,
which permission that took, through which programs it came, and what you answered. It
also says who used the microphone and the camera, and for how long. Type to search it. It
holds the last 2000 things, never leaves your PC (encrypted, next to the settings), and
can be cleared there. You can also turn it off, or have older entries deleted after a
week, a month or three. Commands are in it the way they were asked, so one
with a password in it is too.

| Name          | What it does                                             | Default      |
| ------------- | -------------------------------------------------------- | ------------ |
| `look`        | `edge` or `floating`                                     | edge         |
| `bounce`      | How far it overshoots, from 0 to 0.6                     | 0.30         |
| `length`      | Seconds a movement takes, from 0.1 to 3                  | 0.42         |
| `size`        | How large everything on it is, from 0.8 to 1.5           | 1.00         |
| `edge`        | Which edge of the screen it's on: `top`, `bottom`, `left` or `right` | top    |
| `place`       | Where on that edge it is, from 0 (left or top) to 1      | 0.50         |
| `screen`      | The name of the screen it's on, or `pointer` to go along with you | the main one |
| `overview`    | The cards on the first page, in their order: `time`, `weather`, `song`, `timer`, `going`, `shelf`, `batteries`, `calendar`, `notes`, `week`, `clocks`, `pc`, `yours`. With `wide` behind it, a card has a row to itself. Four rows fit | time, weather |
| `clocks`      | The towns on that card with their time zones, such as `Tokyo = Tokyo Standard Time`, with `;` between them | none |
| `opens`       | With the `overview`, or with the `song` if there is one  | song         |
| `left`, `right` | Always beside the island: `time`, `day`, `weather`, `battery`, `processor`, `memory`, `network` or `nothing` | nothing |
| `clock`       | `show` the time while nothing else is going on, or `hide` | hide        |
| `shortcut`    | The keys that open it, such as `Ctrl + Alt + K`, or `off` | Win + Alt + I |
| `song`        | `show`, or `hide` to keep it small while music plays     | show         |
| `peek`        | `show` a new song for a moment even then, or `hide`      | show         |
| `titles`      | Too long ones glide by `once` per song, `repeat` or are `cut` | once    |
| `every`       | Seconds until they `repeat`, from 5 to 300               | 30           |
| `pace`        | How fast they glide, from 4 to 60                        | 14           |
| `paused`      | A song you pause can `leave`, `linger` for 8 seconds or `stay` | linger |
| `apps`        | Whose songs show: `all`, `no browsers` or `picked`       | all          |
| `with`, `without` | Apps that always or never count, such as `Spotify.exe` | none       |
| `bars`        | How many on the small island, from 3 to 8                | 5            |
| `rise`        | Bars grow from the `middle` or the `bottom`              | middle       |
| `lively`      | How easily they jump, from 0 to 1                        | 0.50         |
| `volume`      | What scrolling changes: `pc`, or `player` for the app that plays | pc   |
| `slider`      | The volume of Spotify is that of its own slider, `spotify`, or the one `windows` has for it | spotify |
| `mixer`       | `show` the volume of each app with the controls, or `hide` | show       |
| `outputs`     | `show` what sound can come out of there, to switch, or `hide` | show    |
| `no sound on` | Outputs to leave out, such as `Speakers (USB Audio); LG TV` |           |
| `notifications` | `show` what other apps tell through Windows, or `hide` | hide        |
| `notification words` | `show` what they say, or `hide` to only see who it's from | show |
| `missed`      | `show` a list of the notifications Windows still has next to what's going on, or `hide` | show |
| `no notifications from` | Apps to leave out, such as `Mail; Phone Link`      | none         |
| `connections` | `show` when something has to be connected again, or `hide` | show        |
| `caps`        | `show` when Caps Lock goes on or off, or `hide`          | show         |
| `colours`     | Behind the song: `flow`, `still` or `off`                | flow         |
| `strength`    | Of those colours, from 0 to 1                            | 0.85         |
| `speed`       | How fast they flow, from 0 to 5                          | 1.00         |
| `waves`       | How much their edge moves, from 0 to 1                   | 0.60         |
| `black`       | Where they fade into black: `top` or `bottom`            | top          |
| `player`      | Around a song: `bars`, `volume`, `progress`, `shuffle`, `genius`, `icon`, `stats` or `no stats`, `big` or `no big`, and `like` or `no like` | all |
| `small`       | The small island from left to right: `cover`, `title`, `lyrics`, `bars`, `time`, `left` for the time left, or `nothing` | cover, title, bars |
| `wide`        | How wide that is, from 270 to 600                        | 270          |
| `roomy`       | How much wider it gets while someone sings, up to 200    | 0            |
| `corner`, `foot` | In the player's corner and below its buttons: `bars`, `lyrics` or `nothing` | bars, nothing |
| `side`        | The player's cover on the `left` or the `right`          | left         |
| `times`       | At the end of the player's progress: the `length` of the song, what's `left`, `until` when it plays, or `nothing` | length |
| `cover`       | `rounded`, `round`, or a `record` that turns             | rounded      |
| `names`       | On the small island the `title`, or `both` with who sings it | title    |
| `sung`        | Lyrics light up by `word`, by `line`, or show `one` word at a time | word |
| `adlibs`      | On the small island in their `line`, where the `bars` are, or `hide` | line |
| `calls`       | `hide` leaves them out of the open player                | show         |
| `gives`       | Songs with adlibs have no bars beside their lyrics: `on` or `off` | on  |
| `censor`      | Stars for rude words: `off`, `full`, `partial` (f\*\*\*) or `lean` (f\*\*k) | off |
| `lyrics`      | Where they come from: `lrclib`, `lastwave` or `both`     | both         |
| `early`       | Seconds all of them come earlier, or later below 0, from -2 to 2 | 0.0         |
| `from`        | The colours behind a song are those of its `cover`, or your `accent` | cover |
| `big`         | The big player opens with its `button`, or `always` instead of the small one | button |
| `big closes`  | What closes the big player, and any other page that's big: the `pointer` leaving, a `click` elsewhere, a `timer` or `never` | never, click |
| `big stays`   | Seconds for that timer, from 5 to 600                    | 30, 30       |
| `loud`        | The island's own sounds, from 0 to 1                     | 0.40         |
| `rings`       | When a timer ends: Windows' `alarm`, `chimes` now and then, one `chime` or `silent` | chimes |
| `chimes`      | One for reminders and rounds of focus: `on` or `off`     | on           |
| `pages`       | Behind the page of a song, album or artist, in the colours of its picture: `flow`, `still` or `off` | flow |
| `big lyrics`  | `show` the lyrics there, or `hide` them for the bars     | show         |
| `aside`       | Whether adlibs have lines of their own there: `on` or `off` | on        |
| `letters`     | How large its lyrics are, from 0.7 to 1.4                | 1.00         |
| `next`        | The song after this one, beside the island and in the big player: `hide`, at the `end` or `always` | hide |
| `picked`      | A colour from the screen is copied as `hex`, `rgb` or `hsl` | hex        |
| `soon`        | How many seconds before the end that is, from 5 to 60    | 20           |
| `spotify`     | The Client ID of [your own app at Spotify](#the-next-song), instead of the island’s | none |
| `accent`      | Of switches and marks. The file lists what there is      | peach        |
| `drawn`       | The bars as `bars`, `dots` or a `line`                   | bars         |
| `paint`       | Their colour: like the `song`, `white` or your `accent`  | song         |
| `hears`       | What they move to: the `player` alone, or `everything`   | player       |
| `wheel`       | Scrolling changes the volume, goes to other songs, or does nothing | volume |
| `middle`      | A middle click pauses, goes to the next song, mutes or does nothing | pause |
| `notes`       | Seconds a few words show, from 1.5 to 10                 | 3.5          |
| `smileys`     | Whether they may end with a :) or a :(, `on` or `off`    | on           |
| `focus`       | Minutes of work and of a break                           | 25, 5        |
| `screenshots` | `keep` new ones on the shelf, or `ignore`                | keep         |
| `notebook`    | `show` notes on the shelf, or `hide`                     | show         |
| `currencies`  | `show` what money typed in the quick bar is in others, or `hide` | show |
| `finds`       | What the quick bar finds: `everything`, also settings, snippets, notes and copied text, or only `actions` | everything |
| `clipboard`   | `keep` what you copied until the island quits, or `off`  | off          |
| `downloads`   | `show` them, or `hide`                                   | show         |
| `downloaded`  | Finished ones go on the `shelf` as well, or stay in their `folder` | folder |
| `browser`     | What happens to a hidden one after its download: `close` or `show` | close |
| `in call`     | `show` calls, or `hide`                                  | show         |
| `ahead`       | Minutes to count down before a meeting, up to 30, or 0   | 10           |
| `calendar`    | `show` its page always, or only once one is `linked`     | linked       |
| `new events`  | What you add goes to `google` once that's connected, or stays `here` | google |
| `calendar view` | What the big island starts with: `day`, `week`, `month` or `map` | week |
| `maps`        | `on` shows where something in the calendar is, on a map from OpenStreetMap, or `off` | off |
| `places in`   | What opens a place: `google`, `apple`, `bing` or `openstreetmap` | google |
| `listening`   | `count` what you listen to, or `off`                     | off          |
| `wraps`       | `on` for a look back at each week and month, or `off`    | off          |
| `wrap pictures` | `on` for covers and artists in it, which come from Deezer, or `off` | on    |
| `only music`  | `on` so that videos in a browser only count there and in your week if they're surely songs, or `off` | on |
| `cloud`       | `on` saves an encrypted backup to the cloud once a day, or `off` | off |
| `pictures kept` | `on` keeps covers and artists from the internet for a day, or `off` | on |
| `lyrics kept` | keep lyrics on this PC for 30 days, `on` or `off`        | on           |
| `log`         | `detailed` writes down what the island does, to find out what goes wrong | short |
| `updates`     | `tell` you about new versions, install them by themselves with `auto`, or `off` | tell |
| `commands`    | Whether it listens to the `island` command: `on` or `off` | on          |
| `quiet`       | Programs that may not use it, such as `Claude, npm`. They go by the icon they give | none |
| `over`        | Programs it stays over in full screen, such as `vlc.exe; chrome.exe` | none |
| `chats`       | `show` whose turn it is in Claude Code, Codex and Copilot CLI, or `hide` | show      |
| `turns`       | When one is done or needs you: `open` its page, `note` or `quiet` | open |
| `said`        | `show` what you ask and what they answer on that page, or `hide` | show  |
| `replies`     | `show` the buttons below the last answer in Claude's app on that page, or `hide` | show |
| `stays`       | Minutes a chat stays when it's done, from 0 to 30        | 5            |
| `second`      | `show` a second island when more is going on, or `hide`  | show         |
| `pair`        | That second one is `apart`, or `joined` to the first     | apart        |
| `centred`     | Whether all of them together are in the middle, `on` or `off` | off     |
| `watches`     | The [repositories on GitHub](#github), what each tells and maybe only some branches, such as `owner/name note note note page note page off main` | none |
| `tells`       | What a new one tells of pull requests, reviews, checks, pushes, releases, issues and stars: `note`, only its `page`, or `off` | note note note page note page off |
| `runs`        | Whether checks of your pull requests are on the island while they run: `on` or `off` | on |
| `doings`      | Whether it also tells what you did yourself: `on` or `off` | off        |
| `bots`        | Whether it also tells what bots do: `on` or `off`        | off          |
| `badges`      | Whether repositories have their own icon, if there's one: `on` or `off` | on |
| `changes`     | Commits and pull requests open on the `island` or in the `browser` | island |
| `actions`     | `show` buttons to approve, merge and run again on the pages about GitHub, or `hide` | show |
| `diffs`       | The colours of changes: `pierre`, `island`, `blue` for blue and orange, or `quiet` | pierre |
| `beside`      | What's beside lines that changed: `bars`, `signs` or `nothing` | bars   |
| `syntax`      | Whether code in there has colours: `on` or `off`         | on           |
| `swipe`       | Whether swiping switches between them: `on` or `off`     | on           |
| `shows`       | `always`, or only on `hover`: rest the pointer at the edge, where the island is | always |
| `after`       | Seconds the pointer has to rest there, from 0.2 to 2     | 0.70         |
| `comes`       | Whether it comes out by itself when it needs you: `on` or `off` | on    |
| `keys …`      | The keys for something else, such as `keys play = Ctrl + Alt + P`: see [shortcuts](#shortcuts) | off |
| `throws`      | Whether you can throw it at the edge to get rid of it: `on` or `off` | on |
| `history`     | `keep` a list of the apps that used it, or `off`         | keep         |
| `kept`        | Days that list goes back: `7`, `30`, `90` or `all`       | all          |
| `motion`      | Animations like in `windows`, `full` or `less`           | windows      |
| `performance` | Nothing moves and the graphics card has less to do, `on` or `off` | off |
| `texts`       | As large as `windows` makes text for you, or `usual`     | windows      |
| `tips`        | Say what a button does when the pointer rests on it, `on` or `off` | on |
| `profile`     | `none`, `by app`, or the name of one                     | none         |
| `profile …`   | One of them: its apps, a `\|`, and what's different with it, as in `profile Work = Code.exe \| clock=show` | three to start with |
| `sidebar`     | The settings show the `names` of their pages, or only `icons` | names   |
| `copied`      | `show` copied colours and links, or `hide`               | show         |
| `tabs`        | `hover` for dots that turn into tabs at the bottom edge, `hidden` for tabs without the dots, or `always` | hover |
| `left out`    | Pages that aren't there: `music`, `going`, `shelf`, `clock`, `controls` or `pc`, with `,` between them | none |
| `pc`          | The page about the PC looks like `windows` or a `terminal` | windows |
| `intro`       | `show` the name of a song that's sung right away beside its lyrics, or `hide` | show |
| `weather`     | `show` a page with it, or `hide`                         | hide         |
| `places`      | `here`, or two numbers and a name such as `38.72 -9.14 Lisbon`, with `;` between them | here |
| `near`        | What's told of where you are: only the `town`, or `exact` to about a kilometre | town |
| `degrees`     | As in `windows`, `celsius` or `fahrenheit`               | windows      |
| `sky`         | `show` the weather while nothing else is going on, or `hide` | hide     |
| `rain`        | `show` a note before it starts, or `hide`                | show         |
| `sun and air` | `show` daylight, UV and air quality with the weather, or `hide` | show  |
| `timers`      | The minutes to choose from                               | 1, 5, 10, 25 |

Genius only hears of a song when you click its mark, the sites for stats only when you open
the page of one, and the two sites for lyrics only while
you have those on the island. The bars listen to the app that plays, never to the microphone,
and only while they show. Before version 2004 of Windows 10 they hear the whole PC. Of your keys, it only ever asks whether Caps Lock is on, and Windows tells it when you press its shortcuts. While it hides at the edge, it also asks whether a mouse button is down. What you copy is only looked at on your PC, and never when a password manager marks
it as private.

If it's in the way, of your browser's tabs for example, throw it away. Rest the
pointer on its lower edge for a moment and a small handle comes out below. Take that and push it up. It goes as fast as you
do: thrown hard it splats, pushed gently it sinks into the edge. Let go too early and it
springs back. Then nothing is left of it, so clicks go to what's below. Rest the pointer at the edge for a moment, and it pulls itself together.
To have it always hide like that, right-click it and pick *Only show it on hover*. It still comes out by itself for a question, your turn, a timer
or something that's done, unless you turn that off under *Hiding* in the settings. To drop
files on it, bring it back first.

It disappears into the edge while a full-screen game, film or presentation is in front
(except over the apps you pick under *Hiding* in the settings),
comes back afterwards, and doesn't animate if animation effects are turned off in Windows.

If it ever has to stop, it starts again by itself and writes down why, in `island.log` in
`%LOCALAPPDATA%\Island`. *Something's wrong?* under *Updates* opens a page to tell us. If it happens
again and again, switch on *Detailed log* there, do it once more, and click *Open the log*: it says
what the island did and why, such as why a question didn't come up, but never what you wrote, heard
or were told.

### The next song

Windows doesn't tell apps what plays next, but Spotify does if you connect it: turn on *Show
the next song* under *Settings › Spotify*, click *Connect* and say yes in your browser.
With that you can like songs and add them to playlists too. If you connected it before that was
possible, click *Connect* there once more.

Until Spotify has allowed the island for everyone, that only works for a few people who were
added by hand. If it doesn't let you in, make an app of your own there. That takes Spotify
Premium and about two minutes:

1. *An app of your own there › Open* takes you to Spotify's dashboard. Make an app with any
   name, choose *Web API*, and use the address from *Its redirect address › Copy*, which is
   `http://127.0.0.1:8898/island`.
2. Copy the *Client ID* of that app and click *Connect* in the settings again.

The island may see what plays and what's next, like songs, and add them to playlists. If you switch
off *Like button* there before you connect, it may only see what plays. The key to that stays on your
PC, encrypted for your account, and *Disconnect* deletes it.

For every other player, and without all this, it finds the next song only while you play an
album in order: it asks Deezer for the songs on that album.

### Your calendar

**Google Calendar** can be connected: *Settings › Calendar › Google Calendar › Connect* opens
Google's own page to sign in. The calendars you ticked at Google are on the island then, up to three
years back. What you add goes to the main one,
unless you switch off *Add new events to Google*, and the pen and the bin on the page of an event
change or delete it. Of something that repeats, that's only the one you opened. An event with guests opens in your browser
instead, as they'd have to hear of it. Google is still trying the island out, so for now it only lets
in people it knows of, and asks them to sign in again every week.

Every calendar on the web also has a link that other apps can read. Copy yours, then click *Add a
calendar › Paste* under *Settings › Calendar*:

- **Google**: the settings of that calendar, *Secret address in iCal format*.
- **Outlook**: *Settings › Shared calendars*, publish one and copy its ICS link.
- **Apple**: share the calendar publicly and copy that link.

Whoever has such a link can read the calendar, so the island keeps it encrypted for your
account and only asks that one site, every 15 minutes.

The page of the calendar shows a week, with what's on the day you pick below it. On the big island
there are four views, and a click on the name of a calendar hides it or shows it again. Free time
today has a button for a round of focus, and what's at the same time as something else says so.

Click the plus, or just type while the page is open, to add something of your own: `dentist on
Friday 16:00`, `trip 14-17 May`, `gym every Monday at 7pm`, with `@ Main Street 4` for the place. Unless Google Calendar
is connected, that stays on your PC, encrypted. Without any calendar, switch on
*Use it without a link* first.

To change something, open the event and click the pen. What's yours you type again, right on the
island. A link can only be read, so for a calendar behind one, Google opens that event in your
browser, and Outlook the day it's on.

Maps are off until you turn them on, as OpenStreetMap then sees which area you look at. If a
calendar says exactly where something is, the map does too. If it only has an address, the map
shows the town, which your PC finds in its own list. The button to open it always has the whole
address, and on a day with several places it opens the way from one to the next.

### GitHub

Connect it under *Settings › GitHub* and choose your repositories: pick one of those it suggests,
type `owner/name`, or paste a link. Each can tell you about pull requests, reviews, checks, pushes,
releases, issues and stars, in a note, only on its page, or not at all, and pushes only for the
branches you want. A note says which repository it's from, and a click opens it in your browser.

Its page has what needs you first: reviews someone waits for, checks that failed, and what's ready
to merge. The big island also shows the latest version, the branches and who pushed to them. Click
one of the icons at the top for only that repository, with the colours of its icon. That icon is the
favicon or logo it has in its files. Only if there's none, it's GitHub's picture.

Click a commit, a pull request or a branch to look into it. A label below the title always says what
that is: *Open pull request #128*, *Commit a1b2c3d in #128* for one that belongs to it, or only
*Commit a1b2c3d*. A commit has its files as a tree, and what changed in each. The big island shows both
next to each other. The wheel, the arrow keys, Page Up and Page Down go through the code, Escape goes
back, and the globe opens it on GitHub. Click a picture to see who someone is. Very long files stop
after at most 4000 lines, and the rest is on GitHub. Choose the colours under *Settings › Code changes*.

On the big island, a pull request has its description and what people wrote about it on the right, and
its commits on the left. Click one, or *All changes*, and the description stays where it is. The arrows
at its corner fold it into a strip, so the files and the code are next to each other. On the small
island, the description is the first line of the list.

*Checks* on a commit or a pull request shows how each of them went. *Actions* on the page of GitHub has
the latest runs of a repository. Click a run for its jobs, and a job for its steps. Those that failed
are open already. What still runs is looked at again every 12 seconds. For private repositories, the
island needs to be allowed to read Actions.

Where you may, a pull request has *Approve* and *Merge*, in the way its repository merges, and a run that
failed has *Run failed jobs again*. Approving and merging ask once more, and nothing gets in that was
pushed after you looked. This works with the sign-in of `gh`, as the island's own app on GitHub only reads.

*Connect* opens GitHub in your browser with a code that's already copied: paste it there and say
yes. For private repositories, click *Choose* and pick the ones the island may see. If you'd
rather use the sign-in of GitHub's command line, run `gh auth login` once with
[gh](https://cli.github.com) and click *Use it*. The island changes nothing by itself. *Disconnect*
deletes the key on your PC. To take the island off your account as well, go to
[your authorized apps](https://github.com/settings/apps/authorizations). *May use the island* is
for a break: nothing is asked or shown until you switch it on again.

### Apps you connect

Each has a page with a *Connect* button under *Settings › Apps*, and one on
[islandapp.dev/apps](https://islandapp.dev/apps). What you don't connect doesn't run at all, and
the others mostly wait until they're told something. *Disconnect* deletes the key on your PC.

- **OBS**: switch on the WebSocket server in OBS, under *Tools*. The island finds the rest by
  itself, and counts along while you record or stream. Click the note about a saved recording or
  replay to see its file.
- **ntfy**: copy the address of a topic, such as `ntfy.sh/my-topic`, then connect. Put a comma
  between several. Your own server works as well, and a topic that isn't for everyone if the link
  has its key as `?auth=`. Messages with a low priority stay off the island. New to it? Here's
  [a guide](https://islandapp.dev/app/ntfy#guide).
- **Home Assistant** is a free program that runs a smart home. You sign in in your browser. If yours
  isn't at `homeassistant.local`, copy its address first. Its notifications come up as short notes,
  and up to eight things with the label *Island* there are on a card on the page *Yours*. New to it?
  Here's [a guide](https://islandapp.dev/app/home-assistant#guide), from what to install to the card.
- **GitLab**: *Connect* opens the page to make a token that may only read. Copy it and click
  *Connect* again. For your own GitLab, copy its address, a space and the token. The island looks
  every two minutes for what's new on your to-do list.
- **Twitch**: *Connect* opens Twitch, where you only say yes. A note comes when someone you follow goes live,
  and a click opens the stream. Up to eight who are live are on a card on the page *Yours*. The island looks
  every two minutes.
- **Outlook and To Do**: sign in with a personal Microsoft account. Events are in your calendar, and open
  in Outlook to change them. Tasks are with your notes, and ticking one off does so in To Do too. The island
  looks every five minutes.

### Shortcuts

*Settings › Shortcuts* lists everything that can have keys. Click one and press them. Escape
leaves it as it was, Delete takes the keys away. They work wherever you are, also while the
island is out of sight.

It turns down keys that would get in your way and says why: single letters, what every app
needs such as Ctrl + C, what belongs to Windows such as Alt + F4, and what types a character
on your keyboard, such as € with AltGr. If something else on the island has them already, it
says what. Press them again and they change hands. Keys that another app holds are marked.

Only Win + Alt + I and Ctrl + K, for the quick bar, are set when you start. A question from Claude or Codex can't be answered
with a shortcut, so nobody allows something by accident.

In the settings file they're `keys` and one of these words:

- The island: `hide`, `enlarge`, `rest`, `turn`, `chat`, `settings`
- Music: `play`, `next`, `previous`, `louder`, `quieter`, `mute`, `shuffle`, `repeat`, `player`, `genius`, `stats`, `like`, `playlist`, `big`, `lyrics`, `lyrics small`, `lyrics open`, `lyrics big`
- Straight to a page: `page overview`, `page music`, `page going`, `page shelf`, `page clock`, `page controls`, `page pc`, `page weather`, `page calendar`, `page github`, `page yours`, `notes`, `copied`, `downloads`, `week`
- Timers: `focus`, `stopwatch`, `hold`, `minute`, `stop`
- Your PC: `join`, `microphone`, `output`, `awake`, `brighter`, `darker`, `colour`, `text`, `voice`, `quick`

## Where the numbers come from

Spotify doesn't tell other apps how often a song was streamed. So the pages for songs, albums
and artists are put together from three places, and each page links to the exact ones it used:

- [kworb.net](https://kworb.net/spotify/) has the streams and monthly listeners on Spotify,
  counted once a day, for the few thousand artists people listen to most. For others the
  island shows no number rather than a guess.
- [Deezer](https://www.deezer.com) has the songs, albums, artists, dates and pictures.
- [Wikipedia](https://en.wikipedia.org) has the descriptions, by its authors, under
  [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/).

The weather is from [Open-Meteo](https://open-meteo.com), under
[CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), and the names of towns are from a
list by [GeoNames](https://www.geonames.org), under the same licence, which is part of the
program. So nobody hears which towns you look for. Its air quality is from the
[Copernicus Atmosphere Monitoring Service](https://atmosphere.copernicus.eu). It's the European
index, or the American one if you see degrees in Fahrenheit.

Exchange rates are the [reference rates of the European Central Bank](https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html),
which it writes down once each working day. They're for a rough idea: your bank has others.

The next song is from [Spotify's Web API](https://developer.spotify.com/documentation/web-api),
if you [connect it](#the-next-song), or from the list of songs on the album at Deezer. Likes and
playlists are only from Spotify.

Lyrics come from [lrclib.net](https://lrclib.net) and
[Lastwave Lyrics](https://clashgram.org). The island isn't affiliated with any of them, nor with
Spotify or Genius. You find the same links in the settings under *Sources*.

## The island command

The installer adds `island` to your terminals:

```
island push "Backup" --progress 40       how far something is
island push "Backup" --done              and that it's done
island run cargo build --release         runs it and tells you how it ended
island ask "Deploy?" Yes No              waits for a click and prints the answer
island shelf photo.png                   puts a file on the shelf
island timer tea 5                       starts a timer
island timer focus 50 10                 works in rounds, with breaks
island show server --line "Up|12 days"   keeps a card on the island
island hide server                       takes it away
island settings                          opens the settings
```

Known programs, such as `npm` or `docker`, come with their logo, and others with their own
icon. `--icon github` or `--icon C:\Tools\backup.exe` picks one.

### Your own cards

A script can keep a card on the island, such as how full a disk is or how many people are on a site:

```
island show server --title "Server" --icon docker --line "Disk|91 %|91" --line "Last backup|last night"
```

Each `--line` has a name, what it says, and if you like, how full its bar is from 0 to 100. Eight lines
fit, and twelve cards. `server` is its name: show it again to change it, such as every few minutes from
Windows' Task Scheduler. `--link https://...` adds a globe that goes there. With `--for 30` the card goes
when nobody showed it again for 30 minutes, and without it, it stays until you take it off or the island
closes. Nothing of it is saved.

While there are cards, they have a page of their own. Below *Settings › Overview* you can choose *From
your scripts* as a card there: with one card it shows its first three lines, with several the first line
of each.

`island help` has the rest. Only programs you run yourself can reach it, and nothing
goes over the network.

### Claude Code and Codex

Click *Connect* on the page of Claude or ChatGPT under *Apps* in the settings. That adds a
few hooks to `~/.claude/settings.json` or `~/.codex/hooks.json`, and keeps a copy of how
the file was. Codex wants you to allow new hooks once: type `/hooks` there.

From then on the island shows whose turn it is, and asks whether they may do something,
with the whole command and *Allow*, *Deny* and *In the terminal*. What it can't show in
full, or while the island is hidden, is asked in the terminal as usual, and so are changes
to files. The island tells you that something waits there, and the history lists it as well.

When Claude Code asks you something with up to four answers to choose from, those are buttons on
the island too, and a click there is your answer. Several questions come one after the other. Ones
with long answers, pictures, or more than one answer to pick are asked in the terminal or the app,
and the page of the chat opens to tell you. A question that's only written at the end of an
answer comes first on the page of the chat, and the arrow brings you there.

Claude's app often puts buttons below its last answer. Those are on the page of the chat too, and
a click on one presses it in the app. That only works while the chat is open there and its window
isn't minimised. Otherwise there's one button that brings you to it. You can switch this off
under *Settings › Chats and calls*.

On the big island, the page of a chat also has its plan, each file with how many lines changed, more of
its steps, the branch, and the pull request, which a click opens. A chat in Claude's app has the
name it has there. The name, the branch, the pull request and the plan only show together with what you
ask and what they answer.

A click on a chat opens its page, and the arrow there brings its window to the front. What
you and they write is only on that page, never saved, and forgotten when the chat leaves
the island. You can also leave it out. Closed one too many? The *Going on* page has a line that
brings it back, for half a day.

This works wherever Claude Code and Codex run on this PC, so also in editors. Plain chats
in the Claude and ChatGPT apps don't tell anyone how far they are. If you interrupt an
answer, Claude Code only says so from version 2.1.335 on. Before that, click the cross
next to it.

To do it by hand, call `island claude` or `island codex` from the hooks
`PermissionRequest`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PostToolUseFailure`,
`Stop` and `SessionEnd`.

### Copilot CLI

Click *Connect* on the page of Copilot under *Apps* in the settings, and start Copilot again. That puts a
file called `island.json` into `~/.copilot/hooks`, and *Disconnect* deletes it. The island then shows when
Copilot works, waits for you or is done, with what you asked, the answer, the steps and the files.

- It asks in the terminal only. Copilot would ask the island about everything it does, also what you
  allowed long ago.
- A step shows once it's over, as Copilot would wait for the island before each one otherwise.
- It doesn't say when you interrupt it. Click the cross next to the chat then.
- This is for Copilot in the terminal, not for the one in VS Code.

## Building

On Windows, with [Rust](https://rustup.rs) installed:

```
cargo run --release
```

Or install a release from its source, here 1.2.3:

```
cargo install --git https://github.com/bluejutzu/island --tag v1.2.3
```

There the command is called `island-command`. One you built yourself never replaces
itself with a download.

`src` holds the parts that don't need Windows (springs, outline, what to show when),
which `cargo test` checks on any system. `src/win` holds the windows, the drawing,
the sound and the media controls.

`tools/smoke.ps1` tries the whole thing on a real desktop, with a pretend music
player from `examples`. GitHub runs its parts side by side for every pull request and keeps
the pictures. `cargo build --profile checks` is what it tries there: nearly a release, but
built much faster.
`tools/install-check.ps1` does the same for the installer and the updates. A release tries
the very files it's about to publish.
They all say which check is on its way, how many are left and how long each one took, with a
bar while they run on your own PC, and end with what failed and what took longest.

After a library changed, `python tools/notices.py` writes [THIRD-PARTY.txt](THIRD-PARTY.txt)
again. `tools/pictures.py` puts the pictures up here together, and `tools/icon.py` the icon.

[AGENTS.md](AGENTS.md) says more about how it's built, for coding agents and anyone else.

Changes come in as pull requests and are squashed into one commit each. If you'd notice a
change while using the island, it gets a line under *Next* in [CHANGELOG.md](CHANGELOG.md),
as something new, improved or fixed, written for the people who use it.
[The website](https://islandapp.dev/changelog) shows them all.

## Releasing

Once, on your own PC, make the keys that releases are signed with:

```
powershell -ExecutionPolicy Bypass -File tools\keys.ps1 -To island-keys
powershell -ExecutionPolicy Bypass -File tools\keys.ps1 -From island-keys
```

The second line stores them as secrets of the repository. Then move the folder somewhere
safe that isn't in here. If the keys are lost, installed islands can't update any more.

After that, run the *Release* workflow and pick `patch`, `minor` or `major`. It checks
everything, builds, signs, and only then tags the version and publishes it, with what
[CHANGELOG.md](CHANGELOG.md) says is next as its text. A rehearsal
does all but the last step.

### The Microsoft Store

`store` holds what a package for the Microsoft Store needs, `tools/store.ps1` makes one from
a build, and `tools/store-check.ps1` installs it on a test machine and tries it. Each release
leaves one behind as `microsoft-store`, at the bottom of the page of its run. The Store signs
it and brings the updates.

Its settings are in a folder that goes with the app, and start as a copy of what the other
island had. Personal things that weren't encrypted there yet are deleted once the copy is
encrypted. As the Store wants no version that starts with 0, a package is always one ahead:
0.3.0 is 1.3.0 there. [store/README.md](store/README.md) says how to hand one in.

## Licence

[MIT](LICENSE). What it uses from others, and their licences, is in
[THIRD-PARTY.txt](THIRD-PARTY.txt), which *Settings › Updates* opens as well. The logos of
apps and sites come from [Simple Icons](https://simpleicons.org) and
[Bootstrap Icons](https://icons.getbootstrap.com), are part of the program and belong to
their owners. That goes for the logo a link you copy shows, too.

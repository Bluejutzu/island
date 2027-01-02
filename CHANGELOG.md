# What's new

What you notice in each version, sorted into *New*, *Improved* and *Fixed*. A change adds its
line under *Next*, and a release takes its text from here. https://islandapp.dev/changelog
shows all of it with pictures.

## Next

Every app is in one place now, and there are guides for Home Assistant and ntfy, also if you've never heard
of them.

### New

- **Backups.** *Settings › General* saves your settings, notes, history and more as one encrypted file,
  and puts it back on any PC. Your recovery key opens it, or a passkey from your phone or a security key.
- **Backups in the cloud.** Save one with a click or every day, and get it back on another PC with your recovery
  key or passkey. There's no account, and nobody else can open it.
- **Home Assistant from the start.** [A guide](https://islandapp.dev/app/home-assistant#guide) says what it is,
  what to install, and how to get your home and its notifications on the island. *Show me* on its page in
  the settings opens it.
- **Your first message with ntfy.** [A short guide](https://islandapp.dev/app/ntfy#guide) helps you choose a
  topic and send something to it.
- **Several timers at once.** Start the pasta while the tea is still on: up to five run side by side, and the
  next to end shows first. Click the plus on the page of a timer, or just type another one there.

### Improved

- **Timers outlast the island.** They go on after an update or a restart of your PC. If one ended meanwhile, the
  island says so.
- **All apps are under *Settings › Apps*.** Outlook, OBS, Twitch, ntfy, Home Assistant and GitLab moved there
  from *More apps*, and each has a page of its own. What you connected stays connected.
- **See what's connected.** Those apps come first, and every card says whether you can connect it. A plus or
  a tick only means that an app may show something.
- **Notes say where they're from.** Those from GitHub and GitLab have the repository or project at their end,
  and notifications have the name of their app.
- **It says what Home Assistant is**, what you get from it, and where the label *Island* goes.
- **The island is in English only.** German, Spanish and French are gone for now. It still understands dates
  and times you type in them.

### Fixed

- **A button with a checkmark waits.** A second click no longer does what's hidden below it, such as
  disconnecting what you just connected.

## 0.4.3, 1 January 2027

There are more apps to connect, and it starts where you read about them. The island also understands what
you type in every language, keeps what you saved and connected safe, and reads better in German, Spanish
and French.

### New

- **Your Outlook calendar and To Do tasks.** Connect a personal Microsoft account under *Settings › More apps*.
  Its events are in your calendar, and its tasks are with your notes, where you tick them off.
- **See how long you've been recording or live.** Connect OBS with one click under *Settings › More apps*. A
  note tells you when a recording or replay is saved, and a click shows the file.
- **Know who's live on Twitch.** A note tells you when someone you follow starts, and a click opens the stream.
  A card says who's on right now. Connect it under *Settings › More apps*.
- **Get messages from your own scripts.** Connect a topic of ntfy, and what's sent there comes up on the island.
- **Keep an eye on your home.** Connect Home Assistant for its notifications, and a card with whatever has
  the label *Island* there.
- **Know who waits for you at GitLab.** Reviews, mentions and failed checks from your to-do list, also from a
  GitLab of your own.
- **Connect an app from the website.** Each one on [islandapp.dev/apps](https://islandapp.dev/apps) has a
  *Connect* button. It opens the island, which asks you first and then goes on to sign in.

### Improved

- **More time to read after you connect something.** The page in your browser stays for ten seconds before it
  goes on, instead of three.
- **Answers of a chat keep their lines.** A list stays a list, and each paragraph begins on its own line.
- **Songs, albums and artists fade out at the bottom** when there's more to scroll to, instead of ending in
  the middle of a row.
- **Long voice notes go on right away.** Skipping, pausing and changing the speed no longer make the
  island wait.
- **New events reach Google Calendar even if the connection drops for a moment.** The island tries once
  more, and never adds one twice.
- **Converted pictures don't pile up any more.** Once one is off the shelf and over a week old, the
  island deletes its copy. *Delete everything* does so right away. Your originals stay.

### Fixed

- **Google Calendar shows all your events.** Only your main calendar was there, and nothing older than two
  months. Now it goes back three years, and has every calendar you ticked at Google, such as your family's.
  Connect it once more to see those.
- **Your notes, settings and recordings stay when another program is in the way.** When a backup or a
  virus scanner was using one of the island's files, it could look empty and then be written over.
  Now the island waits a moment, leaves the file alone if that's not enough, and tells you.
- **Timers in your language.** `1 Stunde`, `10 minutos pasta` and `1 heure` take as long as they say, and
  `2,5 min`, `1h30` and `half an hour` work too. `Schlafen 30` and `dormir 30` pause the music like `sleep 30`.
  Where you type a timer, `pasta 1h30` and `4:30 eggs` are one now and no reminder.
- **Reminders on a date.** `dentist 5 jan 9:30` reminds you on that day and not today. With a day it doesn't
  know, such as `on weekends`, it stays a note. `the day after tomorrow` no longer means tomorrow, and
  `remind me at 6 to call mom` now just says *call mom*.
- **Repeating meetings end on the right day.** One with an end showed a day too long.
- **"Copied" is only said when it worked.** If another app is in the way, the island tries again for a
  moment, and then tells you.
- **What needs you stays.** Caps Lock or the battery no longer takes the place of a chat that waits, and
  after you change the volume it comes back. A click meant for what was there before doesn't open a note
  that just came up.
- **Nothing is said while you can't see it.** News from GitHub and your week in music wait until you can. When
  the island had to start again, it asks about that until you answer.
- **Enter in the quick bar** no longer takes a row you had picked for other words.
- **No old weather.** Without internet, a forecast that's more than an hour old goes away, and the island
  asks again sooner.
- **The shortcut for the stats of a song** brings a hidden island out, and the page stays open.
- **The island says when there are too many notes**, also when you want to hear of a notification again later.
- **Spotify stays connected.** The island let go of it when Spotify only had trouble for a moment. It also no
  longer stands still for a moment when you connect it.
- **Google Calendar says when it has to be connected again**, also when its key can't be read.
- **Google lets go of the island too when you delete everything.** Before, that was only so on your PC.
- **An update whose installer didn't start can be tried again** without quitting the island.
- **What others wrote stays as it is.** Answers Claude offers, and titles, tasks and cards from your scripts,
  were half translated if the island speaks German, Spanish or French.
- **Words that were cut off fit now**: in the controls, the introduction, the tour, and next to the profile in
  use. The German privacy page shows all of its text again.
- **Numbers and keys in your language.** 2,4 MB has a comma in German, Spanish and French, and keys are called
  the same everywhere, such as Strg in German and Maj in French.

## 0.4.2, 1 January 2027

The island on any edge of your screen, an overview you arrange yourself, everything you missed in
one list, and settings that are where you'd look for them.

### New

- **Choose which time the player shows.** At the end of its progress is how long the song is, how much
  is left, when it ends, or nothing. Click it to switch, or choose under *Settings › Player*. The
  small island can show the time left too.
- **See what you missed.** With *Show notifications* on, everything Windows still has waits next to what's
  going on, sorted by app. Click one to go to its app, have it come back in an hour as a reminder, or take it
  off. After a game or a film, the island says how many came meanwhile.
- **Approve, merge and run again.** A pull request on the GitHub page has *Approve* and *Merge*, and a run
  that failed can start again. It asks once more before anyone else sees it. This needs the sign-in of
  GitHub's command line, `gh`.
- **Your own cards.** `island show` in a script keeps a card on the island, such as how full a disk is, with
  a page of its own and a place on the overview. `island help` has an example.
- **Arrange the overview.** It has room for eight cards now, and each can be as wide as two. Drag them to
  where you like, right on the island or under *Settings › Overview*. A wide card of the weather shows the
  next hours too.
- **Find your things from anywhere.** Type a word into the quick bar (Ctrl + K), and it lists your snippets,
  notes, copied text and settings next to what it can do. Enter flips a switch right there, or copies the
  text again. *Settings › Quick bar and tools* turns it off.
- **Put it on any edge.** The island can sit at the top, at the bottom on the taskbar, or at the left or
  right of your screen, and opens towards the middle from there. Choose the edge in *Settings › Look*.
- **Connect Google Calendar.** See your main calendar without copying a link, and change it right on the
  island: what you type goes there, the pen changes an event, and the bin deletes it. Connect it under
  *Settings › Calendar*. Google only lets a few people in so far.
- **Change an event.** What you added yourself has a pen now, to type it again. For a calendar behind a
  link, the pen opens the event at Google, or its day in Outlook, in your browser.
- **Performance mode.** Nothing on the island moves by itself any more, and it's drawn without your
  graphics card, which leaves more of it for games. It's off until you turn it on under *Settings ›
  General*.
- **The island says when something lost its connection.** If Spotify, GitHub, Claude Code, Codex or
  Copilot has to be connected again, or couldn't be, a note tells you, and a click goes on from there.
  An update that didn't work says so too. Turn it off under *Settings › Notifications*.

### Improved

- **Voice notes show when you spoke.** Bars move along while you record, on the island and in your notes,
  and a bin throws a recording away. Each voice note then has its own row of bars: click anywhere in it
  to listen from there, pause it, or play it at 1.5 or 2 times the speed.
- **Every page of the settings is at the left.** They're sorted under headings, such as *Music* and
  *Your apps*, so there are no tabs to look through any more. Long pages became several short ones.
- **Click the small island to change it.** *Settings › Small island* shows it larger. Click its left end,
  its middle or its right end, and choose what's there.
- **The settings have more room.** Each one is a card with an icon, and space around it.
- **Buttons show what they do.** They light up and give way, turn a ring while something connects,
  fill up while an update loads, and end with a tick, or a cross if it didn't work.
- **The tour has no second cursor any more.** A ring around what it's about is enough.
- **See what you can do once something is connected.** After you connect Spotify or Google Calendar, your
  browser says whether it worked, then opens a page with what to try first. *Stay here* keeps it from opening.
- **Everything about Spotify is on one page.** *Settings › Spotify* connects it, and has the
  next song, the like button and whether scrolling moves Spotify's own slider.
- **GitHub has its own name in the settings.** It's in the sidebar now, and no longer only behind its
  card under *Apps*.
- **Settings are on the page they're about.** You find the switch for the history above the history, the
  sound of a timer with the timers, Caps Lock and other short notes under *Notifications*, and
  animations under *Look*.
- **The detailed log says when the island hangs.** It also says what it was doing at that moment, and
  how far it got when it quits.

## 0.4.1, 27 December 2026

Notifications of your apps and voice notes on the island, Claude's questions answered with a click, and
likes and playlists for Spotify.

### New

- **Answer several questions at once.** If Claude has more than one question, or one with four
  answers, you answer them on the island one after the other.
- **The keys you know work in every text box.** Ctrl and A, C, X, V, Z and Y, Shift with the arrows to
  mark something, and Ctrl with them for whole words, in notes, the quick bar, the calendar and the
  settings.
- **Answer Claude's app from the island.** The question below Claude's last answer comes with its
  buttons, and a click presses the one you chose in the app. If the chat isn't the one that's open
  there, a button brings you to it.

  ![The answer of a chat, with its question and two buttons below](docs/answers.webp)

- **Like songs and add them to playlists.** With Spotify connected, the player has a heart, and the big
  one a plus that lists your playlists. Both can have a shortcut. If you connected Spotify before, click
  *Connect* once more under *Settings › Music › Songs*.

  ![A heart and a plus beside the song in the big player](docs/likes.webp)

- **Buttons say what they do.** Rest the pointer on one that's only an icon, on the island or in the
  settings, and its name comes up. *Settings › General* turns that off.
- **Set the lyrics of one song right.** If only that one is too early or too late, change it with *Timing
  for this song* under *Settings › Music › Lyrics* while it plays. The island remembers it for each song.
- **See whose turn it is in Copilot.** Copilot CLI has a page like Claude Code and Codex, with what you
  asked, the answer, its steps and the files it changed. *Connect* it on its page under
  *Settings › Apps*. It still asks you in the terminal.
- **See the notifications of your apps on the island.** Turn it on under *Settings › General ›
  Notifications* and choose which apps may. A click opens the app, and you can hide what they say.

  ![The settings for notifications, with a switch for each app](docs/notifications.webp)

- **Count days and turn money in the quick bar.** Type `days until 1 March`, `today + 6 weeks` or
  `20 usd in eur`, and Enter copies the answer. The rates are those of the European Central Bank.

  ![20 dollars in euros in the quick bar](docs/sums.webp)

- **Daylight, UV and air quality with the weather.** See when the sun rises and sets, how strong it
  gets today, and how good the air is. You can switch that off under *Settings › Weather*.

  ![The weather by the hour and for the next days, with daylight, UV and air quality below](docs/weather.webp)

- **See what's in a file on the shelf.** Press Space on it, or right-click it and choose *Preview*, for a
  large picture or the first lines of a text. The arrows go on to the next one.

  ![A picture from the shelf, large on the island](docs/preview.webp)

- **Zip files on the shelf.** Right-click one to zip only that, or everything there. The zip lands on the
  shelf, and your files stay as they are.
- **Voice notes.** Click the microphone on the page with your notes, or give it a shortcut under
  *Settings › Shortcuts*, and say what you don't want to forget. It's kept with your notes, encrypted,
  until you tick it off.

  ![Notes, with voice notes to play among them](docs/voice-notes.webp)

### Improved

- **The page of a chat makes use of the big island.** Next to what you asked and the answer are Claude's
  or Codex's plan, every file with its changed lines, and more of the steps. A click on the pull request
  opens it.

  ![The steps of a chat on the left, its plan and changed files on the right](docs/chat.webp)

- **Chats in Claude's app have their own name.** It's on their page and under *Going on*, in place of
  the folder.
- **Claude and Codex are easier to notice.** When one asks you something that you can only answer in
  its own window, such as a plan or a question with several answers, the island says so at the top.
  Click *Claude can do more now* once, or *Connect* under *Settings › Apps*, to get all of it.
- **Lyrics from whoever has more of them.** The island looks at both lrclib.net and Lastwave, and takes
  the one with more of the song.
- **Settings are easier to find your way around.** The pages of the island, wraps and sound have pages
  of their own, and what's about lyrics is all under *Lyrics*.
- **Your week and your wraps are about music.** Videos no longer count, unless it's clear that they're
  songs. Those already in your wraps are left out as well. *Only count music* under
  *Settings › Music › Wraps* turns that off.
- **A detailed log that helps.** It says what the island did and why, and *Open the log* under
  *Settings › Updates* shows it. What you write, hear or are told is never in it.

### Fixed

- **Questions from Claude no longer go unnoticed.** They did when one of its helpers was still at work,
  or a window of Claude was open.
- **The page of a chat only shows what you wrote.** Notes that Claude's app adds to your message, such
  as `<system-reminder>`, are left out, and tables in an answer can be read.
- **Downloads that are done no longer say they're waiting.** They did when the browser left its
  unfinished copy in the folder.

## 0.4.0, 26 December 2026

A real calendar with your trips on a map, your commits and pull requests in full, and a page that
shows how busy your PC is.

### New

- **See how busy your PC is.** A page of its own shows the processor with each of its cores, memory,
  drive and network, and which apps need the most. Choose between two looks under *Settings › Look ›
  Overview*: *Windows* with cards and graphs, or *Terminal*, as colourful as the ones on Linux. The
  big island shows even more. There's also a card for the overview, and small islands that are always
  there and turn amber when it gets tight.

  ![The processor, memory, drive, network and the busiest apps on the big island](docs/busy.webp)

- **See what changed, right on the island.** Click a commit, a pull request or a branch on the page of
  GitHub to see its files as a tree, and what's new and gone in each. Click a picture to see who
  someone is. Under *Settings › Apps › GitHub* you choose from four sets of colours and how changed
  lines are marked, or keep opening your browser.

  ![The files of a commit on the left, and what changed in one of them on the right](docs/changes.webp)

- **Pull requests have a page of their own.** On the big island, the description, the checks and what
  people wrote stay on the right while you go through the commits on the left. Fold them away for more
  room, with the files and the code next to each other. A label always says whether you're looking at
  a pull request, one of its commits or any other.
- **GitHub Actions on the island.** Click *Actions* for the latest runs of a repository, or *Checks* on
  a commit or a pull request. Each run has its jobs and steps, what failed is open already, and what
  still runs keeps itself up to date.
- **Your trips on a map.** Events with a place show up on a map from OpenStreetMap once you turn that
  on under *Settings › Calendar*. One click opens the place, or the way through your day, in Google
  Maps, Apple Maps, Bing Maps or OpenStreetMap.
- **Add your own events.** Type them, such as `lunch with Sam tomorrow at 1`. They stay on your
  PC, encrypted, and work without linking a calendar.
- **Switch from your speakers to your headphones.** It's one click on the page with the controls, or a
  shortcut you choose under *Settings › Shortcuts*. Leave out the ones you never use under *General*.
- **Copy text from anywhere on the screen.** That works for pictures and videos, too. Pick *Copy text
  from the screen* in the menu or the quick bar, or give it a shortcut, and drag a box around it. It's
  read on your PC, and the picture isn't kept.
- **Snippets in the quick bar.** Type `;mail = sam@example.com` to save a text you need often, then
  `;mail` to copy it, or only `;` to see them all. For longer ones, copy the text first and type a new
  name such as `;sign`.

### Improved

- **The calendar is a calendar now.** It was only a list of your next meetings. Now you see a week with
  what's on each day, and on the big island a day, a week, a month or a map, each calendar in its own
  colour. Click an event for its notes, its guests and where it is. It also says how long you're free
  and what overlaps.

  ![A week with meetings and a trip, and the day you picked beside it](docs/calendar.webp)

- **What the island saves about you is encrypted.** Your history, notes, shelf, what you listened
  to, and the places, repositories, apps and profiles in the settings can only be read from your
  Windows account. What's already there is moved over the first time it starts.
- **A better list of what you copied.** It keeps 50 instead of 12, pictures as well, and you can search
  it. Pin what you need often, and it's still there after a restart, encrypted.
- **Find settings by other words.** Search for *sound*, *cpu* or *karaoke* and what fits shows up, with
  similar settings below. It understands English, German, Spanish and French, also without accents.
- **The page buttons always fit.** Leave out pages you never use, and if there are still many, the row
  moves along with you. A shortcut still opens the ones you left out.
- **Repositories have their own icon.** The island looks for a favicon or logo in their files first,
  so yours are easy to tell apart. Rest the pointer on one to see its name.
- **Telling us what's wrong is easier.** *Something's wrong?* under *Updates* now opens a short form
  that asks for what helps, with your version filled in. There's one for ideas, too.

## 0.3.6, 26 December 2026

Answer Claude with one click, and see what needs you on GitHub.

### New

- **Answer Claude on the island.** When Claude Code gives you a few answers to choose from, they're
  buttons on the island, and one click is enough. If it only ends with a question, that's now the
  first thing on the page of the chat.
- **Your repositories on GitHub.** Click GitHub under *Settings › Apps*, connect it and choose which
  ones you want to hear of. A page of its own shows what needs you: reviews, failed checks and
  what's ready to merge, with pictures of who it's from and the colours of the repository. The big
  island adds branches, the latest version and more. For each one, you choose what it tells you and
  about which branches. Sign in with your browser, or with GitHub's command line, `gh`.
- **A tour of the real thing.** After the introduction, a blue cursor shows you around on your own
  island: opening it, changing pages, the shelf, the volume, the shortcuts. It waits until you've
  tried each, and you can stop it any time. *Show me around* in the settings starts it again.
- **Convert what's on the shelf.** Right-click a file: *Convert in Press* copies it and opens
  [Press](https://press.bluejutzu.dev), where <kbd>Ctrl</kbd> + <kbd>V</kbd> does the rest. That's
  for documents, sound and video, too. With bmux installed, pictures now also become JPEG or PNG.
- **Smileys.** Short notes end with a :) when something worked, and a :( when it didn't. Not your
  thing? Switch them off under *Settings › General*.
- **Lyrics off and on with a shortcut.** One for everywhere at once, and one each for the small
  island, the open player and the big one. Choose the keys under *Settings › Shortcuts*. The big
  player can now go without lyrics, too.
- **Bring back a chat you closed.** Closed one too many? The list of what's going on has a line for
  it, for half a day.

### Improved

- **Chats say what they're doing in plain words.** Instead of the start of a long command, you see
  what it's for, or simply *Running a command*, *Editing cart.ts* and the like.
- **Spotify's own volume.** When the island changes how loud Spotify is, the slider in Spotify
  moves with it, in the same steps of 10. Rather have the one from Windows' mixer? Switch it off
  under *Settings › Shortcuts › On the island*.
- **Everything in the middle.** With a second island beside it, all of them together can stay
  centred: *Keep all of them centred*, under *Side islands* in the settings.
- **Why it had to start again.** If the island ever crashes, the next one opens and tells you what
  happened, with the log and a way to report it one click away. For the really stubborn ones,
  *General › Detailed log* writes down what the island does. Never what you wrote or listened to.
- **The new icon is everywhere,** also near the clock, and news about a new version sparkle.

### Fixed

- **Mute yourself in Discord, for real.** The microphone beside a call is now Discord's own mute
  button: press one and the other changes with it. In other apps it mutes the microphone the call
  really uses. Before, it was the one Windows prefers, so it could say you're muted while everyone
  heard you. Calls you join muted show up right away, too.
- **Tabs that wait for you.** Click through the pages and the tabs stay out, whether the next page
  is taller or shorter.
- ***Show* shows it.** *Your week* and *Your wrap* closed again right after you clicked *Show* in
  the settings. Now they wait for you to come over, and come out even if the island is hidden.
- **It stays where it is while music plays.** Now and then the island was suddenly gone right
  after you paused or resumed a song. That's fixed, and if Windows ever has to close it, it
  comes back by itself.

## 0.3.5, 25 December 2026

A quick bar for everything you can type, calls and reminders on the island, and a look back at
your music.

### New

- **A quick bar.** Press Ctrl + K anywhere and type. `12*8`, `5 km in miles`, `time in Tokyo`:
  the answer is there while you type, and Enter copies it. `tea 5 min` starts a timer, "next
  song" skips one. Anything longer becomes a note, and Ctrl + Enter keeps whatever you typed.
  Does another app of yours need Ctrl + K? Pick other keys under *Shortcuts*.
- **Calls get their own island.** Join one in Discord, Teams, your browser or any other app,
  and it shows beside your song: the app's icon, whether your microphone is on, and how long
  you've been in there. Click the microphone to mute yourself.
- **Reminders.** "Call Sam at 6", "trash every Monday at 9" or "stretch in 20 minutes": write it
  as a note and the island tells you when it's time. Not now? Put it off for 10 minutes.
- **Pick a colour from the screen.** A magnifier follows the pointer, a click copies the colour as
  hex, RGB or HSL. The last few stay on the shelf.
- **World clocks.** A card on the overview with the time in up to three other towns.
- **Your week and your month in music.** Switch on *Weekly and monthly wraps* under *Music* and
  the island remembers what you play, only on your PC. Every Monday, and at the start of each
  month, there's a colourful look back waiting: your minutes, your song, your artists racing for
  first place day by day, your hours, your colours, and what kind of listener you were. The
  covers and artists are in it too, and each page flows in the colours of its songs, as the
  player does. The pictures come from Deezer once you open it, and you can switch them off.
- **A big island for every page.** Give *Big island* a shortcut under *Shortcuts*, and whatever
  page is open gets as large as the big player. With a song on the small island, it opens the big
  player right away.

### Improved

- **Lyrics are kept for 30 days,** so a song you play again has them right away, also offline.
- **Pictures are there right away.** Covers and artists from the internet are kept for a day, so
  pages you open again don't load them once more. *Keep pictures for a day* is under *General*.
- **Big things stay as long as you like.** Until you close them, until you click elsewhere, or for
  as many seconds as you choose. The big player and the big island each have their own setting.
- **Songs, albums and artists in their own colours.** Their pages take on the colours of the
  picture, like the player does, and an artist's picture now reaches into the corners of the
  island. Under *Music › Colours* they can also stand still or stay black.
- **Timers that don't startle you.** A timer now chimes every few seconds and starts softly
  instead of blaring. Under *General* you set how loud the island is, pick another sound or none,
  and hear it before the next timer does.
- **More room for lyrics, only when there are some.** The small island can grow while someone
  sings, and has its usual size the rest of the time. It's under *Music › Lyrics*.

### Fixed

- **Next up in the big player.** It now follows your setting: never, near the end or always. Before,
  it was there from the start of every song.
- **Discord calls show up.** Some didn't before, such as those you join muted.

## 0.3.4, 25 December 2026

Settings you can search and undo, profiles, downloads and your next meeting. In four languages.

### New

- **Search the settings.** Type anywhere in the window, "joined" or "autostart" for example,
  and what you find can be changed right there.
- **Undo.** After every change in the settings, *Undo* waits at the lower edge for a moment.
  Ctrl and Z goes back further, even after *Reset all*.
- **Profiles.** Another look and other rules for hiding while you play, work or listen to
  music. Pick one under *Look › Profiles*, or let the island go by the app you're in.
- **Send your look to a friend.** Copy it as one line, or save it as a file. They paste it and
  their island looks like yours. Nothing about you is in it.
- **Downloads on the island.** See how much is there and how fast. If you'd like your browser
  gone meanwhile, click the note: the island hides it, lets it finish and closes it for you.
  The last few downloads wait on the shelf, ready to open or drag somewhere.
- **Your next meeting.** Paste the link of your calendar, and the island counts down before a
  meeting and has a *Join* button for Teams, Zoom, Meet and others.
- **Calls.** In Discord, Teams, Zoom and others, the island shows how long you've been talking
  and mutes you with one click.
- **Notes.** Type a line on the shelf, and it stays until you tick it off.
- **What you copied.** Turn it on, and the last 12 texts are a click away. Passwords from a
  password manager are skipped, and it's all gone when the island quits.
- **Your week in music.** The songs and artists you listened to most, counted on your PC only.
  Off until you want it, under *Music › Songs*.
- **It speaks your language.** German, Spanish and French, next to English. It goes by Windows,
  or by what you choose at the top of *General*. Found a word that sounds off? Tell us under
  *Updates*.

### Improved

- **Settings you find your way around in.** They're sorted by where you'd look: everything
  about how the island looks and sits is under *Look*, such as whether a second island is
  joined to the first, and everything about songs is under *Music*.
- **Controls that explain themselves.** Switches say On or Off, sliders say what their ends
  mean, shapes and styles come with pictures, and whatever does nothing right now says why.
  What resets or deletes everything is red.
- **Search the history.** You also choose how long it goes back, under *General*.
- **Easier to see.** The island and its settings grow along if you made text larger in Windows,
  and you can turn animations off just for the island.
- **A clearer word from Spotify.** If it only answers with Premium, the settings say so.

### Fixed

- **Your history is there after an update.** It was only out of sight: the page stayed empty
  after every start until something new happened. Nothing in it was lost.
- **Lyrics go line by line again.** On the small island the next line no longer waits behind
  the one that's sung, as that made fast songs look choppy. The extra width and the room for
  adlibs stay.

## 0.3.3, 25 December 2026

A big player with all of the lyrics, an overview, and small islands that are always there.

### New

- **An overview.** While nothing is going on, the island opens with the time and the weather
  side by side, and a click on either goes to its page. Under *Look › Overview* you choose up
  to four cards, so it can just as well be the time and your song, a timer or your batteries.
- **Always there.** The time, the day, the weather or a battery can stay to the left and right
  of the island, on small islands of their own.
- **Next up.** The next song can wait on its own small island, with its cover and its colours,
  either all the time or shortly before the end. If the two islands are connected, the colours
  of both songs run into each other. Turn it on under *Player › Songs*. Once you connect
  Spotify there it knows your queue; without that it works while you play an album in order.
  Spotify only lets a few people in with the island's app so far. Until that changes you can
  use one of your own, and the settings take you there.
- **A big player to lean back with.** The new button at the bottom left of the player opens
  it up: a large cover with everything to control it on the left, and all of the lyrics on
  the right. Adlibs sit below their line in the colour of the song. Click a line to start
  from there, or scroll to read ahead. It stays open until you close it. How it opens and how
  large the lyrics are is up to you, under *Player › Open*, and it can have a shortcut.

  ![A large cover on the left, and all of the lyrics on the right](docs/big-player.webp)

- **Colours from above.** Under *Player › Colours* you can turn the colours of the song
  around, so that the black is at the bottom.

### Improved

- **Read ahead in fast songs.** On the small island the next line now waits right behind the
  one that's sung, and the words you've already heard make way for it sooner. You can also
  make the island wider than before, and all of that goes to the lyrics and adlibs.
- **See updates come in.** While a new version downloads, the island fills up in green from
  left to right. Then a small restart button waits beside it until you're ready.

### Fixed

- **Adlibs stop jumping.** Songs with adlibs have no bars beside their lyrics any more, so the
  words have that room. When another adlib follows soon, it's already there instead of the
  place closing and opening again.

## 0.3.2, 25 December 2026

Pages for songs, albums and artists, the weather, and settings with more room.

### New

- **Stars for rude words** in lyrics, if you like: the whole word, all but its first letter,
  or only its middle.
- **Pages for songs, albums and artists.** A new button in the player opens the page of the
  song: its streams on Spotify, release date, guests and album, and a description. Go on to
  the album and its songs, or to an artist with a banner and their most popular songs. One
  arrow takes you back, and every page links to where its numbers are from.

  ![The page of a song: streams, release date, album and artists](docs/song-page.webp)

- **The weather**, if you turn it on: now, the next hours and the next days, for where you
  are and up to eight places you name and put in order. It can sit on the small island and
  tell you before it rains. Your PC works out which town you're in, and only that is told to
  Open-Meteo, who make the forecast, unless you pick *Precise*.
- **See what you change.** Change a setting and the part of the island it's about opens for
  four seconds, or until you close it.
- **A way back.** Sliders, counters and dropdowns you changed have a small arrow beside them
  that brings back how they came. *General* resets all settings, *Privacy* deletes everything the island ever saved.
  Both ask once more.
- **Stay over full screen.** Under *Look › Hiding* you can pick apps the island stays on top
  of when they fill the screen, from those that run right now or by their file.

### Improved

- **Settings with room to breathe.** Each setting has a line of its own that says what it
  does, on larger pages that scroll. Dropdowns, counters and sliders replace the rows of
  tabs, and what doesn't matter right now is dimmed.
- **As many bars as you like.** Pick any number from 3 to 8 instead of few or many.
- **Your song in the preview.** The pages for the player and its lyrics now show the lyrics
  of the song that plays, when the island already has them.
- **Adlibs get their own spot.** On the small island they can take the place of the bars:
  they're already there, dimmed, and light up when they're called out behind the lyrics.
  Or leave them out, on the small island and in the player.
- **Names of songs that start right away.** When the lyrics begin before you could read
  what's playing, the name shows once on a small island beside them and leaves again.

### Fixed

- **The handle keeps to itself.** It only comes out when the pointer rests right at the lower
  edge, no longer while you're using a page.
- **The tabs show below a chat too.** They were missing on that page.

## 0.3.1, 25 December 2026

Shortcuts for everything, and a better throw.

### New

- **Shortcuts for everything.** *Settings › Shortcuts* has 30 things you can put on keys: the
  next song, a timer, the microphone, the window of the chat that needs you. It tells you
  when keys are already in use, or would get in the way of typing, other apps or Windows.

### Improved

- **Throwing it away feels right.** The island now moves as fast as your hand. Throw it hard
  and it splats, push it gently and it sinks into the edge. It never stays bent halfway any
  more. A small handle below the island shows where to take it.

### Fixed

- **Going along with you works.** With *Goes with you* the island kept hiding and coming back
  on the spot. Now it leaves one screen and comes out on the other.
- **Films stay undisturbed.** The island no longer comes out over a full-screen video when
  you click something on your other monitor.
- **The tabs stay in** when you open the island with the keyboard. And if you'd rather not
  see the dots either, pick *Nothing* for them under *Look*.

## 0.3.0, 25 December 2026

Lyrics word by word, two islands that join, and focus. Open source from now on.

### New

- **Open source under the MIT licence.** *Settings › Updates* shows it, along with the
  licences of everything the island uses.
- **Open it from the keyboard.** Win + Alt + I brings the island up wherever you are, and
  Tab, the arrows and Enter do the rest. Pick other keys under *Settings › Keyboard*. The
  settings work without a mouse now, too.
- **Lyrics that light up word by word**, like singing along. Or line by line, or one big
  word at a time. They go on the small island or in the player, and come from lrclib.net
  and Lastwave Lyrics with the real time of each word.
- **Put things where you want them.** Cover, title, lyrics, bars and time can swap places
  on the small island, which can be wider now. In the player you choose what's in the
  corner and at the bottom, and which side the cover is on.
- **Throw it away.** Take the island by its lower edge and throw it up: it splats against
  the edge of the screen and is gone. Rest the pointer up there and it pulls itself together.
- **Two islands, joined.** The second one can grow out of the first, with the song's colours
  flowing across. *Settings › Going on* has it.
- **More to choose:** covers as a record that turns, bars as dots or a line, your own accent
  colour, and what the wheel and the middle button do.
- **Focus.** 25 minutes of work, 5 of rest, and round again, with a longer break every
  fourth time. Type `focus 50 10` for your own rhythm.
- **The right size, in the right place.** Make the island larger or smaller, move it left
  or right along the top edge, or let it follow you from screen to screen.
- **The time and date.** They're there when nothing plays, and on the small island if you like.
- **Can't find it?** Start it again, and its settings open. *Start over* under *General*
  puts everything back to how it came.
- **It picks itself up.** Should something go wrong, the island comes back by itself and
  can show you what happened.

### Improved

- **New icon:** a coral pill with a cover and music bars, like the island while a song plays.
- **A tidier sidebar.** Everything about songs is under *Player* now.

### Fixed

- **Chats that were already running show up.** Claude Code and Codex are now listed as soon
  as they do something, even if the island started in the middle of their turn. Before, they
  stayed away until your next message.
- **Connected them with 0.1.0?** That connection couldn't show chats yet. The island now
  tells you, and a click adds what's missing.
- **The bars only hear your music.** A call or a game no longer moves them.

## 0.2.0, 24 December 2026

See what Claude Code and Codex are doing, with several things at once.

### New

- **See whose turn it is.** The island shows whether Claude Code and Codex are working,
  done or waiting for you. A page then opens with the answer, the time it took, the steps
  and the files that changed.

  ![Time, steps, files and lines of a chat](docs/turn.webp)

- **Several things at once.** Swipe between your music, timers, chats and scripts. A second
  island beside the first shows the next one, and *Going on* lists them all.
- **Hide it completely.** Is it covering your browser tabs? Push it up into the edge, and
  rest the pointer at the top of the screen to get it back. It still comes out when
  something needs you, unless you turn that off.
- **Connect your apps** while the island shows you around, or later in the settings.
- **A privacy page.** It says what the island looks at, what it saves and what goes over the
  internet.

### Improved

- **Calmer settings.** Pages fade into each other instead of flying in piece by piece.

## 0.1.0, 24 December 2026

The first version.

### New

- **Music:** cover, controls and progress for whatever plays, with bars that move to the
  sound and the colours of the cover flowing behind it. One click opens the song on Genius.
- **Shelf:** drop files on the island and drag them out where you need them. New
  screenshots land there too.
- **Timers and a stopwatch.** They get a small island of their own while music plays.
- **Controls:** volume for the PC and for each app, brightness, microphone, keeping the PC
  awake, and the batteries of Bluetooth devices.
- **Questions from Claude Code:** allow or deny right on the island.
- **Your own scripts.** They can show progress and ask things with the `island` command.
- **Make it yours:** look, movement, colours, buttons, and which apps may use it. A history
  shows who was on the island and what for.

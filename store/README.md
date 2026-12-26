# Handing it in at the Microsoft Store

You need a developer account from <https://storedeveloper.microsoft.com>.

## Once

1. In the [Partner Center](https://partner.microsoft.com/dashboard), make a new app of the
   kind *MSIX or PWA app* and reserve its name.
2. Open *Product identity* there. Put what it says into the variables of the repository on
   GitHub, under *Settings › Secrets and variables › Actions › Variables*. Nothing of it is
   secret.

   | Variable | In the Partner Center |
   | --- | --- |
   | `ISLAND_STORE_NAME` | Package/Identity/Name |
   | `ISLAND_STORE_PUBLISHER` | Package/Identity/Publisher |
   | `ISLAND_STORE_PUBLISHER_NAME` | Package/Properties/PublisherDisplayName |
   | `ISLAND_STORE_TITLE` | The name you reserved |

## For each version

Run the *Release* workflow, download `microsoft-store` from the bottom of the page of its
run, and upload the `Island.msix` in it as the package of a new submission.

## What to write there

**Category:** Utilities & tools

**Privacy policy:** <https://github.com/Bluejutzu/island/blob/main/PRIVACY.md>

**Support:** <https://github.com/Bluejutzu/island/issues/new/choose>

**Why it needs `runFullTrust`:**

> Island is a desktop app written in Rust with the Win32 API. It draws a window at the top
> edge of the screen, above others, that shows what is playing, timers, files and the
> progress of command line tools. That needs Win32 windows, drag and drop with other desktop
> apps, the volume of each app (Core Audio) and a command for the terminal, none of which
> work in an app container. It runs as the user, never asks for an administrator and installs
> no drivers or services.

**Short description:**

> Your music, timers, files and AI chats, in a small island at the top of the screen.

**Description:**

> Island is a dynamic island for Windows. It waits as a thin lip on the top edge of the
> screen, opens when you click it, and closes when you leave.
>
> • Music from any app that shows up in Windows' media controls, with bars that move to the
> sound and the colours of the cover behind it
> • A shelf for files: drop them on the island, drag them out where you need them
> • Timers and a stopwatch, in a small island of their own while music plays
> • Volume for each app, brightness, microphone and the batteries of Bluetooth devices
> • Whose turn it is in Claude Code and Codex, and what they want to do, with allow and deny
> right there
> • Progress and questions from your own scripts
>
> Nearly everything can be changed or turned off. If it's in the way, push it into the edge,
> and rest the pointer there to get it back.
>
> No account, no ads, no tracking. It's open source under the MIT licence.

**Pictures:** those in `docs` are too small for the Store, which wants at least 1366 × 768.
`python tools/pictures.py FOLDER --store TO` makes larger ones.

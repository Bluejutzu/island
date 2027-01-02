// What the island on these pages shows for an app, one scene after the other and then from the start.
// `name` and `mark` are of the app it's about. Without animations it's only the last one.

import { icon } from "./icons";
import type { Want } from "./island";
import { SONGS } from "./songs";

export interface Scene {
  want: Want;
  /** In seconds. */
  lasts: number;
  /** The keys below it are pressed. */
  pressed?: boolean;
}

export function preview(shows: string, name: string, mark: string, colour: string, song = 0): Scene[] {
  const one = (want: Want): Scene[] => [{ want, lasts: Infinity }];
  const note = (text: string, more = {}): Want => ({ view: "note", note: { icon: "", mark, text, colour, ...more } });
  switch (shows) {
    case "song":
      return one({ view: "music", song: SONGS[song % SONGS.length], badge: mark, volume: 0.6 });
    case "next":
      // once more for the other song, so that it goes round
      return SONGS.flatMap((song, i) => {
        const next = SONGS[(i + 1) % SONGS.length];
        return [
          { want: { view: "song", song }, lasts: 1.6 },
          { want: { view: "song", song, side: "next", next }, lasts: 3.4 },
        ];
      });
    case "keys": {
      const song: Want = { view: "song", song: SONGS[0] };
      const liked: Want = { view: "note", note: { icon: "", mark: icon("tick", 18), text: "On your liked songs", colour: "#5fd38a" } };
      return [
        { want: song, lasts: 1.8 },
        { want: song, lasts: 0.35, pressed: true },
        { want: liked, lasts: 2.6 },
      ];
    }
    case "meeting":
      return one(note("Standup in 5 min", { button: "Join" }));
    case "checks":
      return one(note("Checks passed", { from: "island" }));
    case "github":
      return [
        ["Sam pushed to main", "commits/main"],
        ["Kim wants your review", "pulls"],
        ["Checks failed on main", "actions"],
      ].map(([t, page]) => ({ want: note(t, { from: "island", link: `https://github.com/Bluejutzu/island/${page}` }), lasts: 2.4 }));
    case "gitlab":
      return ["Waits for your review", "You were mentioned", "Checks failed"].map((t) => ({ want: note(`${t} · Winter hours`, { from: "harbour" }), lasts: 2.4 }));
    case "review":
      return one(note("Waits for your review · Winter hours", { from: "harbour" }));
    case "records":
      return one(note("Recording", { end: "12:04" }));
    case "live":
      return one(note("You’re live", { end: "1:32:10" }));
    case "golive":
      return one(note("Live now · Harbour · Chess"));
    case "streams":
      return ["Harbour · Chess", "Quay · Just Chatting", "Lighthouse · Music"].map((t) => ({ want: note(t), lasts: 2.4 }));
    case "saved":
      return one(note("Recording saved · trailer.mkv"));
    case "ntfy":
      return ["Backup is done", "Door · Someone rang", "Server · The disk is nearly full"].map((t) => ({ want: note(t), lasts: 2.4 }));
    case "home":
      return ["Kitchen · 21.5 °C", "Front door · Locked", "Washing machine · 12 min"].map((t) => ({ want: note(t), lasts: 2.4 }));
    case "washing":
      return one(note("Washing · It’s done"));
    case "asks":
      return one({
        view: "asks",
        ask: { title: `${name} wants to run a command`, detail: "npm test -- --run cart", answers: ["Allow", "Deny", "In the terminal"], mark, colour },
      });
    case "works":
      return one(note("Runs npm test", { end: "0:41", ring: 0.6 }));
    case "done":
      return one(note(`${name} is done`));
    case "waits":
      return one(note(`${name} waits for you`));
  }
  return one({ view: "rest" });
}

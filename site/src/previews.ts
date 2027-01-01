// What the island on these pages shows for an app. `name` and `mark` are of the app it's about.

import type { Want } from "./island";
import { SONGS } from "./songs";

export function preview(shows: string, name: string, mark: string, colour: string, song = 0): Want {
  const note = (text: string, more = {}): Want => ({ view: "note", note: { icon: "", mark, text, colour, ...more } });
  switch (shows) {
    case "song":
      return { view: "music", song: SONGS[song % SONGS.length], badge: mark, volume: 0.6 };
    case "meeting":
      return note("Standup in 5 min", { button: "Join" });
    case "checks":
      return note("Checks passed on #128");
    case "asks":
      return {
        view: "asks",
        ask: { title: `${name} wants to run a command`, detail: "npm test -- --run cart", answers: ["Allow", "Deny", "In the terminal"], mark, colour },
      };
    case "works":
      return note("Runs npm test", { end: "0:41", ring: 0.6 });
    case "done":
      return note(`${name} is done`);
    case "waits":
      return note(`${name} waits for you`);
  }
  return { view: "rest" };
}

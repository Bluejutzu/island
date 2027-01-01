// The songs on the page about music, all free to use if you say who made them. What's in
// public/songs comes from ../../tools/songs.py.

export interface Track {
  file: string;
  title: string;
  url: string;
  by: string;
  home: string;
  licence: "by/3.0" | "by/4.0";
  /** Where it gets going, and where it's over, in seconds. */
  from: number;
  till: number;
}

export const TRACKS: Track[] = [
  {
    file: "night-owl",
    title: "Night Owl",
    url: "https://freemusicarchive.org/music/Broke_For_Free/Directionless_EP/Broke_For_Free_-_Directionless_EP_-_01_Night_Owl/",
    by: "Broke For Free",
    home: "https://brokeforfree.bandcamp.com",
    licence: "by/3.0",
    from: 59,
    till: 189,
  },
  {
    file: "enthusiast",
    title: "Enthusiast",
    url: "https://freemusicarchive.org/music/Tours/Enthusiast/Tours_-_Enthusiast/",
    by: "Tours",
    home: "https://freemusicarchive.org/music/Tours/",
    licence: "by/3.0",
    from: 11,
    till: 158,
  },
  {
    file: "california-lullabye",
    title: "California Lullabye",
    url: "https://freemusicarchive.org/music/Josh_Woodward/The_Beautiful_Machine/JoshWoodward-TBM-01-CaliforniaLullabye/",
    by: "Josh Woodward",
    home: "https://www.joshwoodward.com/",
    licence: "by/4.0",
    from: 43,
    till: 244,
  },
];

// the same as in ../../tools/songs.py
export const BARS = 22;
export const A_SECOND = 15;

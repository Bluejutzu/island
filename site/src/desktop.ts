// What's on the screen in the room: its icons and its taskbar. Only to look at.

import { icon } from "./icons";

const svg = (body: string) => `<svg viewBox="0 0 48 48" aria-hidden="true">${body}</svg>`;
const SUNSET = `url("data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 260" preserveAspectRatio="xMidYMid slice"><defs><linearGradient id="a" x2="0" y2="1"><stop stop-color="#5b7fc7"/><stop offset=".55" stop-color="#f7b08a"/><stop offset="1" stop-color="#ffd9a8"/></linearGradient></defs><path fill="url(#a)" d="M0 0h400v170H0z"/><circle cx="270" cy="140" r="24" fill="#fff4d6"/><path fill="#2c6f86" d="M0 165h400v60H0z"/><path fill="#7fb8bd" d="M0 215q60-14 130 0t150 0 120-2v20H0z"/><path fill="#ecc99a" d="M0 226q90-16 180 0t220-4v40H0z"/></svg>',
)}") center/cover`;

const APPS = {
  bin: [
    "Recycle Bin",
    svg(
      '<path d="M10 13h28l-3 29a3 3 0 0 1-3 2.6H16A3 3 0 0 1 13 42z" fill="#dfeaf3" fill-opacity=".92"/><path d="M8.500 10.500h31v4h-31z" fill="#b9cddd" /><path d="m19 24 5-6 5 6m-10 9h10M24 18v15" fill="none" stroke="#2f7fd1" stroke-width="2.600" stroke-linecap="round" stroke-linejoin="round"/>',
    ),
  ],
  harp: [
    "Harp",
    svg(
      '<rect x="3" y="3" width="42" height="42" rx="11" fill="#1f4f4a"/><path d="M14 11v26M14 11c5 9 16 4 21 11-2 9-11 13-21 15" fill="none" stroke="#f3e2c0" stroke-width="3" stroke-linejoin="round" stroke-linecap="round"/><path d="M19.500 17v17M25 18.500V31M30 20v7" stroke="#8fd6bd" stroke-width="1.800" stroke-linecap="round"/>',
    ),
  ],
  terminal: [
    "Terminal",
    svg(
      '<rect x="3" y="6" width="42" height="36" rx="6" fill="#24262b"/><path d="M3 12a6 6 0 0 1 6-6h30a6 6 0 0 1 6 6v2H3z" fill="#565b66"/><path d="m12 22 6 5-6 5M22 33h11" fill="none" stroke="#fff" stroke-width="2.800" stroke-linecap="round" stroke-linejoin="round"/>',
    ),
  ],
  photo: ["beach.webp", `<b class="shot" style='background:${SUNSET}'></b>`],
  pdf: [
    "Invoice.pdf",
    svg(
      '<path d="M10 4h20l9 9v28a3 3 0 0 1-3 3H10a3 3 0 0 1-3-3V7a3 3 0 0 1 3-3z" fill="#f8fafc"/><path d="M30 4v6a3 3 0 0 0 3 3h6z" fill="#d7dbe2"/><rect x="3" y="24" width="27" height="13" rx="3" fill="#d9403a"/><path d="M8 34v-7h2.500a2 2 0 0 1 0 4H8m7 3v-7h1.500a3.500 3.500 0 0 1 0 7zm8 0v-7h4m-4 3.500h3" fill="none" stroke="#fff" stroke-width="1.500"/>',
    ),
  ],
};

export function furnish(screen: HTMLElement) {
  const q = (s: string) => screen.querySelector<HTMLElement>(s)!;
  q(".icons").innerHTML = Object.values(APPS)
    .map(([name, look]) => `<div class="app">${look}<span>${name}</span></div>`)
    .join("");
  const start = `<svg class="start" viewBox="0 0 22 22"><path d="M1 1h9.400v9.400H1zM11.600 1H21v9.400h-9.400zM1 11.600h9.400V21H1zM11.600 11.600H21V21h-9.400z"/></svg>`;
  q(".bar-apps").innerHTML = [start, APPS.harp[1], APPS.terminal[1]].map((look) => `<div>${look}</div>`).join("");
  q(".tray").innerHTML =
    `<img src="/icon.svg" alt=""><span>${icon("wifi", 16)}${icon("speaker", 16)}${icon("battery", 18)}</span><span class="clock"></span>`;
  const tell = () => {
    const now = new Date();
    q(".clock").textContent = `${now.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" })}\n${now.toLocaleDateString("en-GB")}`;
  };
  tell();
  setInterval(tell, 5000);
}

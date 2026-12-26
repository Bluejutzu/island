import "@fontsource-variable/geist";
import "@fontsource-variable/parkinsans";
import "./style.css";
import "./pages.css";

// marks the part you're reading
const links = [...document.querySelectorAll<HTMLAnchorElement>(".on-page a")];
const parts = links.map((a) => document.getElementById(a.hash.slice(1))!);
function mark() {
  let at = 0;
  parts.forEach((p, i) => p.getBoundingClientRect().top < innerHeight * 0.4 && (at = i));
  links.forEach((a, i) => (i === at ? a.setAttribute("aria-current", "true") : a.removeAttribute("aria-current")));
}
if (links.length) {
  addEventListener("scroll", mark, { passive: true });
  mark();
}

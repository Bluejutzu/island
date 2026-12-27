import { Readable } from "node:stream";
import { defineConfig, type Connect } from "vite";
import { GET } from "./api/setup.ts";
import { changelog } from "./changelog/changelog.ts";
import { legal } from "./legal/legal.ts";
import { icon } from "./src/icons.ts";

// what Vercel does by itself: call the function, and find /download without a slash at the end
const serve = (all: Connect.Server) => {
  all.use("/api/setup", async (_, res) => {
    const r = await GET();
    res.writeHead(r.status, Object.fromEntries(r.headers));
    Readable.fromWeb(r.body as never).pipe(res);
  });
  all.use((req, _, next) => {
    req.url = req.url!.replace(/^\/(download|changelog|legal\/\w+)(?=$|\?)/, "/$1/");
    next();
  });
};

const GITHUB = `<a class="github" href="https://github.com/Bluejutzu/island" aria-label="Source on GitHub" title="Source on GitHub">${icon("github", 22)}</a>`;

export default defineConfig({
  appType: "mpa",
  plugins: [
    {
      name: "island-site",
      configureServer: (s) => serve(s.middlewares),
      configurePreviewServer: (s) => serve(s.middlewares),
      transformIndexHtml: {
        order: "pre",
        handler: (html) =>
          html
            .replaceAll("<!-- github -->", GITHUB)
            .replace(/<!-- (privacy|licence|credits|changelog) -->/, (_, k) => (k === "changelog" ? changelog() : legal(k))),
      },
    },
  ],
  build: {
    rolldownOptions: {
      input: ["index.html", "download/index.html", "changelog/index.html", "legal/privacy/index.html", "legal/licence/index.html", "legal/credits/index.html"],
    },
  },
});

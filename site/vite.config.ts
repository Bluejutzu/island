import { Readable } from "node:stream";
import { defineConfig, type Connect } from "vite";
import { GET } from "./api/setup.ts";
import { app, apps, footer, music, thanks } from "./app/apps.ts";
import { changelog } from "./changelog/changelog.ts";
import { legal } from "./legal/legal.ts";
import { icon } from "./src/icons.ts";

// what Vercel does: call the function, find /download without a slash at the end, and take /auth for /app
const serve = (all: Connect.Server) => {
  all.use("/api/setup", async (_, res) => {
    const r = await GET();
    res.writeHead(r.status, Object.fromEntries(r.headers));
    Readable.fromWeb(r.body as never).pipe(res);
  });
  all.use((req, _, next) => {
    req.url = req.url!.replace(/^\/auth(?=\/)/, "/app").replace(/^\/(download|changelog|thank-you|apps|music|legal\/\w+|app\/[\w-]+)(?=$|\?)/, "/$1/");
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
            .replace("<!-- footer -->", footer)
            .replaceAll("<!-- github -->", GITHUB)
            .replace(/<!-- app ([\w-]+) -->/, (_, k) => app(k))
            .replace("<!-- thank-you -->", thanks)
            .replace("<!-- apps -->", apps)
            .replace("<!-- music -->", music)
            .replace(/<!-- (privacy|licence|credits|changelog) -->/, (_, k) => (k === "changelog" ? changelog() : legal(k))),
      },
    },
  ],
  build: {
    rolldownOptions: {
      input: [
        "index.html",
        "download/index.html",
        "changelog/index.html",
        "legal/privacy/index.html",
        "legal/licence/index.html",
        "legal/credits/index.html",
        "thank-you/index.html",
        "apps/index.html",
        "music/index.html",
        "app/spotify/index.html",
        "app/google-calendar/index.html",
        "app/microsoft/index.html",
        "app/github/index.html",
        "app/gitlab/index.html",
        "app/obs/index.html",
        "app/twitch/index.html",
        "app/ntfy/index.html",
        "app/home-assistant/index.html",
        "app/claude/index.html",
        "app/codex/index.html",
        "app/copilot/index.html",
      ],
    },
  },
});

// Keeps the encrypted backups of islands. It can't open them, and doesn't know whose they are:
// an island only shows a secret made from its recovery key, and a hash of that is the name here.

export type Env = { BACKUPS: R2Bucket; READS: RateLimit; WRITES: RateLimit }

/** The same number is in src/win/program/cloud.rs. */
const MOST = 20_000_000
const KINDS = ["island backup 1\n", "island key 1\n"]

const say = (status: number, words = "") =>
  new Response(words, {
    status,
    headers: { "cache-control": "no-store", "content-type": "text/plain", "x-content-type-options": "nosniff" },
  })

async function nameOf(request: Request) {
  const secret = /^Bearer ([0-9a-f]{64})$/.exec(request.headers.get("authorization") ?? "")?.[1]
  if (!secret) return
  const hash = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(secret))
  return [...new Uint8Array(hash)].map((b) => b.toString(16).padStart(2, "0")).join("")
}

function isOurs(all: ArrayBuffer) {
  const start = new TextDecoder().decode(all.slice(0, 20))
  return KINDS.some((kind) => start.startsWith(kind))
}

/** Only goes on if what's there is still what the island thinks it is. */
function condition(request: Request): R2Conditional | undefined {
  const same = request.headers.get("if-match")?.replaceAll('"', "")
  if (same) return { etagMatches: same }
  if (request.headers.get("if-none-match") === "*") return { etagDoesNotMatch: "*" }
}

async function save(request: Request, env: Env, name: string) {
  if (Number(request.headers.get("content-length") ?? 0) > MOST) return say(413)
  const all = await request.arrayBuffer()
  if (all.byteLength > MOST) return say(413)
  if (!isOurs(all)) return say(400)
  const saved = await env.BACKUPS.put(name, all, { onlyIf: condition(request) })
  return saved ? say(200, saved.etag) : say(412)
}

export default {
  async fetch(request, env) {
    const { pathname } = new URL(request.url)
    const reads = request.method === "GET"
    if (pathname === "/" && reads) return Response.redirect("https://islandapp.dev", 302)
    if (pathname !== "/v1/backup" && !(pathname === "/v1/version" && reads)) return say(404)

    const ip = request.headers.get("cf-connecting-ip") ?? ""
    const { success } = await (reads ? env.READS : env.WRITES).limit({ key: ip })
    if (!success) return say(429)
    const name = await nameOf(request)
    if (!name) return say(401)

    if (pathname === "/v1/version") {
      const there = await env.BACKUPS.head(name)
      return there ? say(200, there.etag) : say(404)
    }
    switch (request.method) {
      case "GET": {
        const there = await env.BACKUPS.get(name)
        return there
          ? new Response(there.body, {
              headers: { "cache-control": "no-store", "content-type": "application/octet-stream" },
            })
          : say(404)
      }
      case "PUT":
        return save(request, env, name)
      case "DELETE":
        await env.BACKUPS.delete(name)
        return say(200)
      default:
        return say(405)
    }
  },
} satisfies ExportedHandler<Env>

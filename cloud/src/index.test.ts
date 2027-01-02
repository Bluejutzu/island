import { beforeEach, expect, test } from "bun:test"
import cloud, { type Env } from "./index.ts"

const kept = new Map<string, { all: ArrayBuffer; etag: string }>()
let count = 0
let free = true

const BACKUPS = {
  async head(name: string) {
    return kept.get(name) ?? null
  },
  async get(name: string) {
    const there = kept.get(name)
    return there ? { ...there, body: there.all } : null
  },
  async put(name: string, all: ArrayBuffer, { onlyIf }: { onlyIf?: R2Conditional }) {
    const now = kept.get(name)?.etag
    if (onlyIf?.etagMatches && onlyIf.etagMatches !== now) return null
    if (onlyIf?.etagDoesNotMatch === "*" && now) return null
    const saved = { all, etag: `v${++count}` }
    kept.set(name, saved)
    return saved
  },
  async delete(name: string) {
    kept.delete(name)
  },
}
const limit = { limit: async () => ({ success: free }) }
const env = { BACKUPS, READS: limit, WRITES: limit } as unknown as Env

const ask = (method: string, secret = "ab".repeat(32), body?: string, headers = {}, path = "backup") =>
  cloud.fetch(
    new Request(`https://cloud.islandapp.dev/v1/${path}`, {
      method,
      body,
      headers: { authorization: `Bearer ${secret}`, ...headers },
    }) as never,
    env,
  )

const FILE = "island backup 1\n\nlocked"

beforeEach(() => {
  kept.clear()
  free = true
})

test("only whoever has the secret gets it back", async () => {
  expect((await ask("GET")).status).toBe(404)
  expect((await ask("PUT", undefined, FILE)).status).toBe(200)
  expect(await (await ask("GET")).text()).toBe(FILE)
  expect((await ask("GET", "cd".repeat(32))).status).toBe(404)
  expect((await ask("GET", "../secret")).status).toBe(401)
  expect([...kept.keys()][0]).not.toContain("abab")
  await ask("DELETE", "cd".repeat(32))
  expect(kept.size).toBe(1)
  expect((await ask("DELETE")).status).toBe(200)
  expect(kept.size).toBe(0)
})

test("another PC isn't written over", async () => {
  const fresh = { "if-none-match": "*" }
  const first = await (await ask("PUT", undefined, FILE, fresh)).text()
  expect((await ask("PUT", undefined, FILE, fresh)).status).toBe(412)
  const second = await (await ask("PUT", undefined, FILE, { "if-match": `"${first}"` })).text()
  expect((await ask("PUT", undefined, FILE, { "if-match": `"${first}"` })).status).toBe(412)
  expect(await (await ask("GET", undefined, undefined, {}, "version")).text()).toBe(second)
})

test("it only takes what an island sends", async () => {
  expect((await ask("PUT", undefined, "a film")).status).toBe(400)
  expect((await ask("PUT", undefined, FILE + "x".repeat(20_000_000))).status).toBe(413)
  expect((await ask("POST", undefined, FILE)).status).toBe(405)
  expect((await ask("PUT", undefined, FILE, {}, "version")).status).toBe(404)
  free = false
  expect((await ask("GET")).status).toBe(429)
  expect(kept.size).toBe(0)
})

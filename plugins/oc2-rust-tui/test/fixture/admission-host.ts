import assert from "node:assert/strict"
import { EventEmitter } from "node:events"
import { appendFileSync, existsSync, readFileSync, readlinkSync, writeSync } from "node:fs"
import { OpenCode } from "@opencode/client/promise"
import plugin from "/opt/package/src/tui.ts"

const [baseUrl, log, initialSession] = Bun.argv.slice(2)
const releaseAck = log.replace(/\.jsonl$/, ".release-ack")
const record = (type: string, fields = {}) => appendFileSync(log, JSON.stringify({ type, ...fields }) + "\n")
const output = (text: string) => writeSync(1, text)
const location = { directory: process.cwd() }
assert(process.stdin.isTTY && process.stdout.isTTY && process.stderr.isTTY)

let prompts = 0
const client = OpenCode.make({
  baseUrl,
  headers: { authorization: `Basic ${Buffer.from(`opencode:${process.env.OPENCODE_PASSWORD}`).toString("base64")}` },
  async fetch(url, init) {
    const method = init?.method
    const path = new URL(url).pathname
    record("http-start", { method, path })
    const prompt = method === "POST" && /^\/api\/session\/[^/]+\/prompt$/.test(path) ? ++prompts : 0
    const response = await fetch(url, init)
    record("http", { method, path, status: response.status })
    if (prompt && response.ok) {
      // Receive the complete real response before withholding it from the
      // production client. Leave unrelated HTTP requests and SSE unblocked.
      const { data } = await response.clone().json()
      assert.equal(typeof data.id, "string")
      if (prompt === 1) {
        record("ack-held", { path, id: data.id })
        while (!existsSync(releaseAck)) {
          init?.signal?.throwIfAborted()
          await Bun.sleep(10)
        }
        init?.signal?.throwIfAborted()
      }
      record("ack-released", { id: data.id })
    }
    return response
  },
})

const stty = (...args: string[]) => {
  const result = Bun.spawnSync(["/usr/bin/stty", ...args], { stdin: "inherit", stdout: "pipe" })
  assert.equal(result.exitCode, 0)
  return result.stdout.toString().trim()
}
const original = stty("-g")
const children = () => readFileSync(`/proc/self/task/${process.pid}/children`, "utf8").trim().split(/\s+/).filter(Boolean)
let childPID: string | undefined
function assertJoined() {
  assert(childPID && !children().includes(childPID) && !existsSync(`/proc/${childPID}`), "bridge child still exists")
}
const renderer = Object.assign(new EventEmitter(), {
  controlState: "running",
  isDestroyed: false,
  async suspend() {
    assert.equal(renderer.controlState, "running")
    const pids = children()
    assert.equal(pids.length, 1)
    childPID = pids[0]
    assert.equal(readlinkSync(`/proc/${childPID}/exe`), "/opt/oc2")
    assert(readFileSync(`/proc/${childPID}/cmdline`, "utf8").split("\0").includes("__opencode-tui"))
    stty(original)
    output("\x1b[?1049l\x1b[?25h")
    renderer.controlState = "explicit_suspended"
    record("suspend", { pid: childPID })
  },
  async resume() {
    assert.equal(renderer.controlState, "explicit_suspended")
    assertJoined()
    stty("raw", "-echo")
    output("\x1b[?1049h\x1b[?25h\x1b[HFixture host resumed.\r\n")
    renderer.controlState = "running"
    record("resume")
  },
})
let shuttingDown = false
const hooks = new Set<() => Promise<void>>()
const lifecycle = {
  get shuttingDown() { return shuttingDown },
  onShutdown(hook: () => Promise<void>) {
    assert(!shuttingDown)
    hooks.add(hook)
    return () => hooks.delete(hook)
  },
}

const stop = Promise.withResolvers<void>()
process.on("SIGTERM", () => stop.resolve())
const observer = new AbortController()
const observations = (async () => {
  for await (const event of client.event.subscribe({ signal: observer.signal })) {
    switch (event.type) {
      case "session.created":
      case "session.execution.succeeded":
        record("event", { event: event.type, sessionID: event.data.sessionID })
        break
      case "session.inbox.enqueued":
      case "session.inbox.delivered":
        record("event", { event: event.type, sessionID: event.data.sessionID, inboxID: event.data.inboxID })
        break
    }
  }
})()
try {
  stty("raw", "-echo")
  output("\x1b[?1049h\x1b[?25h")
  const cleanup = await plugin.setup({
    lifecycle, client, location, renderer,
    data: {
      location: { default: () => location },
      session: { message: { get: () => { throw new Error("unexpected cached-message read") } } },
    },
    ui: {
      toast: { show: (toast) => record("toast", { toast }) },
      router: {
        current: () => initialSession ? { type: "session", sessionID: initialSession } : { type: "home" },
        navigate: (route) => { assertJoined(); record("navigate", { route }) },
      },
    },
  })
  assert(cleanup, "production plugin did not activate")
  await stop.promise
  shuttingDown = true
  record("shutdown", { children: children(), hooks: hooks.size })
  for (const hook of hooks) await hook()
  await cleanup()
  assertJoined()
} finally {
  observer.abort()
  renderer.isDestroyed = true
  renderer.emit("destroy")
  output("\x1b[?1049l\x1b[?25h")
  stty(original)
  record("released")
  await observations
}

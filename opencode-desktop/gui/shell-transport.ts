import type { Target } from "./shared"

export type ShellOptions = {
  origin: string
  configured: boolean
  inApp: boolean
  notifications: boolean
  serverKey?: string
  problem: string
}

/** A request passed to the OpenCode Http service. */
export type HttpRequest = {
  url: string
  method?: "GET" | "POST"
  headers?: Record<string, string>
  body?: string
  json?: unknown
  timeout?: number
}

/** The parts of an OpenCode HttpResponse this transport reads. */
export type HttpResponse = any

export type TransportDeps = {
  origin: string
  configured: boolean
  problem: string
  inApp: boolean
  http: { FetchAsync(req: HttpRequest): Promise<HttpResponse> } | undefined
  system?: { OpenExternal(url: string): void } | undefined
  browser?: {
    Available?(): boolean
    OpenAsync?(spec: { sessionId?: string; url: string }): Promise<unknown>
  } | undefined
  sessions?: { Routed?(): { id: string } | null | undefined } | undefined
}

export type Transport = {
  get(path: string): Promise<unknown>
  post(path: string, json: Record<string, unknown>): Promise<unknown>
  path(kind: "chat" | "prompt" | "diff" | "act", target: Target): string
  openWeb(target?: Target): void
}

const CONTROL = /[\x00-\x1f\x7f]/
const BAD_PERCENT = /%(?![0-9A-Fa-f]{2})/
const HOST_LABEL = /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/
const QUERY_KEY = /^[A-Za-z0-9_.-]+$/
const QUERY_VALUE = /^(?:[A-Za-z0-9._~!,+:@-]|%[0-9A-Fa-f]{2})*$/

const GET_KINDS = new Set(["chat", "prompt", "diff", "screen", "tour"])
const ACT_ACTIONS = new Set([
  "tell",
  "now",
  "reply",
  "answer",
  "accept",
  "drop",
  "start",
  "resume",
  "tour",
  "go",
  "up",
  "handoff",
  "comment",
  "uncomment",
  "send",
  "place",
])
const CHIEF_ACTIONS = new Set(["tell", "now", "answer", "start", "hold", "release"])

/** Normalize a configured HTTPS tailnet origin, or return "" when invalid. */
export function normalizeOrigin(value: unknown): string {
  if (typeof value !== "string" || value.length === 0) return ""
  if (/[\s\\]/.test(value) || CONTROL.test(value)) return ""
  let text = value
  if (text.endsWith("/")) text = text.slice(0, -1)
  if (!/^https:\/\//i.test(text)) return ""
  const rest = text.slice("https://".length)
  if (!rest || /[/?#@\\]/.test(rest)) return ""

  const colon = rest.indexOf(":")
  let host = rest
  let port: string | undefined
  if (colon >= 0) {
    host = rest.slice(0, colon)
    const rawPort = rest.slice(colon + 1)
    if (!rawPort || rawPort.includes(":") || !/^\d{1,5}$/.test(rawPort)) return ""
    const number = Number(rawPort)
    if (!Number.isInteger(number) || number < 1 || number > 65535) return ""
    port = String(number)
  }
  if (!host || host.length > 253) return ""
  const lower = host.toLowerCase()
  if (!lower.endsWith(".ts.net")) return ""
  const labels = lower.split(".")
  // Need at least one tailnet machine label before "ts.net".
  if (labels.length < 3) return ""
  for (const label of labels) {
    if (!HOST_LABEL.test(label)) return ""
  }
  if (labels[labels.length - 2] !== "ts" || labels[labels.length - 1] !== "net") return ""
  return port === undefined ? `https://${lower}` : `https://${lower}:${port}`
}

/** Read the plugin's configured options, with defaults and a helpful problem. */
export function parseOptions(raw: Readonly<Record<string, unknown>>): ShellOptions {
  const options: Record<string, unknown> =
    raw && typeof raw === "object" && !Array.isArray(raw) ? (raw as Record<string, unknown>) : {}
  const rawOrigin = options.origin
  const origin = normalizeOrigin(rawOrigin)
  let problem = ""
  if (!origin) {
    const missing =
      rawOrigin === undefined ||
      rawOrigin === null ||
      (typeof rawOrigin === "string" && rawOrigin.trim().length === 0)
    problem = missing
      ? 'Bullpen origin is not configured. Set the "origin" option to your tailnet HTTPS origin, like https://box.tail1234.ts.net.'
      : 'Invalid Bullpen origin option. Set "origin" to an HTTPS *.ts.net tailnet origin like https://box.tail1234.ts.net, with no userinfo, path, query, fragment, or whitespace.'
  }
  const parsed: ShellOptions = {
    origin,
    configured: origin.length > 0,
    inApp: options.inApp === true,
    notifications: options.notifications === true,
    problem,
  }
  if (typeof options.serverKey === "string") {
    const key = options.serverKey.trim()
    if (key.length > 0) parsed.serverKey = key
  }
  return parsed
}

/** Relative API path for an agent/task target, with encoded segments. */
export function targetPath(kind: "chat" | "prompt" | "diff" | "act", target: Target): string {
  if (kind !== "chat" && kind !== "prompt" && kind !== "diff" && kind !== "act") {
    throw new Error("Invalid Bullpen API path kind")
  }
  if (!target || typeof target !== "object") throw new Error("Invalid Bullpen target")
  return `/api/${kind}/${encodeURIComponent(String(target.repo))}/${encodeURIComponent(String(target.id))}`
}

function validateQuery(query: string): void {
  if (query.length === 0 || query.includes("?")) {
    throw new Error("Invalid Bullpen API path query")
  }
  for (const pair of query.split("&")) {
    if (!pair) throw new Error("Invalid Bullpen API path query")
    const eq = pair.indexOf("=")
    if (eq <= 0) throw new Error("Invalid Bullpen API path query")
    const key = pair.slice(0, eq)
    const value = pair.slice(eq + 1)
    if (!QUERY_KEY.test(key) || !QUERY_VALUE.test(value)) {
      throw new Error("Invalid Bullpen API path query")
    }
    if (value.indexOf("%") >= 0) {
      let decoded: string
      try {
        decoded = decodeURIComponent(value)
      } catch {
        throw new Error("Invalid Bullpen API path query")
      }
      if (CONTROL.test(decoded) || decoded.includes("\\") || decoded.includes("#")) {
        throw new Error("Invalid Bullpen API path query")
      }
    }
  }
}

/** Validate that a path is one of the required Bullpen API paths for a method. */
export function validateApiPath(method: "GET" | "POST", path: string): string {
  if (method !== "GET" && method !== "POST") {
    throw new Error("Invalid Bullpen API method")
  }
  if (typeof path !== "string" || path.length === 0) {
    throw new Error("Invalid Bullpen API path: empty path")
  }
  if (!path.startsWith("/") || path.startsWith("//") || path.includes("//")) {
    throw new Error("Invalid Bullpen API path: must be a relative path")
  }
  if (path.includes("\\") || path.includes("#") || CONTROL.test(path) || /\s/.test(path)) {
    throw new Error("Invalid Bullpen API path: unsafe character")
  }
  if (BAD_PERCENT.test(path)) {
    throw new Error("Invalid Bullpen API path: malformed percent encoding")
  }

  const q = path.indexOf("?")
  let pathname = path
  if (q >= 0) {
    if (method === "POST") {
      throw new Error("Invalid Bullpen API path: query strings are not allowed on POST")
    }
    pathname = path.slice(0, q)
    validateQuery(path.slice(q + 1))
  }
  if (!pathname.startsWith("/api/")) {
    throw new Error("Invalid Bullpen API path: not a Bullpen API path")
  }
  if (pathname.endsWith("/")) {
    throw new Error("Invalid Bullpen API path: empty segment")
  }

  const rawSegments = pathname.slice(1).split("/")
  const segments: string[] = []
  for (const raw of rawSegments) {
    if (!raw) throw new Error("Invalid Bullpen API path: empty segment")
    let decoded: string
    try {
      decoded = decodeURIComponent(raw)
    } catch {
      throw new Error("Invalid Bullpen API path: malformed percent encoding")
    }
    if (
      decoded === "." ||
      decoded === ".." ||
      decoded.includes("/") ||
      decoded.includes("\\") ||
      CONTROL.test(decoded)
    ) {
      throw new Error("Invalid Bullpen API path: unsafe path segment")
    }
    segments.push(decoded)
  }
  if (segments[0] !== "api") {
    throw new Error("Invalid Bullpen API path: not a Bullpen API path")
  }

  if (method === "GET") {
    if (segments.length === 2 && (segments[1] === "fleet" || segments[1] === "mission")) return path
    if (
      segments.length === 3 &&
      segments[1] === "chief" &&
      (segments[2] === "log" || segments[2] === "asks")
    ) {
      return path
    }
    if (
      segments.length === 3 &&
      segments[2] === "chief" &&
      (segments[1] === "chat" || segments[1] === "screen" || segments[1] === "prompt")
    ) {
      return path
    }
    if (segments.length === 4 && GET_KINDS.has(segments[1])) return path
    throw new Error("Invalid Bullpen API path: path is not allowed")
  }

  if (segments.length === 3 && segments[1] === "mission" && segments[2] === "check") return path
  if (
    segments.length === 4 &&
    segments[1] === "act" &&
    segments[2] === "chief" &&
    CHIEF_ACTIONS.has(segments[3])
  ) {
    return path
  }
  if (
    segments.length === 6 &&
    segments[1] === "act" &&
    segments[2] === "chief" &&
    segments[3] === "asks" &&
    (segments[5] === "yes" || segments[5] === "no")
  ) {
    return path
  }
  if (segments.length === 4 && segments[1] === "limit" && segments[3] === "clear") return path
  if (segments.length === 5 && segments[1] === "act" && ACT_ACTIONS.has(segments[4])) return path
  if (
    segments.length === 5 &&
    segments[1] === "later" &&
    (segments[4] === "keep" || segments[4] === "drop")
  ) {
    return path
  }
  throw new Error("Invalid Bullpen API path: path is not allowed")
}

/** The configured Bullpen web Mission URL. */
export function missionUrl(origin: string): string {
  return `${origin}/#mission`
}

/** The configured Bullpen web URL for a target (or Mission with no target). */
export function targetWebUrl(origin: string, target?: Target): string {
  if (!target) return missionUrl(origin)
  const base = `${origin}/#${encodeURIComponent(String(target.repo))}/${encodeURIComponent(String(target.id))}`
  return target.who === "reviewer" ? `${base}/reviewer` : base
}

function messageOf(error: unknown): string {
  if (error instanceof Error && error.message) return error.message
  if (typeof error === "string" && error) return error
  return ""
}

function responseStatus(res: HttpResponse): { present: boolean; value: number } {
  if (res && typeof res === "object" && typeof res.status === "number" && Number.isFinite(res.status)) {
    return { present: true, value: res.status }
  }
  return { present: false, value: 0 }
}

function snippet(text: string): string {
  const clean = text.replace(/\s+/g, " ").trim()
  return clean.length > 240 ? `${clean.slice(0, 237)}...` : clean
}

function errorDetail(res: HttpResponse): string {
  if (res && typeof res === "object") {
    const json = res.json
    if (json && typeof json === "object" && typeof json.error === "string" && json.error.trim()) {
      return json.error.trim()
    }
    if (typeof res.text === "string" && res.text.trim()) {
      const text = res.text.trim()
      try {
        const parsed = JSON.parse(text)
        if (parsed && typeof parsed === "object" && typeof parsed.error === "string" && parsed.error.trim()) {
          return parsed.error.trim()
        }
      } catch {
        // Fall back to a text snippet below.
      }
      return snippet(text)
    }
    if (typeof res.error === "string" && res.error.trim()) return res.error.trim()
  }
  return ""
}

function parseSuccess(path: string, res: HttpResponse): unknown {
  if (!res || typeof res !== "object") return null
  if (res.json !== undefined) return res.json
  if (typeof res.text === "string") {
    if (res.text.trim().length === 0) return null
    try {
      return JSON.parse(res.text)
    } catch (error) {
      throw new Error(`Invalid JSON from Bullpen (${path}): ${messageOf(error) || "parse failed"}`)
    }
  }
  return null
}

export function createTransport(deps: TransportDeps): Transport {
  // The origin is fixed for the lifetime of the transport. Nothing from a response,
  // a fleet payload, or a caller can change it.
  const origin = typeof deps.origin === "string" ? deps.origin : ""
  const configured = deps.configured === true
  const problem =
    typeof deps.problem === "string" && deps.problem.trim().length > 0
      ? deps.problem.trim()
      : 'Bullpen origin is not configured. Set the "origin" option to your tailnet HTTPS origin, like https://box.tail1234.ts.net.'

  function requireReady(path: string): { FetchAsync(req: HttpRequest): Promise<HttpResponse> } {
    if (!configured) {
      const message = /origin/i.test(problem)
        ? problem
        : `${problem} Set the "origin" option to your https://<host>.ts.net Bullpen origin.`
      throw new Error(message)
    }
    const http = deps.http
    if (!http || typeof http.FetchAsync !== "function") {
      throw new Error("Bullpen is offline or unreachable: the OpenCode Http transport is unavailable.")
    }
    return http
  }

  async function send(
    path: string,
    method: "GET" | "POST",
    body?: Record<string, unknown>,
  ): Promise<unknown> {
    const http = requireReady(path)
    const request: HttpRequest = {
      url: `${origin}${path}`,
      method,
      headers:
        method === "GET"
          ? { Accept: "application/json" }
          : {
              Accept: "application/json",
              "Content-Type": "application/json",
              "X-Bullpen": "1",
              Origin: origin,
            },
      // Match Chat's 60-second send deadline. A slow send can still be delivered after
      // the client times out, so don't report an unknown outcome after only eight seconds.
      timeout: method === "POST" && /\/(?:tell|now|reply)$/.test(path) ? 60 : 8,
    }
    if (method === "POST") request.json = body

    let res: HttpResponse
    try {
      res = await http.FetchAsync(request)
    } catch (error) {
      const detail = messageOf(error)
      throw new Error(`Bullpen is offline or unreachable: ${detail || "request failed"}`)
    }
    if (!res || typeof res !== "object") {
      throw new Error("Bullpen is offline or unreachable: no response")
    }

    const status = responseStatus(res)
    if (status.present && status.value >= 200 && status.value < 300) {
      return parseSuccess(path, res)
    }
    if (status.present && status.value > 0) {
      if (status.value === 401 || status.value === 403) {
        throw new Error(
          `Access denied (HTTP ${status.value}) to Bullpen. Sign in to Tailscale for ${origin} in your browser and make sure your login is listed in web_users.`,
        )
      }
      const detail = errorDetail(res)
      throw new Error(
        `Bullpen request failed (HTTP ${status.value})${detail ? `: ${detail}` : ""}`,
      )
    }
    if (!status.present && res.ok === true) {
      return parseSuccess(path, res)
    }
    const detail = typeof res.error === "string" && res.error.trim() ? res.error.trim() : "no response"
    throw new Error(`Bullpen is offline or unreachable: ${detail}`)
  }

  async function get(path: string): Promise<unknown> {
    validateApiPath("GET", path)
    return send(path, "GET")
  }

  async function post(path: string, json: Record<string, unknown>): Promise<unknown> {
    validateApiPath("POST", path)
    if (json === null || typeof json !== "object" || Array.isArray(json)) {
      throw new Error("Bullpen POST body must be a plain JSON object")
    }
    return send(path, "POST", json)
  }

  function openWeb(target?: Target): void {
    try {
      if (!configured) return
      const url = targetWebUrl(origin, target)
      const external = (): void => {
        try {
          if (deps.system && typeof deps.system.OpenExternal === "function") {
            deps.system.OpenExternal(url)
          }
        } catch {
          // Opening the system browser is best-effort.
        }
      }

      if (deps.inApp !== true) {
        external()
        return
      }

      let available = false
      try {
        available =
          !!deps.browser &&
          typeof deps.browser.Available === "function" &&
          deps.browser.Available() === true
      } catch {
        available = false
      }
      if (!available) {
        external()
        return
      }

      let sessionId = ""
      try {
        const routed = deps.sessions && typeof deps.sessions.Routed === "function" ? deps.sessions.Routed() : null
        if (routed && typeof routed === "object" && typeof routed.id === "string" && routed.id.length > 0) {
          sessionId = routed.id
        }
      } catch {
        sessionId = ""
      }
      if (!sessionId || typeof deps.browser?.OpenAsync !== "function") {
        external()
        return
      }

      let pending: Promise<unknown>
      try {
        pending = Promise.resolve(deps.browser.OpenAsync({ sessionId, url }))
      } catch {
        external()
        return
      }
      pending.then(
        (opened) => {
          if (!opened) external()
        },
        () => {
          external()
        },
      )
    } catch {
      // openWeb never throws.
    }
  }

  return {
    get,
    post,
    path: (kind, target) => targetPath(kind, target),
    openWeb,
  }
}

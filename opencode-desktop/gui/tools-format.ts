// Shared text, path and host-service helpers for the tools module.
// No runtime imports: everything here is plain ES2021.

export type ToolServices = {
  Dialog?: DialogService
  Toast?: ToastService
  Layout?: LayoutService
  Servers?: ServersService
  Console?: ConsoleService
  System?: SystemService
}

const UNSAFE_TEXT = /[\u0000-\u001f\u007f-\u009f\u200e\u200f\u2028\u2029\u202a-\u202e\u2066-\u2069]+/g
const UNSAFE_CONTROLS = /[\u0000-\u001f\u007f-\u009f\u2028\u2029]/
const URL_TEXT = /\b(?:https?|file):\/\/[^\s]+/gi

export function servicesOf(ctx: WindowContext): ToolServices {
  if (!ctx || !ctx.services) return {}
  return ctx.services as unknown as ToolServices
}

export function normalizeText(value: unknown): string {
  if (typeof value !== "string") return ""
  return value.replace(UNSAFE_TEXT, " ").replace(/\s+/g, " ").trim()
}

function truncate(text: string, max: number): string {
  if (!text || max <= 0) return ""
  const chars = Array.from(text)
  if (chars.length <= max) return text
  if (max <= 3) return chars.slice(0, max).join("")
  return chars.slice(0, max - 3).join("").trimEnd() + "..."
}

export function cleanText(value: unknown, max: number): string {
  return truncate(normalizeText(value), max)
}

// Text shown to the person: never echo a raw URL from server data or an error.
export function cleanNotice(value: unknown, max: number): string {
  const text = normalizeText(value).replace(URL_TEXT, "Bullpen web")
  return truncate(text, max)
}

export function validKey(value: unknown, max = 200): string | null {
  if (typeof value !== "string" || value.length === 0) return null
  if (Array.from(value).length > max) return null
  if (UNSAFE_CONTROLS.test(value)) return null
  if (!value.trim()) return null
  return value
}

// A per-request send ID for the web's tell dedup: 8..64 ASCII letters, digits or hyphens.
// Never reused across separate confirmations; a lost answer is reported, never retried.
export function newSendId(ctx: WindowContext): string {
  const system = servicesOf(ctx).System
  if (system && typeof system.RandomId === "function") {
    try {
      const id = system.RandomId()
      if (/^[A-Za-z0-9-]{8,64}$/.test(id)) return id
    } catch {
      // Fall through to a local ID.
    }
  }
  const stamp = Date.now().toString(36)
  const noise = Math.random().toString(36).slice(2, 12)
  return `bp-${stamp}-${noise}`.slice(0, 64)
}

export function errorText(error: unknown, fallback: string): string {
  if (typeof error === "string") {
    const text = cleanNotice(error, 240)
    if (text) return text
  }
  if (error && typeof error === "object") {
    const maybe = (error as {message?: unknown}).message
    if (typeof maybe === "string") {
      const text = cleanNotice(maybe, 240)
      if (text) return text
    }
  }
  return fallback
}

// A POSIX absolute path for a server-side worktree. Rejects relative paths,
// control characters, empty/dot segments, and paths overlapping the main root.
export function validateAbsolutePath(value: unknown): string | null {
  if (typeof value !== "string" || value.length === 0 || value.length > 4096) return null
  if (value[0] !== "/" || value === "/" || value.startsWith("//")) return null
  if (UNSAFE_CONTROLS.test(value)) return null
  if (value.includes("\\")) return null
  const parts = value.split("/").slice(1)
  if (parts.length === 0) return null
  for (const part of parts) {
    if (!part || part === "." || part === "..") return null
  }
  return value
}

export function pathInsideOrEqual(path: string, root: string): boolean {
  return path === root || path.startsWith(root + "/")
}

export function notifyInfo(ctx: WindowContext, title: string, description?: string): void {
  notify(ctx, "info", title, description)
}

export function notifySuccess(ctx: WindowContext, title: string, description?: string): void {
  notify(ctx, "success", title, description)
}

export function notifyError(ctx: WindowContext, title: string, description?: string): void {
  notify(ctx, "error", title, description)
}

function notify(ctx: WindowContext, kind: "info" | "success" | "error", title: string, description?: string): void {
  const services = servicesOf(ctx)
  const toast = services.Toast
  const safeTitle = cleanNotice(title, 100) || "Bullpen"
  const safeDescription = description === undefined ? undefined : cleanNotice(description, 320)
  try {
    if (toast) {
      if (kind === "error" && typeof toast.Error === "function") {
        toast.Error(safeTitle, safeDescription)
        return
      }
      if (kind === "success" && typeof toast.Success === "function") {
        toast.Success(safeTitle, safeDescription)
        return
      }
      if (kind === "info" && typeof toast.Info === "function") {
        toast.Info(safeTitle, safeDescription)
        return
      }
    }
  } catch {
    // A toast failure must not turn a refused action into an unhandled error.
  }
  const consoleService = services.Console
  if (consoleService && typeof consoleService.Warn === "function") {
    try {
      consoleService.Warn(safeDescription ? `${safeTitle}: ${safeDescription}` : safeTitle)
    } catch {
      // Nothing else to report to.
    }
  }
}

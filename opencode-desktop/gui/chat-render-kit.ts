import ui from "@opencode/ui"
import type { ChatItem, ChatState } from "./chat-wire"

// Presentation only: the renderer reads state, keeps no mutable state and never
// touches the network, timers, storage or the DOM. Every action goes through
// the ChatActions handed in by chat.ts, and every text node is plain text.

export const MAX_RENDERED_ITEMS = 200
export const MAX_TOOL_CALLS = 50
export const MAX_QUESTION_COUNT = 20
export const MAX_OPTION_COUNT = 20
export const MAX_TEXT_CHARS = 20000
export const MAX_CALL_TEXT = 4000
export const MAX_ASKED_LINES = 30

export const NOW_DOES =
  "Send now cuts short what it's writing or reading; a command it's running goes on in the background."

export function bind(view: View, fn: (event: UiEvent) => unknown): UiHandler {
  const wrapped = view && typeof view.Handler === "function" ? view.Handler(fn as unknown as UiHandler) : fn
  return wrapped as UiHandler
}

export function toText(value: unknown, fallback = ""): string {
  if (typeof value === "string") return value
  if (typeof value === "number" || typeof value === "boolean") return String(value)
  return fallback
}

export function clip(text: string, max: number): string {
  if (typeof text !== "string") return ""
  if (text.length <= max) return text
  return text.slice(0, max) + "…"
}

export function upperFirst(text: string): string {
  return text ? text.charAt(0).toUpperCase() + text.slice(1) : text
}

export function sentence(text: string): string {
  const t = text.trim()
  if (!t) return ""
  const s = upperFirst(t)
  return /[.!?…]$/.test(s) ? s : s + "."
}

export function clock(at: unknown): string {
  if (typeof at !== "number" || !isFinite(at)) return ""
  const d = new Date(at)
  if (isNaN(d.getTime())) return ""
  const hh = String(d.getHours()).padStart(2, "0")
  const mm = String(d.getMinutes()).padStart(2, "0")
  return hh + ":" + mm
}

export function formatDuration(ms: unknown): string {
  if (typeof ms !== "number" || !isFinite(ms) || ms < 1000) return ""
  const total = Math.round(ms / 1000)
  if (total < 60) return total + "s"
  const m = Math.floor(total / 60)
  const s = total % 60
  return s ? m + "m " + s + "s" : m + "m"
}

export function textLines(value: unknown, props: UiTextProps, keyPrefix: string): UiNode[] {
  const full = clip(toText(value), MAX_TEXT_CHARS)
  if (!full) return []
  const lines = full.split(/\r?\n/)
  const out: UiNode[] = []
  for (let i = 0; i < lines.length; i++) {
    const line = lines[i].length ? lines[i] : " "
    out.push(ui.text(line, { ...props, key: keyPrefix + "-" + i }))
  }
  return out
}

export function optionParts(raw: unknown): { label: string; description: string } {
  if (typeof raw === "string") return { label: raw, description: "" }
  if (raw && typeof raw === "object") {
    const o = raw as { label?: unknown; description?: unknown }
    return { label: toText(o.label), description: toText(o.description) }
  }
  return { label: toText(raw), description: "" }
}

export function normalizePromptOption(raw: unknown, index: number): { key: string; label: string } {
  if (raw && typeof raw === "object") {
    const o = raw as { key?: unknown; label?: unknown }
    return { key: toText(o.key) || String(index + 1), label: toText(o.label) }
  }
  return { key: String(index + 1), label: toText(raw) }
}

export function itemKey(item: ChatItem, suffix = ""): string {
  const id = item && typeof item === "object" ? toText((item as { id?: unknown }).id) : ""
  return "chat-item-" + (id || "item") + suffix
}

export function itemParts(item: ChatItem, keyPrefix: string): UiNode[] {
  const rawParts = (item as { parts?: unknown }).parts
  const parts = Array.isArray(rawParts) ? rawParts : []
  if (parts.length) {
    const out: UiNode[] = []
    for (let i = 0; i < parts.length; i++) {
      const raw = parts[i]
      if (!raw || typeof raw !== "object") continue
      const p = raw as { text?: unknown; pasted?: unknown; lines?: unknown }
      if (typeof p.pasted === "string") {
        const pasted = p.pasted
        const lineCount =
          typeof p.lines === "number" && isFinite(p.lines)
            ? Math.max(0, Math.floor(p.lines))
            : pasted.split(/\r?\n/).length
        const first = clip(pasted.split(/\r?\n/)[0] || "", 200)
        out.push(
          ui.col(
            {
              key: keyPrefix + "-part-" + i,
              gap: 2,
              fill: "bg-weak",
              border: "border-weak",
              radius: 6,
              px: 8,
              py: 6,
              w: "full",
            },
            [
              ui.text("Pasted text, " + lineCount + " " + (lineCount === 1 ? "line" : "lines"), {
                key: keyPrefix + "-part-" + i + "-label",
                size: 12,
                weight: "medium",
                color: "text-weak",
              }),
              ...(first
                ? [
                    ui.text(first, {
                      key: keyPrefix + "-part-" + i + "-first",
                      size: 12,
                      color: "text-weak",
                      selectable: true,
                    }),
                  ]
                : []),
            ],
          ),
        )
      } else {
        out.push(
          ...textLines(
            p.text,
            { size: 13, color: "text-base", selectable: true },
            keyPrefix + "-part-" + i + "-line",
          ),
        )
      }
    }
    if (out.length) return out
  }
  return textLines(item.text, { size: 13, color: "text-base", selectable: true }, keyPrefix + "-text")
}

export function metaRow(label: string, at: unknown, key: string): UiNode {
  const time = clock(at)
  return ui.row(
    { key: key + "-meta", gap: 6, align: "center", wrap: true },
    [
      ui.text(label, {
        key: key + "-who",
        size: 11,
        weight: "semibold",
        color: "text-weak",
      }),
      ...(time
        ? [
            ui.text(time, {
              key: key + "-at",
              size: 11,
              color: "text-weaker",
              tabular: true,
            }),
          ]
        : []),
    ],
  )
}

export function bubble(
  item: ChatItem,
  key: string,
  label: string,
  fill: UiBoxProps["fill"],
  border: UiBoxProps["border"] = "border-weak",
): UiNode {
  return ui.col({ key, gap: 3, w: "full" }, [
    metaRow(label, item.at, key),
    ui.box(
      {
        key: key + "-bubble",
        fill,
        border,
        radius: 8,
        px: 10,
        py: 8,
        gap: 4,
        w: "full",
        color: "text-base",
      },
      itemParts(item, key + "-b"),
    ),
  ])
}

export function isCoordinator(state: ChatState): boolean {
  return !!(state && (state.coordinator || (state.item && state.item.kind === "coordinator")))
}

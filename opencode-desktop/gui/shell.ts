import type { Bridge, Item, Target } from "./shared"
import { createTransport, parseOptions, targetPath } from "./shell-transport"
import { collectNotifications, nextNeeding, parseFleet, type FleetModel } from "./shell-fleet"
import {
  renderMission,
  renderSidebar,
  renderTitlebar,
  sameTarget,
  type ShellActions,
  type ShellViewState,
} from "./shell-view"

export const POLL_INTERVAL_SECONDS = 5
export const MAX_BACKOFF_SECONDS = 60

/** Seconds until the next fleet read: steady polling after success, bounded exponential
 * backoff after failures. */
export function nextPollSeconds(failures: number): number {
  if (!Number.isFinite(failures) || failures <= 1) return POLL_INTERVAL_SECONDS
  const n = Math.floor(failures) - 1
  return Math.min(MAX_BACKOFF_SECONDS, POLL_INTERVAL_SECONDS * Math.pow(2, Math.min(n, 5)))
}

function emptyModel(): FleetModel {
  return {
    items: [],
    sections: [],
    repos: [],
    counts: { needs: 0, active: 0, done: 0, ready: 0, stopped: 0, running: 0, blocked: 0, repos: 0 },
  }
}

function messageOf(error: unknown): string {
  if (error instanceof Error && error.message) return error.message
  if (typeof error === "string" && error) return error
  return "Bullpen is unavailable"
}

function normalizeTarget(target: Target): Target | undefined {
  if (!target || typeof target !== "object") return undefined
  const repo = typeof target.repo === "string" ? target.repo : ""
  const id = typeof target.id === "string" ? target.id : ""
  if (!repo || !id) return undefined
  return { repo, id, who: target.who === "reviewer" ? "reviewer" : "worker" }
}

export function installShell(ctx: WindowContext): Bridge {
  const options = parseOptions(ctx.options || {})
  const signal: { Fire(): void; Version(): number } =
    typeof ctx.CreateSignal === "function"
      ? ctx.CreateSignal()
      : (() => {
          let version = 0
          return {
            Fire() {
              version += 1
            },
            Version() {
              return version
            },
          }
        })()

  function service<T>(name: string): T | undefined {
    try {
      const services = ctx.services as unknown as Record<string, unknown> | undefined
      if (services && services[name]) return services[name] as T
      const get = (ctx as unknown as { GetService?: (n: string) => unknown }).GetService
      if (typeof get === "function") return get.call(ctx, name) as T
    } catch {
      // A service that is not present (or not available on this platform) is optional.
    }
    return undefined
  }

  const transport = createTransport({
    origin: options.origin,
    configured: options.configured,
    problem: options.problem,
    inApp: options.inApp,
    http: service<{ FetchAsync(req: unknown): Promise<unknown> }>("Http"),
    system: service<{ OpenExternal(url: string): void }>("System"),
    browser: service<{ Available?(): boolean; OpenAsync?(spec: { sessionId?: string; url: string }): Promise<unknown> }>("Browser"),
    sessions: service<{ Routed?(): { id: string } | null | undefined }>("Sessions"),
  })

  let model: FleetModel = emptyModel()
  let loading = false
  let error = options.configured ? "" : options.problem
  let disposed = false
  let failures = 0
  let generation = 0
  let inFlight: Promise<void> | undefined
  let timer: TaskHandle | undefined
  let currentTarget: Target | undefined
  let notifiedKeys = new Set<string>()
  let openSections: Record<string, boolean> = {}
  const selectionListeners: Array<(target: Target | undefined) => void> = []
  const fleetListeners: Array<() => void> = []

  function redraw(): void {
    try {
      signal.Fire()
    } catch {
      // The window may be going away.
    }
  }

  function notifyFleet(): void {
    for (const listener of fleetListeners.slice()) {
      try {
        listener()
      } catch {
        // One listener must not stop the others.
      }
    }
  }

  function notifySelection(): void {
    const target = currentTarget ? { ...currentTarget } : undefined
    for (const listener of selectionListeners.slice()) {
      try {
        listener(target ? { ...target } : undefined)
      } catch {
        // One listener must not stop the others.
      }
    }
  }

  function cancelTimer(): void {
    const handle = timer
    timer = undefined
    if (!handle) return
    try {
      if (typeof task !== "undefined" && task && typeof task.cancel === "function") task.cancel(handle)
    } catch {
      // Already gone.
    }
  }

  function scheduleNext(seconds: number): void {
    cancelTimer()
    if (disposed || !options.configured) return
    try {
      if (typeof task !== "undefined" && task && typeof task.delay === "function") {
        timer = task.delay(seconds, () => {
          timer = undefined
          void refresh()
        })
      }
    } catch {
      // Scheduling is best-effort; a manual refresh still works.
    }
  }

  function emitNotifications(items: readonly Item[]): void {
    if (!options.notifications) return
    const result = collectNotifications(notifiedKeys, items)
    notifiedKeys = result.keys
    if (!result.notifications.length) return
    const notifications = service<{ Notify?(spec: Record<string, unknown>): void }>("Notifications")
    if (!notifications || typeof notifications.Notify !== "function") return
    for (const note of result.notifications) {
      try {
        notifications.Notify({
          id: note.id,
          title: note.title,
          body: note.body,
          variant: "default",
          onClick: () => select(note.item),
        })
      } catch {
        // Notifications follow the user's settings; failures are not fatal.
      }
    }
  }

  function refresh(): Promise<void> {
    if (disposed) return Promise.resolve()
    if (!options.configured) {
      const nextError = options.problem || "Set the Bullpen HTTPS origin"
      if (error !== nextError || loading) {
        error = nextError
        loading = false
        model = emptyModel()
        redraw()
        notifyFleet()
      }
      return Promise.resolve()
    }
    if (inFlight) return inFlight
    cancelTimer()
    const seq = ++generation
    loading = true
    redraw()
    let promise: Promise<void> = Promise.resolve()
    promise = (async () => {
      let nextDelay: number | null = null
      try {
        const payload = await transport.get("/api/fleet")
        if (seq !== generation || disposed) return
        const next = parseFleet(payload)
        model = next
        error = ""
        failures = 0
        emitNotifications(next.items)
        nextDelay = nextPollSeconds(0)
      } catch (err) {
        if (seq !== generation || disposed) return
        model = emptyModel()
        error = messageOf(err)
        failures += 1
        nextDelay = nextPollSeconds(failures)
      } finally {
        if (seq === generation) loading = false
        if (inFlight === promise) inFlight = undefined
      }
      if (seq !== generation || disposed) return
      redraw()
      notifyFleet()
      if (nextDelay !== null) scheduleNext(nextDelay)
    })()
    inFlight = promise
    return promise
  }

  function openInboxPanel(): void {
    if (disposed) return
    const layout = service<{ OpenPanel?(id: string): void }>("Layout")
    if (layout && typeof layout.OpenPanel === "function") {
      try {
        layout.OpenPanel("mission")
        return
      } catch {
        // Fall back to the web view if the panel cannot open.
      }
    }
    transport.openWeb()
  }

  function navigate(target: Target): void {
    if (disposed) return
    const sessions = service<{ Routed?(): { id?: string } | null | undefined }>("Sessions")
    const layout = service<{ OpenPanel?(id: string): void }>("Layout")
    let routed: { id?: string } | null | undefined
    try {
      routed = sessions && typeof sessions.Routed === "function" ? sessions.Routed() : undefined
    } catch {
      routed = undefined
    }
    const hasSession = !!routed && typeof routed === "object" && typeof routed.id === "string" && routed.id.length > 0
    if (hasSession && layout && typeof layout.OpenPanel === "function") {
      try {
        layout.OpenPanel("chat")
        return
      } catch {
        // Fall back to the web view if the panel cannot open.
      }
    }
    transport.openWeb(target)
  }

  function select(target: Target): void {
    if (disposed) return
    const next = normalizeTarget(target)
    if (!next) return
    const changed = !sameTarget(currentTarget, next)
    if (changed) {
      currentTarget = next
      notifySelection()
      redraw()
    }
    navigate(next)
  }

  function goNext(): boolean {
    const next = nextNeeding(model.items, currentTarget)
    if (!next) return false
    select(next)
    return true
  }

  const actions: ShellActions = {
    select: (item) => select(item),
    openWeb: (target) => transport.openWeb(target),
    refresh: () => {
      void refresh()
    },
    next: () => {
      goNext()
    },
    mission: () => transport.openWeb(),
    openInbox: () => openInboxPanel(),
    toggle: (key, open) => {
      openSections = { ...openSections, [key]: open }
      redraw()
    },
  }

  function viewState(): ShellViewState {
    return {
      configured: options.configured,
      loading,
      error,
      items: model.items,
      sections: model.sections,
      current: currentTarget,
      openSections,
      notifications: options.notifications,
      counts: model.counts,
    }
  }

  const bridge: Bridge = {
    items: () => model.items,
    current: () => (currentTarget ? { ...currentTarget } : undefined),
    select,
    onSelection: (fn) => {
      if (typeof fn === "function") selectionListeners.push(fn)
    },
    onFleet: (fn) => {
      if (typeof fn === "function") fleetListeners.push(fn)
    },
    refresh,
    get: (path) => transport.get(path),
    post: (path, json) => transport.post(path, json),
    path: (kind, target) => targetPath(kind, target),
    openWeb: (target) => {
      if (disposed) return
      transport.openWeb(target)
    },
  }

  if (typeof ctx.AddSlot === "function") {
    ctx.AddSlot({
      id: "sidebar",
      at: "sidebar.section",
      order: 10,
      render: (view: View) =>
        view.Memo("bullpen-sidebar", `${signal.Version()}`, () => renderSidebar(view, viewState(), actions) ?? null),
    })
  }

  if (typeof ctx.AddPanel === "function") {
    ctx.AddPanel({
      id: "mission",
      title: "Mission",
      description: "Bullpen Mission and inbox across repositories",
      order: 50,
      render: (view: View) =>
        view.Memo("bullpen-mission", `${signal.Version()}`, () => renderMission(view, viewState(), actions) ?? null),
    })
  }

  if (typeof ctx.AddTitlebarItem === "function") {
    ctx.AddTitlebarItem({
      id: "needs",
      alwaysInTitlebar: true,
      show: () => renderTitlebar(viewState()),
      run: () => {
        if (!goNext()) transport.openWeb()
      },
    })
  }

  if (typeof ctx.AddCommand === "function") {
    ctx.AddCommand({
      id: "mission",
      title: "Bullpen: Open Mission",
      description: "Open Bullpen Mission and inbox",
      keywords: "bullpen fleet inbox mission",
      group: "Bullpen",
      order: 10,
      slash: { name: "bullpen" },
      run: () => {
        transport.openWeb()
      },
    })
    ctx.AddCommand({
      id: "next",
      title: "Bullpen: Next needing you",
      description: "Go to the next task or coordinator that needs you",
      keywords: "bullpen next needs inbox",
      group: "Bullpen",
      order: 11,
      run: () => {
        if (!goNext()) return false
        return true
      },
    })
    ctx.AddCommand({
      id: "inbox",
      title: "Bullpen: Open Mission and inbox view",
      description: "Open Bullpen's native Mission and inbox view",
      keywords: "bullpen mission inbox native",
      group: "Bullpen",
      order: 12,
      run: () => {
        openInboxPanel()
      },
    })
    ctx.AddCommand({
      id: "refresh",
      title: "Bullpen: Refresh fleet",
      description: "Read the Bullpen fleet snapshot again",
      keywords: "bullpen refresh fleet",
      group: "Bullpen",
      order: 13,
      enabled: options.configured,
      run: () => {
        void refresh()
      },
    })
  }

  const disposing = (ctx as unknown as { Disposing?: { Connect?(fn: () => void): unknown } }).Disposing
  if (disposing && typeof disposing.Connect === "function") {
    try {
      disposing.Connect(() => {
        disposed = true
        generation += 1
        cancelTimer()
        inFlight = undefined
        loading = false
      })
    } catch {
      // Disposing is optional in minimal hosts.
    }
  }

  if (options.configured && typeof task !== "undefined" && task && typeof task.spawn === "function") {
    task.spawn(() => refresh())
  }

  return bridge
}

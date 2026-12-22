// Shared contract for the four Bullpen Desktop milestones. M1 owns the committed copy.
export type Target = {
  repo: string
  id: string
  who: "worker" | "reviewer"
}
export type Item = Target & {
  kind: "task" | "coordinator"
  root: string
  worktree?: string
  title: string
  group: "needs" | "active" | "done"
  status: string
  coordinator?: string
  // A coordinator's question to the person (`bullpen ask`), while the task needs them.
  ask?: boolean
  why?: string
  // Stopped at a prompt now, so there is one to read.
  atPrompt?: boolean
  confirm?: {accept?: Confirmation | null; drop?: Confirmation | null; force?: Confirmation | null}
}
export type Confirmation = {ask: string; risky: boolean}
export type Bridge = {
  // Data for the configured Bullpen instance. No cross-server auto-association.
  items(): readonly Item[]
  current(): Target | undefined
  select(target: Target): void
  onSelection(fn: (target: Target | undefined) => void): void
  onFleet(fn: () => void): void
  refresh(): Promise<void>
  // Paths relative to the configured HTTPS origin. Reject arbitrary URLs, encode segments.
  get(path: string): Promise<unknown>
  post(path: string, json: Record<string, unknown>): Promise<unknown>
  // Encode repo and id and return /api/<kind>/<repo>/<id> (no suffix or query).
  path(kind: "chat" | "prompt" | "diff" | "act", target: Target): string
  openWeb(target?: Target): void
}
export type Feature = (ctx: WindowContext, bridge: Bridge) => void

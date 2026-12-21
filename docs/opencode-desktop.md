# OpenCode Desktop plugin

`opencode-desktop/gui/` is an opt-in native Rune GUI plugin for OpenCode Desktop,
written for the OpenCode plugin contract 1.22 and `@opencode/plugin` 2.6.6. It adds a
Bullpen view to OpenCode Desktop: a fleet sidebar with task selection and Mission, a
chat panel, a review panel, tools, `@bp` mentions and worktree drafts. The folder is
inert until it is configured, discovered in a plugins folder, or passed on the command
line. This repository does not install it into the live app.

It is not [Bullpen's server plugin](opencode.md#bullpens-plugin)
(`.opencode/plugins/bullpen.js`), which OpenCode's server loads to run bullpen's hooks
at a turn's start and end. This one is a window plugin run by OpenCode Desktop's own
Rune host, and it only talks to **bullpen web**'s HTTP API on the configured origin
(see [What it serves](web.md#what-it-serves)). It changes no bullpen backend, auth,
Rex setup or settings, and never calls bullpen's CLI, privileged MCP or privileged
APIs directly: actions go through bullpen web's authenticated page routes.

- **What runs**: `opencode-desktop/gui/plugin.toml`,
  `opencode-desktop/gui/init.ts` (the window half, `plugin.defineWindow`) and the
  sibling modules it loads from `opencode-desktop/gui/`: `shell.ts`, `chat.ts`,
  `review.ts`, `tools.ts`, with `shared.ts` as the bridge between them. This branch
  ships the manifest, entry, type config and packaging/tests; those sibling modules are
  integrated from their own milestones. TypeScript for ES2021; the app strips types and
  loads the files directly, so there is no build step. No React, Node APIs or DOM at
  runtime.
- **Capabilities**: `network` (outbound HTTP and WebSocket) and `embeds` (embedded web
  views and browser tabs). Nothing else is declared.

## Installing on a Mac

The intended setup is a Mac running OpenCode Desktop, talking to **bullpen web on a
remote host**, reached over its Tailscale HTTPS name (for example
`https://box.tail1234.ts.net`). The two do not share a filesystem; everything the plugin
reads goes over HTTPS to bullpen web, as the page does.

How OpenCode Desktop loads a GUI plugin (verified in the official docs,
<https://opencode.ai/docs/build/plugins/gui/> and <https://opencode.ai/docs/plugins>):

- A local plugin directory without an `exports` map loads the `plugin.toml` at its root.
  Configure its path in the global `~/.config/opencode/opencode.jsonc`, or in an active
  local project's `opencode.json(c)` (after approval). A configured local path must be a
  directory; a path to a single file is skipped. Desktop also discovers local folders
  such as `~/.config/opencode/plugins`, `<data>/plugins` and the shared
  `rune-opencode/plugins` folder.
- For one launch without approval, `opencode-desktop --plugin-dir <folder>` runs a
  plugin folder, or a folder of them. `opencode-desktop --plugin-hot` reloads a plugin
  in place when a file is saved.
- `opencode-desktop --plugin-index` prints every plugin, where it runs from, its state,
  and what it contributed.
- Desktop picks up GUI plugins from global and active local project `opencode.json(c)`
  files on its own server, plus the folders above.

Example entry in `~/.config/opencode/opencode.jsonc` (paths and names are synthetic):

```jsonc
{
  "plugins": [
    {
      "package": "/Users/you/src/bullpen/opencode-desktop/gui",
      "options": {
        "origin": "https://box.tail1234.ts.net",
        "inApp": false,
        "notifications": false,
        "serverKey": "local"
      },
    },
  ],
}
```

The plugin docs show the object form with `package` and `options` for a package;
whether a local absolute path works in `package` (rather than a bare path string plus a
separate options entry) is **to confirm during the first smoke**. `ctx.options` (and
`App.PluginOptions()`) is documented as the read-only `options` object from the
plugin's `opencode.json(c)` entry, so the options themselves are the supported part.
Auto-discovery of a local folder is verified, but options there are not documented;
configure the path in `opencode.jsonc` so `origin` can be set.

`opencode-desktop/gui/plugin.toml`:

| Key | Value |
| --- | --- |
| `id` | `bullpen-desktop` |
| `name` | `Bullpen` |
| `version` | `0.0.1` |
| `contract` | `1.22` |
| `entry` | `init.ts` |
| `capabilities` | `["network", "embeds"]` |

Options (`ctx.options`):

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `origin` | string, **required** | none | HTTPS tailnet origin of bullpen web, e.g. `https://box.tail1234.ts.net` (a port may be given). Must pass the plugin's HTTPS `*.ts.net` check. Never taken from fleet data. |
| `inApp` | boolean | `false` | Open Bullpen pages in the embedded browser tab (`Browser.OpenAsync`, capability `embeds`) when available; fall back to the system browser (`System.OpenExternal`). |
| `notifications` | boolean | `false` | Show system notifications for what needs the person (`Notifications.Notify`) when the window is not in front, following the app's notification settings. |
| `serverKey` | string | unset | Explicit OpenCode server key (`ServerInfo.key`; `local` for the app's own server) used when opening a worktree draft. Optional; without it no draft is opened. |

To type-check in an editor, `opencode-desktop/gui/tsconfig.json` extends
`@opencode/plugin/gui-experimental/tsconfig.json` (ES2021, `strict`, `checkJs`); that
needs `@opencode/plugin` 2.6.6 installed somewhere in the editor's resolution path. The
app itself strips types and does not type-check. The docs advise keeping each file
under 2 MiB, targeting ES2021, emitting native `class` syntax and avoiding `#private`
fields and `static {}` blocks.

### Approval

Before a plugin first runs, the app asks the user to enable it and lists where it came
from and the capabilities it asks for (`network`, `embeds`). Approval is tied to the
SHA-256 hash of its files, so editing a file asks again. **Settings > Extensions >
Plugins** lists the plugin with a switch that turns its GUI off and a **Reload** button.
The exact approval dialog wording and whether `--plugin-dir` truly skips the prompt are
from the official docs (`--plugin-dir`: "for one launch without asking") and are to be
seen in the first smoke.

Nothing here is installed, approved or changed on the live app: the folder is only
source in this repository.

## Security

- **One origin.** Every request and opened Bullpen page is built from the configured
  `origin`; the plugin rejects anything that isn't `https://` on a `.ts.net` name, and
  remote `/api/fleet` data can never change the origin. HTTP goes through
  `Http.FetchAsync` (`network`) and browser pages through `System.OpenExternal` or
  `Browser.OpenAsync` (`embeds`) at that same origin; no arbitrary URL fetch or open.
- **No privileged paths.** No capability besides `network` and `embeds`: no
  `server-write`, `server-rpc`, `process`, `workspace-write`, `terminal`, `secrets`,
  `servers` or `windows`. No bullpen privileged MCP, no auth or `web_users`/Tailscale
  changes, no reading of secrets or credentials. The Mac's own Tailscale login is what
  `tailscale serve` adds; the plugin never handles it.
- **Same wire rules as the page.** bullpen web requires JSON, `X-Bullpen: 1` and the
  page's own origin (`Sec-Fetch-Site: same-origin` or a matching `Origin`) on every
  non-GET/HEAD request (`web/src/auth.rs`, `Gate::cross_site`), and the tailnet login
  and host on everything (`Gate::refusal`). Writes meet that; a 403 from the server is
  shown as an error, never retried around.
- **User-triggered writes only.** No message is sent, no task action run and no prompt
  answered except from a person's press or command. Accept, drop and other risky
  actions ask first with a confirmation; Cancel sends nothing. The server runs these as
  the person ([Acting from the page](web.md#acting-from-the-page)), never as an agent.
- **No shell.** The plugin spawns nothing; `Process` is not used.
- **Embedded browser and notifications are opt-in.** `inApp` defaults false, and the
  embedded tab is used only when `Browser.Available()` is true and a routed session can
  host it; otherwise the page opens in the system browser at the same origin.
  `notifications` defaults false and `Notifications.Notify` itself follows the user's
  app settings.
- **Drafts need `serverKey`.** Without an explicit key the plugin does not guess a
  server or open a draft elsewhere.

## Updating and uninstalling

- **Update**: replace the files in the plugin folder (or pull the repository), then
  **Reload** in **Settings > Extensions > Plugins**, or restart OpenCode Desktop.
  Because approval follows the SHA-256 of the files, a changed file asks for approval
  again. With `--plugin-hot`, saving a file reloads the plugin in place.
- **Disable the GUI only**: the switch in **Settings > Extensions > Plugins**.
- **Turn the whole plugin off**: remove its entry from `opencode.jsonc` (and restart or
  reload), or add `"-bullpen-desktop"` to `plugins` (the docs' disable syntax).
- **Uninstall**: turn it off/remove the config entry, then delete the plugin folder if
  it was a copy. Deleting the folder while it is still configured leaves the app
  pointing at a missing entry.
- **Withdrawn contributions**: every `Add*` returns a handle the host withdraws when the
  half stops, reloads or is disabled; embed surfaces and event connections close the
  same way (`Disposing` fires with `"reload"`, `"disable"`, `"quit"` or
  `"window-close"`).
- **Data and temp**: any host-saved state lives in the app's own database (`Store`) or
  in the plugin's scoped data folder, `<data>/plugin-data/bullpen-desktop`
  (`App.PluginDataDir`); scratch files go to `App.TempDir` and are cleaned up on app
  exit. Nothing is written into the repository, bullpen's state folder or
  `config.json`.

## Live smoke plan

**Status**: this plan has **not** been run. Automated evidence is the mocked host/wire
and packaging tests plus a strict typecheck against `@opencode/plugin` 2.6.6 (run on a
temporary staging directory with typed module doubles while the other milestones'
modules are absent); the live Mac Desktop pass below is still to do. Keep the two
apart when recording results.

### Prerequisites and fixture

- Mac with OpenCode Desktop (contract 1.22 host) and Tailscale logged in as an allowed
  `web_users` login; the remote host running bullpen web behind `tailscale serve`.
- A **synthetic** fixture, never the person's fleet or default state:
  - scratch `BULLPEN_STATE` and `XDG_CONFIG_HOME` (so bullpen's global settings are the
    fixture's, not the person's), a scratch repo with one commit and a small file, and a
    task created and started there (one worker and, for a coordinator check, one
    coordinator; e.g. `bullpen add "Fixture task"`, `bullpen start BP-1`).
  - a second `bullpen web` for the fixture on the remote host: `bullpen-web --state
    <scratch>/state --bullpen <bullpen binary>` (it listens on
    `<scratch>/state/web.sock`; `bullpen web` starts the same program with `state()`
    and `self_bin()`). Set the scratch global settings `web_host=box.tail1234.ts.net`
    and `web_port=8444`, expose it at a spare tailnet port, e.g. `tailscale serve --bg
    --https=8444 unix:<scratch>/state/web.sock`, and note the fixture origin
    `https://box.tail1234.ts.net:8444`.
  - a concrete shape on the remote host (replace the example hostname with the fixture
    host's tailnet name; run `sudo tailscale serve ...` on Linux when Tailscale needs it):

```sh
SMOKE=/tmp/bp-desktop-smoke
export BULLPEN_STATE="$SMOKE/state" XDG_CONFIG_HOME="$SMOKE/config"
mkdir -p "$SMOKE/src" && git -C "$SMOKE/src" init -b main
printf 'fixture\n' > "$SMOKE/src/one.txt"
git -C "$SMOKE/src" add one.txt
git -C "$SMOKE/src" -c user.name=fixture -c user.email=fixture@example.invalid \
  commit -m fixture
bullpen config --global --web-host box.tail1234.ts.net --web-port 8444
cd "$SMOKE/src" && bullpen add "Fixture task" && bullpen start BP-1
bullpen web &
tailscale serve --bg --https=8444 "unix:$BULLPEN_STATE/web.sock"
# curl -fsS https://box.tail1234.ts.net:8444/api/fleet   # from the Mac
```

  - change nothing in `~/.config/bullpen` or the person's state; when done remove only
    the fixture's `tailscale serve` entry for 8444 and delete the scratch folder.
- Copy or symlink `opencode-desktop/gui/` to a scratch folder on the Mac, point
  `origin` at the fixture, start Desktop with `--plugin-hot` if useful.

### Steps and evidence to record

| Area | Steps | Evidence to record |
| --- | --- | --- |
| Load and options | Start Desktop with the plugin folder; approve the prompt listing source and `network`, `embeds`; run `opencode-desktop --plugin-index`; then unset `origin` and restart. | `--plugin-index` line with id `bullpen-desktop`, folder, state, contributions; approval prompt screenshot; with no `origin` the panel says to set the HTTPS origin and no request reaches the fixture (no new `<state>/web.log` lines). |
| Fleet and selection | Open the Bullpen sidebar section. | Rows for the scratch repo's coordinator and tasks, matching a Mac `curl` of `/api/fleet`; pressing a task selects it and the panels and Mission entry follow that target; a second press/action opens the expected view. |
| Chat read, tell/say, prompt answer | Select the scratch worker, read chat; send a short message (`tell`); send one to the coordinator (`say`); have the worker ask a one-answer question and answer it from the card. | Chat items appear as `/api/chat/...` returns them; `web.log` has the posted lines and no refusals; sent text arrives in the pane; after the answer the card shows the chosen option and the agent continues. |
| Review diff, confirm-gated action | Mark the task ready (or stop it) with a committed one-line change in the worktree; open the review/diff panel; press Accept (or Drop) and **Cancel** first, then confirm. | Diff files/hunks match `GET /api/diff/...`; Cancel leaves the task unchanged and posts nothing; Confirm posts the action and the row/state changes after `done`. |
| `@bp` mention and draft request | In an OpenCode composer, type `@bp` and pick the scratch task; request a draft. | Mention list shows the scratch tasks from fleet; choosing inserts/labels the task; without `serverKey` the draft request is refused/disabled with a clear message, not opened elsewhere. |
| Worktree draft with `serverKey` | Set `serverKey` to a listed server (e.g. `local`), reload, request a draft for the scratch task. | A new session draft opens in the task's worktree directory on that server (no message sent); with a server that is not listed, nothing opens (`Layout.OpenDraft` does nothing while the server is not listed). |
| `inApp` browser toggle and fallback | With `inApp: false`, open Mission/task: system browser opens at the origin hash. Set `inApp: true`, reload, open again: side-region browser tab opens. Also test when `Browser.Available()` is false (if reproducible). | `Browser.Tabs(sessionId)` lists the tab and its URL starts with the configured `origin`; with the option false no embedded tab is created and the system browser opens; fallback opens the system browser at the same URL. |
| Notifications opt-in | With `notifications: false`, trigger something that needs the person while the window is unfocused; with `true`, repeat with the window unfocused. | No notification in the first case; one follows the app's settings in the second, and clicking/reading it does not act on anything by itself. |
| Offline, 403, error handling | Stop the fixture web server / disconnect tailnet (offline); run with a fixture `web_users` that excludes the Mac's login (403); try an origin host that fails the plugin's `.ts.net` check; return malformed data if feasible. | Clear "unavailable"/"Access denied" style state in the panel, no stuck spinner, no writes attempted; a bad origin is refused locally; recovery after the server returns; `web.log` shows the 403 reason and no retries that bypass it. |

Record screenshots plus the relevant `web.log` lines and, for each row, whether it
passed or failed. Do not record the person's own origin, logins or fleet.

## Native session hosting later (assessment)

**No runtime migration is implemented in this task.** The plugin is a client of bullpen
web; it does not host, start, stop or own OpenCode sessions. This section records what
the existing code and the 1.22 contract say about doing that later.

### What exists today

- **Sessions live in bullpen's own database.** `core/src/chat/opencode.rs` (`db()`,
  `session_path`) points at `<state>/opencode/opencode.db`; `cli/src/rex/mod.rs`
  (`pane_env`, `opencode_db`) passes `OPENCODE_DB` to each agent's pane. The reader opens
  it read-only (`SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_NO_MUTEX`,
  `core/src/chat/opencode.rs`). The session ID is minted by bullpen (`ses_` + 12 falling
  hex digits from the time, whose fixed low bits end in `…ffe`, + 14 letters/digits in
  `cli/src/chat_ids.rs`) and recorded as the task's (or review's, coordinator's) `chat`.
  See [How it's started](opencode.md#how-its-started).
- **Each agent runs its own server.** `core/src/task.rs` (`for_folder`) adds
  `--standalone` when the command is `opencode` and has neither `--standalone` nor
  `--server`; [How it's started](opencode.md#how-its-started) and
  [the PRD](prd/opencode.md) ("The binary and its service") explain that this keeps it
  off the shared background service (`opencode serve --service`, port 49374).
  `--standalone` inherits the pane's environment (`docs/prd/opencode.md`), which is how
  `OPENCODE_DB`, `OPENCODE_CONFIG_CONTENT` and `REX_BLOCK` reach it.
- **Process ownership and restart are Rex-shaped.** Bullpen starts agents in Rex panes
  (`cli/src/rex/mod.rs`), notes the pane's process and start time, and guards commands by
  `REX_BLOCK` or that process ancestry ([What is the person's](commands.md#what-is-the-persons),
  `cli/src/persons.rs`). After a Rex restart, an agent comes back through a detect rule
  in the person's Rex config keyed on `opencode --session` and dropping `--prompt`
  ([A Rex restart](opencode.md#a-rex-restart), checked by `bullpen doctor` in
  `cli/src/doctor/resume_rule.rs`). A restarted session that already has the prompt in
  its box needs an Enter press (`cli/src/opencode_prompt.rs`, `held`/`send`).
- **Mixed agents are a config concern.** A role's command comes from `config.json`
  (`worker`, `reviewer`, `coordinator_cmd`, `tour`); `AgentKind::of_cmd`/`AgentKind::of`
  (`core/src/task.rs`) recognises it by program name (or recorded `agent`). A running
  agent stays what it is; the next one started is the new one (`docs/opencode.md`).
- **Contract 1.22 adds `Sessions.SetOwner`** (`SessionOwnerSpec`: `hideFromList`,
  `badge`, `icon`; pass `null` to clear) and `Sessions.Get(sessionId, server)` /
  `Sessions.List` with a server key (`local` for the app's own server).
  `Layout.OpenDraft` opens a draft on a listed server and does nothing while the server
  is not listed. `Servers.List`/`Servers.Endpoint` expose listed servers and their base
  URL without credentials.

### What native hosting would need

1. Start the agent as a session served by a server Desktop already knows, or by one the
   plugin/app starts; pass `--standalone`/`OPENCODE_DB`/`OPENCODE_CONFIG_CONTENT` so its
   DB stays bullpen's and its sessions stay readable by `core/src/chat/opencode.rs`.
2. Tell Desktop which session belongs to which plugin/task: `Sessions.SetOwner` gives a
   badge and optional `hideFromList`, but bullpen would still need a durable mapping from
   task to `(sessionId, serverKey)` (today's `chat` field is only the session ID) and
   would have to clear ownership when the task ends or the plugin is disabled.
3. A replacement for the two guard signs: a Desktop-hosted session has no Rex pane and
   no Rex-noted process ancestry, so `bullpen accept`/`drop` from inside it could pass
   unless bullpen records the server/agent process (or another sign) itself.
   `--standalone`'s inherited environment is the hook bullpen uses elsewhere, but the
   guard is documented as best-effort even today
   ([What is the person's](commands.md#what-is-the-persons)).
4. A restart story that doesn't depend on Rex: reopening/continuing a session in its
   original DB, including the `--prompt`/Enter behaviour for sessions that already
   exist.
5. Mixed-agent handling stays per role in `config.json`; the hosting layer would need to
   start the right command per role and reason about the session's agent kind from the
   same config.

### Open questions and risks

- Does `Sessions.SetOwner` survive an app restart or plugin reload, and is it only a
  display annotation (no access control)?
- Which server owns a Desktop-hosted session (the app's `local` server vs a connected
  one), and how does that interact with bullpen's per-agent `--standalone` servers?
- The Desktop app's own server uses its own database unless `OPENCODE_DB` is set; two
  servers pointed at the same SQLite DB concurrently is unverified for OpenCode itself.
- Guard parity is the largest risk: today's guards rely on the Rex pane and process
  ancestry, and neither exists for a session hosted inside Desktop.
- The plugin's `serverKey` option is for opening drafts only; it is not a claim that the
  plugin can host sessions on that server.

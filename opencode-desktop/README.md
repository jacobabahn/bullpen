# Bullpen OpenCode Desktop plugin

`opencode-desktop/gui/` is the folder for Bullpen's opt-in native Rune GUI plugin for
OpenCode Desktop. It targets OpenCode plugin contract 1.22 with `@opencode/plugin`
2.6.6, is written in TypeScript for ES2021, and is loaded directly by the app (which
strips types); there is no build step and no React, Node API or DOM use at runtime. It
declares only the `network` and `embeds` capabilities.

The plugin is a client of **bullpen web** over HTTPS on the tailnet. It is separate from
Bullpen's OpenCode server plugin `.opencode/plugins/bullpen.js`. Full operator notes,
install details, security discussion, the live smoke plan and the native-hosting
assessment are in [docs/opencode-desktop.md](../docs/opencode-desktop.md).

## Layout

| Path | Role |
| --- | --- |
| `opencode-desktop/gui/plugin.toml` | Manifest: id `bullpen-desktop`, contract `1.22`, entry `init.ts`, capabilities `["network", "embeds"]`. |
| `opencode-desktop/gui/init.ts` | Window half: `plugin.defineWindow` installs shell, chat, review and tools. |
| `shared.ts` | Shared bridge contract/types between the modules (from M1). |
| `shell.ts` | Fleet snapshot, selection, navigation and the bridge (`installShell`). |
| `chat.ts` | Chat panel, sending, prompt cards and answers. |
| `review.ts` | Review/diff panel and confirm-gated task actions. |
| `tools.ts` | `@bp` mention provider, tools and worktree draft requests. |
| `opencode-desktop/gui/tsconfig.json` | Editor type-check config extending `@opencode/plugin/gui-experimental/tsconfig.json`. |
| `opencode-desktop/package.json`, `opencode-desktop/package-lock.json` | Dev dependencies (`@opencode/plugin` 2.6.6, `typescript`) and the `test`/`typecheck` scripts. |
| `opencode-desktop/tests/` | Node test-runner tests against a mocked host/wire, not a live app. |

## Module availability

- **Committed by this milestone**: `opencode-desktop/gui/plugin.toml`,
  `opencode-desktop/gui/init.ts`, `opencode-desktop/gui/tsconfig.json`, `package.json`,
  `package-lock.json`, `.gitignore`, this README and the tests under
  `opencode-desktop/tests/`.
- **Integrated from sibling milestones**: `shared.ts`, `shell.ts`, `chat.ts`, `review.ts`
  and `tools.ts` in `opencode-desktop/gui/` (with their `shell-*`, `chat-*`, `review-*`
  and `tools-*` helpers). `init.ts` imports them, so the window setup needs those files
  integrated before the plugin can load or `npm run typecheck` can pass; until then the
  tests run with temporary typed doubles.

## Options

Passed to the plugin as `ctx.options` from its `opencode.json(c)` entry:

| Option | Type | Default | Meaning |
| --- | --- | --- | --- |
| `origin` | string, required | none | HTTPS `*.ts.net` origin of bullpen web, e.g. `https://box.tail1234.ts.net`. Never taken from fleet data. |
| `inApp` | boolean | `false` | Open Bullpen pages in the embedded browser tab when available; otherwise the system browser. |
| `notifications` | boolean | `false` | System notifications for what needs the person, following app settings. |
| `serverKey` | string | unset | Explicit OpenCode server key (`ServerInfo.key`, e.g. `local`) for worktree drafts. Without it no draft is opened. |

## Install on a Mac

1. Copy `opencode-desktop/gui/` to the Mac (or use a checkout path) and name that
   directory in the global `~/.config/opencode/opencode.jsonc` with an `options` object
   setting `origin` (see the example and caveat in
   [docs/opencode-desktop.md](../docs/opencode-desktop.md)).
2. For one launch without approval, run
   `opencode-desktop --plugin-dir <path-to-gui>`.
3. Approve the prompt listing the folder source and `network`, `embeds`; check
   `opencode-desktop --plugin-index` and **Settings > Extensions > Plugins**.
4. Use **Reload** there (or `--plugin-hot`) after edits. Approval follows the SHA-256
   of the files, so a changed file asks again.

## Tests and typecheck

From `opencode-desktop/`:

```sh
npm ci
npm test
npm run typecheck
```

`npm test` runs `node --test tests/` and `npm run typecheck` runs
`tsc -p gui/tsconfig.json` over the integrated `gui/` modules (it needs `shared.ts`,
`shell.ts`, `chat.ts`, `review.ts` and `tools.ts` present). Installed dependencies are
not committed. Without the sibling modules, `npm test` still runs the package and
wiring tests with temporary doubles and skips the real-module smoke case.

## Combined verification with the other milestones

The four milestones are developed in sibling worktrees (`BP-399`, `BP-400`, `BP-401`,
beside this one). To stage them without editing any worktree, copy them into a
temporary package and run the same checks there from the repository root:

```sh
S=$(mktemp -d /tmp/bp-desktop-combined-XXXXXX)
mkdir -p "$S/gui" "$S/tests"
cp opencode-desktop/package.json opencode-desktop/package-lock.json opencode-desktop/.gitignore "$S/"
cp opencode-desktop/gui/init.ts opencode-desktop/gui/plugin.toml opencode-desktop/gui/tsconfig.json "$S/gui/"
cp opencode-desktop/tests/m4-* "$S/tests/"
for n in 399 400 401; do
  cp -R "../BP-$n/opencode-desktop/gui/." "$S/gui/" 2>/dev/null || true
  cp -R "../BP-$n/opencode-desktop/tests/." "$S/tests/" 2>/dev/null || true
done
cp opencode-desktop/gui/init.ts "$S/gui/init.ts"
cd "$S" && npm ci --ignore-scripts && npm run typecheck && npm test
```

`m4-integration.test.cjs` also honors `M4_REAL_GUI_DIR=<gui folder>` to point its
real-module smoke test at a staged copy. Before `shared.ts` is integrated, set
`M4_SHARED_TS` to a copy of it (and `M4_NODE_MODULES` to an installed `node_modules`)
to run the shared-contract typecheck instead of skipping it; once `shared.ts` is in
`gui/`, the tests find it and the package's `node_modules` automatically.

## Security and status

- **One origin only**: requests and opened pages use the configured HTTPS tailnet
  origin. Writes are user-triggered, confirmation-gated where risky, and meet bullpen
  web's JSON, `X-Bullpen: 1`, same-origin header rules.
- **No privileged paths**: no shell/process spawn, no secrets, no server-write or
  workspace-write, no bullpen privileged MCP or auth changes.
- **Status**: source only; nothing is installed into or approved in the live app.
  Automated evidence is mocked/unit tests and typecheck. **No live OpenCode Desktop
  GUI smoke has been run**; the plan and evidence table are in
  [docs/opencode-desktop.md](../docs/opencode-desktop.md).

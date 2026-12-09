# bullpen web

`bullpen web` serves every coordinator and task bullpen runs, across repositories, as a
page for a browser on your tailnet: on a Mac, or on an iPhone in Safari. It's being
built in steps ([the design](prd/web.md)). The page opens on [Mission](#mission), the
whole fleet: what needs you across repositories, and each repository's coordinators and
work. It shows the sidebar, with ⌘K to jump, and each agent's chat, from its transcript,
and its pane's screen, live, in its colours ([The page](#the-page), [Chats](#chats), [The
pane's screen](#the-panes-screen)); from it you type to agents, answer their prompts, and
accept, drop, start or resume tasks, through the commands the board runs ([Acting from
the page](#acting-from-the-page)).

## Running it

```sh
bullpen web     # in any pane or shell; it runs in the foreground until you stop it
```

It listens on a Unix socket, `~/.local/state/bullpen/web.sock` (the state folder's;
`BULLPEN_STATE` moves it), never on a network port: not the LAN, not the Tailscale
address, not localhost. It prints the line that reaches it from your tailnet, and
never runs it itself:

```sh
tailscale serve --bg unix:/Users/you/.local/state/bullpen/web.sock
```

On Linux the line starts with `sudo`: there Tailscale lets only root serve a Unix socket
(or an operator who may run `sudo tailscale`).

Run that once: `tailscale serve` keeps it, across restarts, until `tailscale serve
reset`. Tailscale then serves the page over HTTPS at your machine's tailnet name
(`https://box.tail1234.ts.net/`), to your tailnet only. Never use `tailscale funnel`,
which would put it on the internet.

That's port 443, Tailscale's HTTPS port. `web_port` gives it another one (unset: the
port in `web_host`, if it has one, else 443), and the line says so:

```sh
bullpen config --global --web-port 8444
tailscale serve --bg --https=8444 unix:/Users/you/.local/state/bullpen/web.sock
```

and the page is at `https://box.tail1234.ts.net:8444/`. Before it prints the line it
reads what Tailscale already serves (`tailscale serve status --json`), so it never
prints one that would replace another app:

- **The port is free**: the line above, to run once.
- **This socket is already on it**, for the tailnet only: it says so, and there's
  nothing to run.
- **Something else is on it, or it's funneled** (on the internet): it says what's there,
  and suggests the first port from 8444 up that nothing uses and that isn't funneled,
  with the `bullpen config --global --web-port N` and `tailscale serve --bg --https=N`
  lines to run, then `bullpen web` again. When this socket is already on another port,
  for the tailnet only, it suggests that one instead, with just the `bullpen config` line. A funneled port is refused even when it's this
  socket's: the page is for your tailnet only, and it never suggests `tailscale funnel`.
- **Tailscale can't be read**: it says why, and prints the line for its port, to check
  by hand.

It reads the snapshot again 100 ms after the state folder changes, and once a second in
case a change was missed; which coordinators are alive comes from `bullpen repos --json`
every 5 seconds. When its program is rebuilt (see [Rebuilds](rebuilds.md)) it starts
the new one in its place, and the page's event stream reconnects by itself. Stop it with
ctrl-c; a socket it leaves behind is replaced by the next `bullpen web`, and a second
`bullpen web` while one is running is refused.

## Who can use it

Whoever can use the page can type into agents running as you, so it lets in only you:

- **Only you can reach the socket.** It's made `0600`, in the state folder, which must
  be `0700`: `bullpen web` refuses to start when anyone else can open that folder, and
  says to `chmod 700` it.
- **Only your Tailscale login.** `tailscale serve` adds `Tailscale-User-Login` to every
  request (replacing any the browser sent). The login must be one of `web_users`;
  unset, it's the login this machine is logged in to Tailscale as (`tailscale status
  --json`). A tagged device, or a user shared into your tailnet, has another login or
  none, and is refused.
- **Only your machine's name and the page's port.** The name the browser asked for must
  be `web_host` (unset, this machine's tailnet name, from Tailscale) with `web_port`
  (`box.tail1234.ts.net:8444`); on 443 the port may be left out, and on any other port
  it must be there. That stops a page elsewhere reaching it by DNS rebinding.
  `tailscale serve` sends a Unix socket `Host: localhost` whatever was asked for, and
  puts the browser's `Host` in `X-Forwarded-Host`, replacing any the browser sent. So
  `Host` must be `localhost`, and `X-Forwarded-Host` the page's name: each there once,
  and one name, not a list. Your machine's name as `Host` is refused: every Tailscale
  that can serve a Unix socket (1.94 on) sends `localhost`.
- **Never from the internet.** A request with `Tailscale-Funnel-Request`, which Tailscale
  adds to a funneled one, is refused whatever else it carries.
- **Only the page itself changes things.** A request other than a GET must be JSON, with
  `X-Bullpen: 1`, from the page's own origin (`Sec-Fetch-Site: same-origin`, or an
  `Origin` that is the page's, its port included), so another site open in your browser can't post to it.
- **Anyone else sees nothing**: a bare 403, no body, for the page, its files and the API
  alike. Each refusal is a line in `~/.local/state/bullpen/web.log` with why, the login
  (if there was one), the `Host` and the forwarded host: look there when the page won't
  open. (It also has a line for each message posted: [below](#sent-once).)

Every answer has `Content-Security-Policy: default-src 'self'; frame-ancestors 'none'`
(no inline script, nothing from another site, never in a frame),
`X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer` and `Cache-Control:
no-store`.

The three settings are global, for every repository at once (`config` refuses them
without `--global`), and read when `bullpen web` starts: restart it after changing them.

```sh
bullpen config --global --web-users "you@example.com, you@work.example"   # more than one login
bullpen config --global --web-host box.tail1234.ts.net                    # without asking Tailscale
bullpen config --global --web-port 8444                                   # served on 8444, not 443
bullpen config --global --web-users ""                                    # back to your own login
```

A `web_host` with a port in it (`box.tail1234.ts.net:8444`) still works: its port is
the page's while `web_port` is unset.

With `web_users` and `web_host` both set, it never asks Tailscale who you are (it still
reads what it serves); with either unset and Tailscale not logged in,
it doesn't start and says which to set.

## What it serves

| Route | Returns |
| --- | --- |
| `GET /` | the page (and its scripts, each at its name, as `/app.js`; `/app.css`, `/themes.css`; `/screen.css`, the screen's colours; and its icons, `/favicon.svg`, `/favicon-32.png`, `/favicon.ico` and `/apple-touch-icon.png`, [below](#icons)) |
| `GET /api/fleet` | the snapshot: `bullpen repos --json`'s shape, with each task's and coordinator's `group`, each coordinator's `chat` (`{session, since}`: its conversation recorded last, and the latest it is known to have started or had a turn) and `handoff` (`{agent, other, back, last, limit, others}`: the agent it runs, the other one, the one `--back` goes to, its last handoff, the usage limit that holds it, `{scope, name, resets, text}`, with `screen: true` when it's its pane that says so, and the repository's other coordinators that run: [Handing a coordinator off](#handing-a-coordinator-off)), each repository's `running` (`{now, max, queued}`: its tasks working, each a slot as the run queue counts them, its `max_running`, and its queued tasks with nothing to wait on but a slot or their coordinator), the tasks closed in the last two days after the open ones, a working task's `agents` ([Sub-agents](subagents.md#where-they-come-from)), and `chief` ([The chief](chief.md#on-bullpen-web)) |
| `GET /api/chat/{repo}/{id}?who=&before=` | an agent's chat: `{agent, source, why, items, cursor, transcript, more}` (below); `/api/chat/chief?before=` is the chief's |
| `GET /api/screen/{repo}/{id}?who=` | the end of an agent's pane's screen: `{lines, at, prompt, error}` (below); `/api/screen/chief` is the chief's |
| `GET /api/prompt/{repo}/{id}` | the prompt the agent is at: `{who, question, options, id, asked, review, draft}`, or `null` ([below](#prompts)); `/api/prompt/chief` is the chief's (`who` is `chief`) |
| `GET /api/chief/log?before=AT` | a page of [the chief's log](chief.md#its-log), newest first: `{entries, more}`, the last 50 (or the 50 before the entry starting at byte `AT`), each entry as the log has it with `at`, where its line starts |
| `GET /api/chief/asks` | the chief's asks that wait, as `bullpen chief asks --json` has them (with `void`) |
| `GET /api/diff/{repo}/{id}` | `bullpen diff`'s change: `{files: [{path, added, removed, uncommitted, untracked, binary, hunks: [{at, lines}]}], note, cut}` |
| `GET /api/tour/{repo}/{id}[?step=N]` | `bullpen tour --show --json` (each step's note as `html`, its check as `check_html` beside its text; the place to open at, `at`; and the draft comments, `drafts`), or step N with its hunks as `change` |
| `POST /api/act/{repo}/{id}/{action}` | an action: `tell`, `reply`, `answer`, `accept`, `drop`, `start`, `resume`, `tour`, `go`, `up` and `handoff` (a coordinator's), or the tour's `comment`, `uncomment`, `send` and `place` ([below](#acting-from-the-page)) |
| `POST /api/act/chief/{action}` | an action on the chief: `tell` and `now` (`bullpen chief tell`), `answer` (`bullpen answer --chief`), `start` (`bullpen chief up`), `hold` and `release` (`bullpen chief hold [--release]`) |
| `POST /api/act/chief/asks/{A3}/{answer}` | the person's answer to one of the chief's asks: `yes` (`bullpen chief yes A3`, a slow action, its `done` with the ask as its `task`) or `no` (`bullpen chief no A3`) |
| `GET /api/mission?panels=limit,stats,backlog,health` | Mission's panels, those named (all four with no `panels`): `{limit, stats, backlog, health}`, in the order asked ([below](#the-panels-data)) |
| `POST /api/mission/check` | run `bullpen doctor --all-repos` now, for the Health panel ("Check now") |
| `POST /api/later/{repo}/{item}/{action}` | Keep or Drop on a backlog item that asks, `keep` or `drop`: `bullpen later ITEM --keep` or `--drop` in its repository, answered as an action is ([below](#the-panels)) |
| `POST /api/limit/{scope}/clear` | Clear on a usage limit in force (`global`, or a model's, like `fable`): `bullpen limit --clear SCOPE`, run in the first repository's folder, answered as an action is ([below](#the-panels)) |
| `GET /events?watch={repo}/{id}[/{who}]&cursor=N&transcript=T&source=S&screen=1&last=ID&panels=P` | the event stream: `page` (the version of the page the server has, first on connecting: [below](#a-newer-page)), `fleet` (the snapshot, on connecting and whenever it changes), `chat` (the watched chat's new and changed items), `prompt` (the watched agent's prompt), `suggestion` (what Claude Code suggests sending it, [below](#the-suggested-message)), `working` (whether it works, [below](#the-working-line); not with `screen=1`), with `screen=1` `screen` (its pane's screen, when it changes), `done` (a slow action ended), with `panels=` (or `watch=mission`, all four) `mission` (the panels named, on connecting and whenever one changes: [below](#the-panels-data)), with `watch=chief` (the chief's chat, in `{repo}/{id}`'s place) `asks` (its asks that wait) and `chief-log` (the newest page of its log), each on connecting and whenever it changes, and `ping` every 15 seconds; each with an `id` to go on from ([below](#when-the-stream-drops)) |

Each open task in the snapshot also has `confirm`: what Accept and Drop ask first, in
the board's words (`{accept, drop, force}`, each `{ask, risky}`; `accept` is null
unless it's ready or finished). A task's `group` is what ⌘K, `n` and the page's counts go
by: `needs` (it needs you, it stopped, or it's ready or finished, waiting on your accept
or close), `done` (closed in the last two days) or `active` (the rest). A coordinator is
`needs` when it's blocked at a prompt, else `active`.

## The page

The page is the files in `web/src/page/` (`index.html`, `app.css`, `themes.css` and a script for each
thing it does), built into the program as they are (`web/src/page.rs`): plain JavaScript
with no build step, and the system's fonts, nothing fetched from anywhere else. Its
scripts share one scope and run in the order `index.html` names them, once the page is
read: `base.js` (what they all use) first, `app.js` (which starts the page) last. Only
`themes.js` (the theme), `width.js` (the sidebar's and the chief's widths, sides, and whether they're hidden) and `bars.js` (scroll bars hidden at rest) run before them, so that
all three are there at the first paint. The page draws what the server sends and decides little
itself. Its rules are checked in a browser ([The page's checks](tests.md#the-pages-checks)).

- **The sidebar** has [Mission](#mission)'s row at its top, then a section for each
  coordinator, in the server's order until you move them (below); it doesn't change as
  things do. Its header is the coordinator's row: its
  repository, its ID, its mark, its state and a short count ("Working · 2 running, 1
  queued"), and the counts of what in it needs you, stopped, and is ready or finished. It
  stays at the top while its tasks scroll under it. Pressing it opens its chat; the arrow
  beside it opens and closes the section (with alt held, every section). A second
  coordinator in the same pane says "Same pane as bullpen's c4" in place of its state. Its
  tasks are under it: what needs you, what stopped, then what's ready or finished (each
  the longest waiting first), in review, working, with the coordinator, queued, each with
  the board's mark, its ID, title and age. What needs you, stopped, is ready or finished
  has its words under its title (a ready one's risk first), and a queued one what it waits
  on; the rest say theirs in the tooltip and the chat. The words are the board's without
  its keys ("r resumes it"). **Done**, at the end, is a closed line with its count (closed
  in the last two days, newest first). A task with no coordinator, or one that isn't
  listed, is under its repository's first; a repository with none has a section of its
  own. **Quiet**, a closed line at the bottom, has the coordinators that are gone and have
  nothing that needs you, ready or finished, with whatever else is theirs.
- **A working task's sub-agents** (its worker's Agent calls) are a plain "2 agents ›"
  in its age's place, which opens a line each under it, and shows a card of them on hover
  ([Sub-agents](subagents.md)).
- **What needs you** says so in amber, its words and its age, where it is: a task's row,
  or the header of a coordinator blocked at a prompt, which says the prompt; what stopped,
  in red ([The look](web-look.md#the-rows)). A section opens by itself when something in it
  starts to need you (or stops); a closed one shows its counts. The counts at the top are everything's, in words ("2 need
  you", "1 stopped", "3 ready"), with an arrow when some are scrolled out of sight that way, always on one line:
  press one to go to the next of its kind, the one waiting longest first. The tab's title
  counts what needs you or stopped, or else what's ready. The sidebar updates with each
  `fleet` event, in place: it keeps its scroll place, the keyboard's and what's moving.
- **Its order is yours**: drag a section by its header (with a mouse or trackpad, at any
  width over 720 px), or press alt and an arrow on it. A drag starts after 5 px, so a
  press is still a press, and the arrow only opens and closes. While a drag lasts the
  header is in your hand, its tasks hidden, a line shows where it lands, and the list
  scrolls near its edges; Esc, or letting go outside the list, puts it back. What happens
  meanwhile is drawn once you let go; a section that goes ends it. Tasks within a section,
  Done and Quiet aren't moved. The order is kept in the browser: a coordinator that's new
  goes after the others, and one that comes back has its place (the latest 50 to go have
  theirs kept). A repository's only coordinator has the place of the one before it,
  whatever its number; with two or more, a new number is a new coordinator. **Default
  order**, at the list's end, goes back to the server's; it's there only when yours
  differs. `j` `k`, the arrows, Tab and the counts' arrows go by what's shown; `n`, ⌘K and
  the counts' own steps stay by how long something has waited.
- **Its keys** are the board's letters, from anywhere on the page, for the sidebar and the
  task that's open ([Keys](#keys)); `?` lists them.
- **The sidebar's width** is set by dragging its inner edge (its right one, or its left
  once [it's on the right](#the-columns-sides)): from 260 px to what leaves
  the main part 420 (Esc during a drag puts it back, and a double-click sets the usual
  356). The edge takes the keyboard too: left and right move it 16 px (toward the main part
  narrows it), Home and End go to
  its limits, Enter sets the usual. The list keeps its place meanwhile. A window too small
  for the width shows what fits, and a bigger one has it back.
- **The sidebar can be hidden**, at desktop width: by the button at the right of its top
  row (its left, on the right), by `[`, or by ⌘K's row "Hide the sidebar" (found by a search each of whose words,
  but "the", starts "hide", "sidebar", "collapse" or "expand", so "hide the sidebar" finds
  it too; after the rows it finds). The main part then has the whole width (Mission's two columns, or a
  chat), and a button at the left of its header (its right, on the right) shows the sidebar again, as `[` and ⌘K's
  "Show the sidebar" do, at the width it had. That button has what needs you and what
  stopped as the counts at the sidebar's top have them, an amber chip and a red one with
  their numbers (the whole count in its label), updated with each `fleet` event, so
  nothing waits out of sight. The keyboard in the sidebar goes to that button when it's
  hidden, and from it to the sidebar's button when it's shown. Hidden, the sidebar's
  letters (`j` `k` `h` `l`) and `t` do nothing; `n`, `m` and ⌘K go where they always do.
  It slides out and in, in 0.2 s, what's in it cut off at its width rather than wrapped
  (none with reduced motion), and a chat at its end stays there. Hidden or shown is kept
  in the browser (`side-hidden`), from the first paint, as the width is (`width.js`). A
  phone is unchanged: there the list is a screen of its own, with no button to hide it,
  and `[` does nothing.
- **⌘K** (ctrl-K) finds any row by ID, title or repository, in the server's groups (Needs
  you, Active, Done); its first row is Mission (found by its name too), then the next
  that needs you. **n** ([Keys](#keys))
  goes straight there, and on to the next each time: what needs you or stopped
  first, then what's ready or finished, then a coordinator blocked at a prompt. Going to a
  row opens its section.
- **What's open and closed**, the sections' order, the sidebar's width, its side and whether it's
  hidden are kept in the browser, as the theme is; with its storage refused they last for
  the visit. A page opened
  with no address opens on [Mission](#mission), in that address's place (Back doesn't come
  to it again); on a phone it opens on the list.
- **The address** names what's shown: `#mission`, `#bullpen/BP-3` (a task's worker),
  `#bullpen/BP-3/reviewer` (its reviewer, once it has one: the header switches between
  them), `#bullpen/c1` (a coordinator), and with `/term` at the end its pane's screen
  (`#bullpen/BP-3/term`). A link to it opens it.
- **The chat** reads `/api/chat/{repo}/{id}?who=` and then the `chat` events for it: your
  messages and the coordinator's as bubbles (a paste folded to its line count), bullpen's
  news lines and its own messages to a worker (the task each names is a link), what the
  agent said, each run of tool calls as one line that opens on a click, dividers ("Worked for 4 min 38 s", "Conversation
  compacted", "Interrupted"), errors in red, the cards that ask (below), and [the working line](#the-working-line). What the agent said is the item's `html` (escaped by the server), else its
  text as plain text; everything else goes in as text. A server that doesn't serve
  chats yet gets "Chat isn't served yet".
- **News** is a card with a quiet rule down its left, "bullpen" on it, and a row for each
  line (`news.js`, which keeps the shapes of the lines [news](news.md) writes in one place).
  The chief's digest has its heading over the rows, naming the repository when there's one,
  and in a digest from several each row starts with its repository as a tag. A row has a
  mark for its kind (green check: ready; green diamond: accepted, finished or closed; amber:
  needs the person, at a prompt, or review still asks for changes; the working ring:
  started; else a dot), its words in the page's text face with each task's ID a link to
  its chat, and under them, quieter, the details: what's in the brackets at its end, the
  findings and the risk. A path shows its file name, in the monospace face, with the whole
  path in its tooltip. A coordinator's message to the chief (`c1 sent the chief: ...`) is a
  quote from it, "c1 to the chief", cut to 4 lines with "more" to open it (kept open over a
  redraw), and its `bullpen chief replies` note under it. Whether one is cut is known only once
  it's laid out, so it's kept over a redraw, as open is: drawn again without its "more", the
  chief's chat, full of them, would fall short of its end at each message sent and each
  reply, and stop following, and one scrolled up near its end would be pulled down. When one
  is newly cut (a new quote, a narrower column), a chat at its end stays there. A line of no shape it knows is
  its text, wrapped, with nothing taken out. Copying from a card gives its text as it came:
  each line a row touches, whole, and a path or a piece of code whole.
- **The header** is one bar saying what's shown: its mark, its title on one line (whole in
  its tooltip), and under it its ID, where it stands, the model (the worker's, or in a
  reviewer's chat the reviewer's) and its repository, when the title doesn't name it. On
  its right are Worker/Reviewer (once there's a review), `>_`, and `⋯` with Open in Rex
  and a coordinator's Hand off… (when there's one: [Acting from the
  page](#acting-from-the-page)). The role is said only where nothing else does (a
  reviewer's chat with no review to switch from). A
  `fleet` event redraws it in place: an open menu stays open, with the keyboard.
- **The strip**, right above the message box, in the chat and in `>_`, has what there is to decide,
  and is there only when there's something to do: where the task stands in a word (Ready, Finished,
  In review, Stopped, Queued), then a ready task's risk (its reason in the tooltip), the size of its
  change and its pull request, or "Local branch"; a finished one's the same; in review, which round;
  a stopped one's why; what a queued one waits on; and their buttons, Drop among them. Accept and
  Drop ask in it, in place of its buttons ([The look](web-look.md#the-strip-and-its-question)). A
  task that needs you has its card in the chat, and no strip. A chat (or a screen) at its end stays
  there when the strip comes and goes.
- **`>_`**, a button in the header, shows the agent's pane's screen in place of its
  chat, and is pressed while it does (it goes back to the chat): the end of it, in its colours, on a dark terminal panel, the same in every theme, in a
  monospace face sized so 80 columns (or its widest line) fit across, from 13 px down to
  9 (11 on a phone); narrower than that, it scrolls sideways. It updates with each `screen` event
  (the stream is opened again with `screen=1`, from the chat's `cursor`, so the chat
  misses nothing meanwhile). Under it are the prompt's options as keys, when its agent
  waits at one, pressed as a card's are (`answer`, with the prompt's ID, so a prompt that
  changed meanwhile is refused and nothing is pressed: [Prompts](#prompts)), and the
  chat's composer (`tell`, or a coordinator's `say`). No other keys.
- **On a phone** (720 px wide or less) the sidebar is a screen of its own, as wide as the
  phone, with the row you were on outlined, and a chat has a back button to it. Worker/Reviewer is a row under the
  header, the strip's words are on one line and its buttons on the next, 44 points tall with
  the one that moves it on (Accept, Close, Resume, Start) the widest, a card's options are at
  least 50 points tall, and a drawer takes the whole screen. The page never scrolls
  sideways: a wide table, code and the pane's screen scroll in their own boxes. On any
  touch screen the inputs are 16 px, so Safari doesn't zoom in, the header's and the
  strip's buttons are 44 px, and the page keeps clear of
  the notch and the home indicator (`env(safe-area-inset-…)`).
- **What scrolls** is the page's own boxes (the sidebar's list, the chat, the chief's chat
  and the fleet), never the page itself or a column beside them: where scroll bars always
  show (macOS's "Always", or a mouse plugged in), a chat has one, and the page none. What's
  read out to a screen reader is in the page's top corner, out of sight, not under its
  last line, where it would make the page a pixel too tall. The message box is as tall as
  what's typed in it, up to its most, and scrolls only past that: its line height and
  padding are whole pixels (22 + 5 + 5 makes its 32, 24 + 7 + 7 a phone's 38), since its
  height is set from a measure in whole pixels, and a fraction over would be a scroll bar.
  Its chat at its end stays there as it grows and shrinks, the chief's too; one scrolled
  up stays where it was.
- **Scroll bars show only while their box scrolls** (`bars.js`), as macOS's overlay ones
  do, where the system draws classic ones (macOS's "Show scroll bars: Always", or a mouse
  plugged in; Windows; Linux): on load the page measures a scroll bar, and only if it takes
  room does it change anything, so overlay bars and a phone's are left as they are. Every
  box that scrolls then keeps its bar's room, so nothing shifts, with a clear thumb on a
  clear track. Its thumb shows while it's scrolled by hand (a wheel, a trackpad, a key, a
  drag on the bar) and fades out a second after it stops, at once with reduced motion; and
  while the pointer is on its bar, so it can be grabbed. A scroll the page makes itself (a
  chat following what comes in, or opened from a row) shows none: a box's scroll counts as
  the person's within a second of a wheel or a press in that box, or a key while what has
  the keyboard (else what was last pressed) is in it, or while a button pressed in it is
  held. Typing in the message box doesn't show the chat's thumb as the chat follows. The thumb is the theme's
  `--ink-2` at 45%, in its light side and its dark. It's `scrollbar-color` (Chromium 121 on,
  Firefox), and `::-webkit-scrollbar` where that isn't supported (Safari), as wide as the
  bar measured. Its limits: in Safari the thumb goes at once, not fading, since the
  scroll bar's pseudo-elements don't transition; the bar's place is found as a left-to-right
  page has it (on the right, and at the foot); and the page measures again, with its own styling of
  the bars taken off, when its window gets focus, so a mouse plugged in or taken out
  meanwhile counts from then.
- **Its colours** are a theme's, in its light or its dark side, picked from the sidebar's
  button at the top (a moon, or a sun in the dark) or with `t` ([Themes](#themes)).

### Mission

Mission (`web/src/page/mission.js`, its inbox `inbox.js`, its panels `panels.js`, the chief `chief.js`, its tabs on a phone `tabs.js`) is the page's
home, `#mission`: the whole fleet, as [mission control](mission.md) has it in Rex, from the
snapshot, with the panels the server works out ([the design](prd/mission-web.md)). Its row heads the sidebar, above the first section, with
what waits there in its words ("2 need you · 1 stopped · the chief asks 1 · 3 ready · chief working", the amber first), and the
arrows go to it as to any row; `m` goes there from anywhere on the page, and so does ⌘K's
first row.

- **The header** is "Mission" and mission control's top line ("1 coordinator blocked · 2
  need you · 3 ready · 4 of 11 running · 3 repos"), what waits on you in amber, with the
  time on its right.
- **The inbox**, first, is what needs you across repositories in one list: tasks that need
  you or stopped, then coordinators blocked at a prompt, then what's ready or finished,
  each the longest waiting first. Each row is a sidebar row (its mark, its repository's
  name, its ID, title, age and words: [The look](web-look.md#the-rows)); a coordinator's
  says "c1 is blocked at a prompt", with its prompt. Its heading stays at the top while the
  fleet scrolls. With nothing in it, one line says "Nothing needs you", and what's running.
- **Its rows act in place**, with the strip's commands and questions ([Acting from the
  page](#acting-from-the-page)): a ready one has Diff (the drawer, over Mission) and
  Accept, a finished one Close, a stopped one Resume; Accept and Close ask first, in the
  row, and `y` answers. A row at a permission prompt (a task's, or a coordinator's
  own) has the card's command band and the prompt's options, read from `/api/prompt` when it comes to need you and
  again after each press, pressed with the prompt's ID, so one that changed is refused and
  said. One the coordinator asks about (`bullpen ask`) has a line to reply on, sent with
  `reply`, its answer shown on the row as a card's is. A press anywhere else on a row opens
  its chat.
- **A card for each repository**, in the sidebar's order: its name and folder, how much of
  `max_running` it uses ("3 of 3 running · 1 queued", amber when every slot works and more
  wait), its coordinators (each with its mark, state and what the watcher says it's doing),
  how many of its task files don't parse, and its open tasks not in the inbox, a line each
  in the board's order, with their words. Past five, "and 4 more" opens its coordinator's
  chat. A coordinator gone, or a repository with none, is said in amber with **Start**,
  which runs `bullpen up` there (the `up` action). One a usage limit holds says so in amber
  ("At Fable's limit, resets 3:00 PM (Claude Code)") with **Hand off to** the other agent,
  cold, asked first in its line ([Handing a coordinator off](#handing-a-coordinator-off)).
  The cards are a grid, in that order:
  three columns where the fleet is 1,080 px wide or more, two from 600 px, one under it. A
  card that lists three tasks or more spans its row, so its titles and words keep a line
  each; a smaller one (its coordinator, and no task or one or two) takes a cell, and the
  cards of a row are as tall as its tallest. In a card under 560 px its folder shortens
  beside its name ("…", the whole path in its tooltip), how much it runs goes under its
  name, and a task's words go under its title, which, wider than a phone, takes two lines
  at most (on a phone it keeps one line, ending in "…").
- **The panels**, under the cards ([below](#the-panels)): Usage limit and Health, then
  Throughput and Backlogs and PRs, two to a row.
- **The chief's log**, last (once a chief was started): [The chief](chief.md#on-bullpen-web).
- **The chief's column**, on the right, or the left once [moved](#the-columns-sides) ([The chief](chief.md#on-bullpen-web)). Under 1,100 px of main
  part it's a drawer from its side, opened by the header's **Chief** button (its mark,
  and how many asks wait), with its chat at its end. Beside the fleet, a chat opened from Mission takes the fleet's place, and the
  chief's column stays ([A chat beside the chief](#a-chat-beside-the-chief)).
- **The fleet is laid out by its own width** (`mission.css` and `panels.css`, container
  queries on `#fleet`), so beside the chief, with the sidebar hidden and in either order it
  fits what it has. Under 1,080 px the repositories' cards are two to a row, under 600 one
  ([above](#mission)). Under 720 px the panels are one to a row. Under 600 px an inbox row's
  age and buttons go under its text, its title takes two lines at most, ending in "…",
  and a card's task line has its words under its title. A card's header wraps, and in a
  panel a line's title keeps 10 em before what follows it wraps under it. Without the
  chief's column the same widths hold: in a wide window the fleet is as it was, and in a
  narrower one (the chief a drawer, or hidden) it takes the same narrow layouts. A phone
  keeps its own layout.
- **The chief's column's width** is set as the sidebar's is (`width.js` has both): by
  dragging its inner edge (its left one, or its right on the left), from 320 px to what leaves the fleet 560 (Esc during a drag
  puts it back, a double-click sets the usual 430), or with the keyboard on that edge:
  each arrow moves it 16 px (toward the fleet widens it), Home and End go to its limits, Enter sets the
  usual. It's kept in the browser (`chief-width`), from the first paint; a window too
  small for it shows what fits, and a bigger one has it back.
- **The chief's column can be hidden**, as the sidebar can: by the button at the right of
  its header (its left, on the left), by `]`, or by ⌘K's row "Hide the chief" (found by a search each of whose
  words, but "the", starts "hide", "chief", "column", "collapse" or "expand"; "hide the
  chief" finds it). The fleet then has the whole width, and a button at the right of
  Mission's header (its left, on the left) shows it again, as `]` and ⌘K's "Show the chief" do, at the width it
  had; so does `c`, and a press on an inbox row of an ask about no task. That button has
  how many of the chief's asks wait, an amber chip (the count in its label, "it asks you
  2"), updated with each `fleet` event. The keyboard goes from one button to the other, it
  slides out and in as the sidebar does, and hidden or shown is kept in the browser
  (`chief-hidden`), from the first paint. Where it's a drawer, and on a phone, it's
  unchanged: there's no button to hide it, `]` does nothing and ⌘K has no row for it.
- **On a phone** (720 px wide or less) the sidebar's list is still the first screen, with
  Mission's row at its top, and Mission is a screen of three tabs under its header, with
  the back button to the list:
  - **Inbox**: the inbox, then the repositories' cards, one to a row. A card's folder
    shortens beside its name ("…", the whole path in its tooltip), and how much it runs
    goes under its name, so a long folder stays inside the card. The tab says how many rows
    the inbox has.
  - **Chief**: the chief's column, the whole screen, with its message box at the bottom,
    clear of the home indicator. The tab has the chief's mark and how many of its asks wait;
    `c` goes to it, and so does a press on an inbox row of an ask about no task (a
    coordinator's prompt, say), whose card is in its chat.
  - **Panels**: the panels that are on, one to a row, then the chief's log. Their switches
    are the header's **⋯** menu (Usage limit, Health, Throughput, Backlogs and PRs, each
    checked while it's on), which stays open while you switch, until `esc` or a press
    elsewhere; each panel's ✕ switches it off too.

  The tab you're on is kept in the browser (`mission-tab`), and each of Inbox and Panels
  keeps where it was scrolled to while the page is open. The arrows go between the tabs.
  Wider than a phone there are no tabs and no ⋯: the fleet and the chief are side by side,
  or the chief is a drawer.

### The columns' sides

The sidebar and the chief's column each go on the left or the right of the main part
(`width.js`): the sidebar on the left and the chief on the right to begin with.

- **⌘K moves them**: its rows "Move the sidebar to the right" (or the left) and "Move the
  chief to the left" (or the right), under The page, found by a search each of whose
  words, but "the", starts "move", the column's words ("sidebar"; "chief", "column"),
  "to" or the side it goes to ("move", "move the chief", "sidebar right"). An unsearched
  ⌘K hasn't them: a side is picked once, not every day. The chief's is there only where
  its hide row is, where the chief's column is beside the fleet or [a chat](#a-chat-beside-the-chief).
- **Four arrangements**: the sidebar, the fleet, the chief (the default); the sidebar, the
  chief, the fleet; the fleet, the chief, the sidebar; the chief, the fleet, the sidebar.
  With both on one side the sidebar is the outer one: the chief's column is Mission's,
  under its header, in the main part.
- **What follows a column** to its side: its handle, on the edge that faces the main part
  (the chief's, the fleet), whose arrows move that edge the way they point; its hide
  button, at the end of its header that mirrors where it was; the button that shows it
  again, at that side's end of the main part's header (with both on one side, the
  sidebar's the outer one); its icon, turned round; its slide; and under 1,100 px the
  chief's drawer, from its side. `[` and `]` stay its keys, and Tab goes through the page
  in the same order wherever they are: the sidebar, then the main part.
- **Kept** in the browser (`side-at` and `chief-at`, "left" or "right"), from the first
  paint, as the width is. A column keeps its width, and hidden or shown, when it moves.
- **A phone is unchanged**, whatever side is kept: the list is a screen of its own,
  Mission's chief a tab, and ⌘K has no row to move either.
- **The chief's column goes with a chat** where it's beside the fleet ([below](#a-chat-beside-the-chief)):
  on its side, at its width, hidden or shown, and its rows in ⌘K are there too.

### A chat beside the chief

Where the chief's column is beside the fleet (1,100 px of main part or more, not a phone)
and shown, and the chief runs, a task's or a coordinator's chat opens in the fleet's place,
and the chief's column stays as it is: its chat, where it was scrolled to, what's typed in
its box. A press on an inbox row, a repository card's line, a row of the sidebar or ⌘K's
does it, as does any link to a chat.

- **The opened chat is the whole chat**, as it is without the chief: its header and `⋯`,
  the strip (Accept, Diff, Tour and the rest), its stream, cards, composer, working line,
  suggested message and `>_`. The drawer, the tour and a question open over it, not over
  the chief. Its address is its own (`#bullpen/BP-3`), so a reload has it back beside the
  chief, with what was typed in each box, and the back button goes where it was.
- **Back to the fleet**: **Mission** at the start of its header, with how many need you
  and how many stopped (amber and red chips, as the sidebar's button has, said in its
  label), `esc` once nothing else takes it (nothing open, the keyboard not in a box), and `m`.
- **Two chats at once** (`lanes.js`): the chief's and the opened one each have their own
  event stream (`watch=chief` and the chat's), chat, composer and the words under it, prompt
  cards, working line, suggested message, Send now and `>_`. Each composer's `⏎` and `⌘⏎`
  send to its own agent; a card answers its own; a letter goes to the opened chat's task
  (`a`, `v`, `g` and the rest), `i` to its box, and `c` to the chief's. The chief's `>_`
  beside a chat shows its screen in its column and leaves the address the chat's. The
  stream that hears the snapshot and the actions' ends is the opened chat's.
- **Without the chief's column** (hidden, a chief not started or gone, under 1,100 px of
  main part, a phone) a chat is the whole main part, as ever, and the chat's header has no
  Mission. `]`, ⌘K's "Show the chief" and `c` show the column beside it; `]` hides it again.
  A window made narrower than that takes the column away, and wider brings it back.

### The panels

Mission's four panels (`web/src/page/panels.js`) are under the repositories' cards, two to
a row and paired by height: Usage limit and Health, the short ones, then Throughput and
Backlogs and PRs. A row's panels stretch to the taller one, so their bottoms line up; with a
panel switched off, the rest close up in that order, and a lone last one spans its row, so
no cell is left empty. Under 720 px of fleet they're one to a row. A row of switches is over them, one a
panel (on a phone, the header's `⋯` menu: [Mission](#mission)), and a ✕ on each that switches it off too. Which are off is kept in the browser
(`panels-off`), as the sidebar's order is; all four are on to begin with. The page asks
only for those on: Mission's stream names them with `panels=` (none at all with every one
off, and a chat's stream names none), and is opened again when a switch changes, so a panel
that's off costs the server nothing ([below](#the-panels-data)). Each says "Reading…"
until its first `mission` event comes.

- **Usage limit**: "Clear", with when the last limit was hit and when it reset, or "At the
  limit" in amber, with a line for each limit in force (the usage limit, or a model's own,
  like Fable's: [Usage limit](usage-limit.md)) saying when it was hit and when it resets,
  and the tasks waiting for a reset (each opening its chat); then the agents running now,
  which spend it ("3 workers · 1 reviewer · 1 coordinator"). Each limit's **Clear** asks
  first in its own line ("Clear it?", as Drop does), then runs `bullpen limit --clear
  SCOPE` (`POST /api/limit/{scope}/clear`): the limit is forgotten as if it had reset, and
  what waited for it is continued. What it said is a toast. A coordinator a limit holds
  has a line under it ("c1 in bullpen (Claude Code) is held by Fable's limit."), or, when
  only its pane says so, a line of its own and "At the limit" with no limit in force, each
  with a cold **Hand off to** the other agent ([Handing a coordinator
  off](#handing-a-coordinator-off)). bullpen knows nothing of the
  account's usage before a limit is hit.
- **Health**: a line for each thing that's wrong, fails (a red square) before warnings (an
  amber dot), each with its repository's name, and one about a task or coordinator opens
  its chat (the chief's, when its wait for news won't start, has neither); else "All well". Its header says when doctor last ran ("doctor 6m ago", or
  "doctor runs now…"), and **Check now** runs it (`POST /api/mission/check`).
- **Throughput**, the last 7 days: how many tasks closed (accepted, closed, dropped) and
  the median from added to closed, a bar a day, where the time went as one bar of shares
  with its legend, review rounds and trips back per task, and each repository's closed
  count and median (or why its stats can't be read), in the sidebar's order. A press opens
  nothing: `bullpen stats` says more.
- **Backlogs and PRs**, a repository each, in the sidebar's order: the backlog's length, how
  many items ask for a yes, the issues to judge (with `issues` on); its tasks' open pull
  requests, each with its checks and new comments, opening the task's chat; the items that
  ask (the first ten, then how many more); and the next on the list. An item that asks
  has **Keep** and **Drop**: Keep runs `bullpen later ITEM --keep`, and Drop asks first in
  the item's own line ("Drop it?", as the board's `n` does), then runs `--drop`. What it
  said is a toast, and the item goes from the panel at once.

### The panels' data

Mission's four panels ([the design](prd/mission-web.md#the-panels), decisions 10 to 14)
are the server's to work out (`web/src/mission/`), each only while a page wants it: a
stream with `panels=` names those it shows, and `GET /api/mission?panels=` asks for some
once. A panel no page wants is never read, and what it kept goes; with no page on Mission,
nothing is, and the worker sleeps until a page wants one. While any is wanted, one worker works out those wanted once a second and
whenever the snapshot changes, and a stream gets a `mission` event with its panels when
one of them changed (as JSON, compared as the snapshot is). Each is a few KB:

- **`limit`**: `{limited, last, waiting, agents}`. `last` is the limit `limit.json` notes
  (`{at, resets, text}`: it stays there after its reset), null when none was ever hit;
  `limited` says whether it's in force now (until its reset, or 5 hours with none known),
  `waiting` the tasks whose agent stopped at it (`{repo, id, title}`), and `agents` how many
  spend it now: `{workers, reviewers, coordinators, chief}`, the tasks working and in
  review and the coordinators working (the chief once the snapshot has one). bullpen
  knows nothing of the account's usage before a limit is hit.
- **`stats`**: `bullpen stats --json --since <six days ago>` in each repository, across the
  fleet: `days` (the last 7, oldest first, `{day, accepted, closed, dropped}`: a task closed
  with its branch kept is `closed`), `count` and `median` (seconds from added to closed),
  `shares` (where the time went, in percent: `working` with rebasing, `review` with waiting
  for one, `person`, `coordinator`, `stalled`, `queued`), `rounds_per_task` and
  `trips_per_task` (null with none to count), and `repos`, each `{repo, count, median}` or
  `{repo, error}` (one with a task file that doesn't parse can't say). A repository's stats
  are run again only when a task there closes (the snapshot's closed tasks change), its
  task files that don't parse change, or the day does; a run that failed is run again 10
  seconds on, so a cause that's gone (a build under way) doesn't stay on the panel.
- **`backlog`**: `{repos}`, each `{repo, length, asks, next, asking, issues, prs}`: the
  backlog's open items, how many ask for a yes, the next kept one, the first ten that ask
  (`{id, title, by, issue}`, `issue` the GitHub issue's number for one read from an issue),
  with `issues` on how many of those came from issues (else null), and its tasks' open pull
  requests (`{id, title, status, pr, name, checks, feedback}`: `checks` passing, failing,
  running or null and `feedback` the new comments, as `_prs` last followed them; the server
  never calls `gh`). A backlog.json is read again only when it changed.
- **`health`**: `{lines, doctor}`. Each line is `{level, kind, repo, id, text}`, `fail`
  ones first, then `warn`: from the snapshot each second, task files that don't parse
  (`broken`), a coordinator gone (`gone`) or blocked at a prompt (`blocked`), a repository
  with every `max_running` slot working and tasks queued (`full`), a worker gone
  (`agent-gone`), a reviewer stopped without a verdict (`verdict`), an agent with no
  progress (`stuck`) and a task its coordinator triages (`triage`); then doctor's FAIL and
  WARN checks with their fix (`doctor`, its repository null for the setup's), which is
  where the watcher not running and a build older than its source (this server's too)
  come from. `id` is the task or coordinator, whose chat the line opens, or null.
  `bullpen doctor --all-repos --json` runs in the background when the panel is first
  wanted and then at most every 10 minutes while it is, one at a time, and at once on
  `POST /api/mission/check`; `doctor` says when it last ran (`at`), whether it runs now and
  what stopped it (`error`), and its lines stay until the next run.

### A newer page

After a rebuild `bullpen web` starts again and an open page's stream reconnects, but the page
goes on running the scripts it was loaded with. The page has a version, the hash of its own
files (`web/src/page/`, each one's name and bytes, its icons too; `web/src/page.rs`), so a rebuild that
didn't change them is the same one. `index.html` is served with it, and every event stream
says the server's first, as a `page` event, `{version}`. When the two differ
(`web/src/page/update.js`) a quiet notice says "This page was updated.", with **Reload** and
a ✕: under the sidebar, or on a phone above the chat (under the list). It has room of its
own, so nothing is under it. It takes no keyboard focus, and a screen reader hears it once for
a version (and each time a press of Reload is held back because it would lose something, why).
Put away with ✕, it stays away for that version; it goes when the server has this
page again. The page never reloads by itself.

- **Nothing is lost by it.** The chat shown, what's typed in its message box and in reply
  lines, and what was sent from the page and isn't in its chat yet (the messages that weren't
  sent, with why, Retry and Edit; one whose fate isn't known) are there after it. They're kept
  in that tab's session storage only from when the page goes to when the next is drawn, so
  another tab, or a copy of this one, has none of them. The browser's own reload keeps them too.
- **Nothing is sent by it.** Reload waits, and says so, while a message is on its way (a
  minute at most), and while the page is Reconnecting (there's no page to load). One whose
  fate isn't known is said beside Reload, and stays as it is. The browser's own reload doesn't
  wait: a message on its way then isn't known to be sent, and those that waited behind it
  weren't; each has its Retry.
- **With the browser's storage refused**, and something typed or not sent, Reload says it
  would be lost; pressed again, it reloads.
- **No file is stale after it**: each is served `no-store`.

### Themes

The button's menu has two choices, kept apart in that browser: Light, Dark or System (the
system's, as it changes), and the theme. Each theme shows a few of its own colours, in the
side it would show now. One pressed applies at once and the menu stays open, to try another.
The arrows move in it, `⏎` chooses, `esc` closes it (as does a press or Tab out of it). With
nothing kept, or something that isn't a theme, or the browser's storage refused, it's Bullpen
and System, and what's picked then lasts for the visit.

| Theme | Light | Dark | Based on |
| --- | --- | --- | --- |
| Bullpen | | | its own, the default |
| Catppuccin | Latte | Mocha | Catppuccin's palette (Mocha's blue is a little deeper) |
| Gruvbox | light | dark | Gruvbox's palette (its aqua is the green, as its own is too near its yellow, and its blue is made bluer, as that's near the aqua) |
| Rosé Pine | Dawn | Main | Rosé Pine's palette (it has no green, so that one is ours, and Dawn's blue, its pine, is a little stronger) |
| Solarized | light | dark | Solarized's palette (its green's hue turned 18° from its yellow's) |
| Tokyo Night | Day | Night | Tokyo Night's palette (Day's text is the Light one's, as Day's is blue, and its amber is Day's orange, as its yellow is a brown; Night's blue is a little deeper) |
| High contrast | | | black and white, its text at 7:1 |

- **The colours mean the same in each**: amber needs you, red stopped or risky, green ready,
  blue in review, none of them the theme's accent (the focus ring, and the filled buttons that
  aren't Accept). Bullpen's accent is its blue, as it always was. The marks keep their shapes,
  and in review's blue is kept apart from working's grey, as their marks are the same shape.
- **What's off looks off**: in Bullpen it's faded, in the others, where its words have to be
  read, it has no fill and a dashed edge, and its words and key are the quiet ink. A message
  that's waiting is the same: a dashed edge in place of its fill.
- **They can be read**: text is at least 4.5:1 on what it's drawn on (7:1 in High contrast),
  marks, bars, focus rings, the outline of what's selected and a card's edge 3:1. Where a
  published colour falls short its lightness is moved until it's enough: the light sides'
  amber, green, red and quiet greys mostly (darker), and in the dark Gruvbox's, Rosé Pine's
  and Solarized's red or blue (lighter). Bullpen's own two sides are as they were: their
  quietest grey, the light side's amber and its edge, the outline of what's selected and the
  words in a button that's off are below that.
- **A theme is two blocks of `web/src/page/themes.css`**, the same tokens in each, and a line
  in `themes.js`; every other rule uses the tokens. `tests/test_web_themes.py` checks both and
  measures the main pairs. `>_` is the same dark panel in all of them.

### Icons

The page's mark is the iPhone app's (`ios/`, its app icon): four rounded tiles, the last one
amber, as a task that needs you is. Each is in `web/src/page/`, served at its name.

| File | What it is | Where it's used |
| --- | --- | --- |
| `favicon.svg` | the tiles alone, at 16 px: the page's ink on a light tab bar, its dark side's on a dark one (a `prefers-color-scheme` query inside it), amber in both | a tab, in the browsers that take an SVG |
| `favicon-32.png` | the tiles on a dark rounded square, which reads on either bar | a tab, in those that don't |
| `favicon.ico` | the same, at 16 and 32 | asked for by browsers and other programs unbidden, so it isn't linked |
| `apple-touch-icon.png` | the app icon's light side at 180 px, opaque (iOS fills what's clear with black) | the iPhone's Home Screen and Safari |

- **The SVGs are the sources.** `favicon.svg` is served as it is; the PNGs and the ICO are
  drawn from `web/icons/badge.svg` and `web/icons/apple-touch-icon.svg` in headless Chromium by
  `python3 web/icons/make.py`, which needs what the page's checks need
  ([Tests](tests.md#the-pages-checks)). Run it after changing either, and commit what it
  writes. The colours are Bullpen's own (`themes.css`): `--ink` and `--amber-edge` in the
  light, `--ink` and `--amber` in the dark, on `--page`.
- **The SVG has its own CSP**, `default-src 'none'; style-src 'unsafe-inline'`: the page's
  would refuse its `<style>`, and opened by itself it would be black on any background.
  Nothing in it can run. Every other answer has the page's.
- **They're served `no-store`**, as every file of the page is, and they're in its version.

### Keys

The letters are the board's ([Board](board.md)). They're for the page only: none is sent to
an agent's pane.

| Key | Does |
| --- | --- |
| `j` `k` | highlight the next or previous row of the sidebar, from the one highlighted, or with none the row that's open. The highlight is the keyboard's place (its focus ring): it opens nothing, and a redraw keeps it. Rows in a closed section are skipped |
| `⏎` | open the row highlighted |
| `h` `l` | close or open its section: `h` goes from a task to its header first, `l` from an open header to its first task |
| `↓` `↑` `←` `→` | the same as `j` `k` `h` `l`, once the keyboard is in the sidebar; `Home` and `End` are its first and last row |
| `alt+↑` `alt+↓` | on a section's header, move the section one place up or down; the header keeps the keyboard, and its new place is said to a screen reader. Not for one in Quiet |
| `m` | go to [Mission](#mission) (from [a chat beside the chief](#a-chat-beside-the-chief), back to the fleet) |
| `c` | on Mission and [beside a chat](#a-chat-beside-the-chief): the cursor in [the chief](chief.md#on-bullpen-web)'s message box, its drawer (on a phone, its tab) opened first, or its column shown when it's hidden |
| `n` | open the next that needs you |
| `⌘K` | jump to any row (or `ctrl-K`) |
| `[` | hide the sidebar, or show it again ([at desktop width](#the-page)) |
| `]` | hide the chief's column, or show it again: on Mission ([where it's beside the fleet](#mission)), and [beside a chat](#a-chat-beside-the-chief) |
| `a` | ask to accept the task that's open, or to close a finished one |
| `d` | ask to drop it |
| `y` | yes to the question on screen |
| `esc` | one thing a press, the one on top first: close ⌘K, the list of keys, the `⋯` menu, the question (as Cancel), a comment being written in the tour, or the drawer or the tour, put the [suggested message](#the-suggested-message) away, or leave the message box or a reply line; with none of those, from [a chat beside the chief](#a-chat-beside-the-chief) back to Mission |
| `v` `g` | its diff, its [tour](#the-tour) |
| `→` `j`, `←` `k` | in the tour: the next step (then the end), the step before |
| `c` | in the tour: comment on the step (`⏎` adds it, `shift+⏎` starts a new line) |
| `s` `r` | start it, when it's queued; resume it, when it stopped |
| `i` | the cursor in the message box |
| `⌘⏎` | in the message box (or `ctrl+⏎`): send it [now](#send-now). An idle agent takes `⏎` and `⌘⏎` the same. It does nothing anywhere else on the page |
| `tab` `→` | in the empty message box with a [suggested message](#the-suggested-message): put it in the box. Otherwise Tab moves on as ever; `shift+tab` always leaves the box |
| `t` | pick [the theme](#themes), and light or dark: nothing on a phone's chat, where there's no sidebar, nor with the sidebar hidden. (On the board `t` tells an agent; here that's `i`.) |
| `?` | the list of keys, and away again; the sidebar's `?` button opens it too (not on a phone) |

- **A letter does what the task's button for it does** (in the strip; its tooltip has the key), to the
  task that's open, never the row highlighted; nothing when that button isn't there or is
  disabled, nor while the page is Reconnecting.
- **Accept takes two keys**: `a` only asks. The question is the task's it names: it closes
  when another is opened, or when that one isn't as it was (it was ready, and isn't now).
  One that changes while it shows (its words, red, the task's risk or its review's verdict)
  takes no `y`, Enter or Space for a second after, by when that key went down (so a Space
  held over the change is no answer, whatever else is pressed); nor does one that ⌘K,
  the list of keys or the themes' menu was over. A press with no key (a screen reader's,
  voice control's) waits that second too, by when it was made. `y` waits for Reconnecting
  to pass.
- **Drop anyway has no key**: `y` doesn't answer it and Cancel has the focus when it opens,
  unless you're typing: in a text field, or on after it went. Then the cursor stays. Click
  it, or Tab to it.
- **A held key does nothing** after its first press, but for `j` `k` and the arrows: a held
  Enter doesn't press the button a question puts under it.
- **Letters do nothing** in a text field, with ctrl, alt or ⌘ held, while composing, or
  while ⌘K is open; under a question only `y`, `esc` and `?` work, in a drawer or the
  list only `esc` and `?`, and in the themes' menu only its own keys, `esc` and `⌘K`. In the `⋯` menu the arrows, `Home` and `End` go through it, `⏎`
  chooses, `esc` and Tab close it, and no letter works. What's typed on after a message or a reply is sent goes in its
  field, which is never off for it. When a text field goes from under what's typed (a card
  answered), what's typed on isn't taken for letters either, until a pause of 2 seconds
  (half a second, after a reply's `⏎`).
- **Afterwards** the keyboard is back where it was (a row, a task's button, `⋯`) or on the
  page, never in the message box. A message's answer moves it nowhere; Retry leaves it on its
  bubble, and Edit puts it in the box. A drawer has the
  keyboard when it opens, and again after ⌘K or the list, so the arrows scroll it.

## Chats

An agent's chat is read from its Claude Code transcript: a task's worker
(`/api/chat/bullpen/BP-3`, or `?who=worker`), its reviewer (`?who=reviewer`), or a
coordinator (`/api/chat/bullpen/c1`), named by its repository's name and its ID. The
transcript is the one whose session ID bullpen recorded (the task's `chat`, its
review's, a coordinator's: see [Where things live](where-things-live.md)), else the
newest in the agent's folder under `~/.claude/projects/` whose title is the agent's `-n`
name (an agent started before bullpen recorded them). A coordinator's is the one
recorded last: by `up` on its entry, or by its Stop hook when a turn ends (`config --news
wake`; `up --here` in its pane records it whatever its news). So after a `/clear` its chat
moves at the end of the next turn.

A chat matched by title is a guess, and says so in small type under its first message. A
coordinator's guess that was last written before it started, or before its last turn, is
an earlier conversation and isn't used: its chat is empty, and says why.

| Field | What it is |
| --- | --- |
| `agent` | `{repo, id, who, title, mode}`: `who` is `worker`, `reviewer` or `coordinator`; the transcript's title and permission mode, or `null` |
| `source` | how the transcript was found: `recorded`, `title` (matched by title), or `none` (no transcript yet, a guess too old to be its own, or an agent that isn't Claude Code: no items) |
| `why` | why the chat is empty, when none is recorded and its guess was too old; else `null` |
| `items` | the last 200 items, oldest first; with `before=ID`, the 200 before that item (a 404 when it isn't one) |
| `cursor` | the byte offset the transcript is read to |
| `transcript` | which transcript that is, in a word (never its name); `null` with none |
| `more` | whether there are items before these: "Earlier" asks for them with `before` set to the first one's `id` |

An unknown repository, task or coordinator is a 404, and a `who` that isn't `worker` or
`reviewer` (or a coordinator's reviewer) a 400, each with `{error}` saying why.

The items are what [the design](prd/web.md#transcripts-into-chat) lists (`brief`,
`you`, `coordinator`, `news`, `said`, `tools`, `question`, the dividers, `error`,
`queued`), each with its `id`, `at` and `kind`. What the agent said (`said`) comes as
`html`: its Markdown made into HTML by the server, with paragraphs, emphasis (around
inline code too: ``**`bullpen`**:``), inline and fenced code, lists, tables and links to
`http` and `https` addresses only.
Everything else in it is escaped text: raw HTML, a `<script>`, an image (its alt text
alone, never fetched), a link to anything but a web page (its text alone). A heading is
a paragraph in bold. The rest of an item's text is plain text, for the page to set as
text. No record leaves the server: nothing from an attachment, the session's owner, a
system prompt, an account or an e-mail address, and an AskUserQuestion's questions and
answers carry their own fields alone.

A transcript is read whole the first time anyone asks for it (about 100 ms for 20 MB),
kept while the server runs, and read on from its offset after that, to its last whole
line (a line still being written waits for the next read).

### The `chat` event

`/events?watch=bullpen/BP-3` (or `…/BP-3/reviewer`, `…/c1`) watches that chat's
transcript, and only that one. A change to it is read within about 30 ms (100 ms at
most while writes keep coming), and every watched transcript is read once a second
whatever was heard, in case a change was missed. What a read made or changed comes as
one `chat` event, `{items, cursor, transcript}`: new items, and items that changed, by their `id` (a
tool line whose call finished, a question answered, a queued message taken in). The
page puts each where the item with its `id` is, or at the end.

`cursor=N&transcript=T&source=S` are the `cursor`, `transcript` and `source` of the page
of the chat the page has: on connecting, the stream first sends what changed since then,
so nothing written between the two requests is missed (the page opens its stream once the chat is
read). When the chat is to be drawn again from the start, the event is the
whole chat as `/api/chat` answers it, with `reset: true`: its agent's conversation
moved to another transcript (its Stop hook moved its `chat` after a `/clear`), one was
found where there was none, its guess turned out to be the one recorded or (then the chat
is empty) too old to be its own, the file was written anew, the stream fell too far behind,
or its `cursor` is from before this server read the file (the page's stream reconnects
after `bullpen web` restarts, on a rebuild), past where it has read to, or another
transcript's.

### When the stream drops

A phone that sleeps cuts its stream. Every event's `id` says where the stream is: which
run of the server, the snapshot sent last, the last `done`, and how far the watched chat
is read and how it was found (`web/src/resume.rs`). A browser opening a dropped stream
again sends the last one it heard as `Last-Event-ID`; one the page opens itself (another chat, or a stream it gave
up on) has it as `last`, with the chat's own `cursor`, `transcript` and `source`.
The stream goes on from there, so nothing is lost and nothing comes twice:

- **The snapshot**: only if it isn't the one the page has; else a `ping`, at once.
- **The chat**: what changed since, as with `cursor`; whole (`reset`) when that can't be
  told (above).
- **Slow actions** that ended meanwhile (the last 64 of this run of the server's): their
  `done`. A page knows its own by its `act`.
- **The prompt, the suggestion, the turn and the screen**: as they are now, the first
  three's `null` too, so a card that went while the phone slept goes. Until the turn's
  comes the chat says nothing of it.

An `id` from before `bullpen web` started again gets a fresh snapshot, and the page forgets
the actions the earlier run took. The page opens its stream again when it's seen after being
hidden for 5 seconds (or sooner, if its stream had dropped), when it's back online, and
when it has heard nothing, not even a `ping`, for 40 seconds. A chat the server
didn't answer for is read again every 3 seconds, and when a stream that dropped is back.

## Acting from the page

Everything the page does is a `bullpen` command, the one the board runs for the same
key, run by the server in the task's repository, with `REX_BLOCK` unset so it's yours
(a `tell` is typed bare, never after `Coordinator: `). One action runs at a time per
task or coordinator: a second, from this page or another, is refused (409) while the
first runs. An action answers `{ok, said, error}`: the command's first line, or its
error. Accept, drop, start, resume, a handoff, writing a tour and sending its comments take
seconds, so they answer
`{ok, running: true, act}` at once, the task's mark spins, and what it said comes as a
`done` event, `{act, repo, task, action, ok, said, error, force}`, to every page; the one
that started it knows it by its `act`.

| Action | Body | Runs |
| --- | --- | --- |
| `tell` | `{text, send}` | `bullpen tell ID` for a task (from a reviewer's chat too: it goes to the worker, as the board's `t` does); `bullpen say --coordinator cN` for a coordinator |
| `tell` with `now` | `{text, send, now, others}` | the same with `--now --others N`: a working agent takes it in at once ([Send now](#send-now)) |
| `now` | `{text, send, others}` | `bullpen tell ID --now --queued --others N` (or `say`): a message queued in its pane already is sent now; nothing is typed |
| `reply` | `{text, send}` | `bullpen reply ID`: the answer to what the coordinator asked (`bullpen ask`) |
| `answer` | `{key, prompt}` | `bullpen answer ID KEY --prompt PID` (`--coordinator cN` for a coordinator's own prompt). KEY is `y`, `n` or an option's number (one or two digits), or where several may be chosen their numbers as `1,3`, each once; anything else is refused |
| `accept`, `drop`, `start`, `resume` | `drop` takes `{force}` | that command; `drop --force` with `force` |
| `up` | | `bullpen up`, for a coordinator that's gone, or `c1` of a repository with none (in another repository's coordinator's Rex session, `--session`, as it has none of its own): Mission's Start. What it says is what it started, not the gone ones it dropped first |
| `handoff` | `{agent, fresh, cold}` | `bullpen handoff --coordinator cN`: `--agent claude` or `agy`, or `--back` for `back`; `--fresh` and `--cold` with those. A coordinator's only ([Handing a coordinator off](#handing-a-coordinator-off)) |
| `tour` | | `bullpen tour ID`: starts writing a tour when it has none |
| `comment` | `{step, text}` | `bullpen tour-comment ID STEP -- TEXT`: a draft comment on a step of its tour (its lines kept) |
| `uncomment` | `{n}` | `bullpen tour-comment ID --remove N` |
| `send` | | `bullpen tour ID --send`: the drafts back to the worker |
| `place` | `{step}` | `bullpen tour ID --at STEP`: where you are in its tour (one past the last step is its end), which marks it toured |
| `go` | `{who}` | `bullpen go ID --switch` (`--review` for its reviewer; a coordinator's pane by `--from`): the Rex app shows the pane |

- **Typing.** The composer types to the chat's agent: a worker with `tell`, a
  coordinator with `say`. A line break is sent as a space (typing one into a pane
  would send early). `tell` never types into a prompt (its keys would answer it) or
  into something half-typed in the input box (Enter would send it along), or a box in shell
  mode, empty or not (Enter would run it): it says so and sends nothing. `say`
  types once the coordinator's input is empty, as it always has. The chief's box types with
  `bullpen chief tell`, and a reviewer's chat's to its worker, as the board's `t` does.
- **Under the box** a desktop has its keys alone, on one line: `⏎ sends`, or `⏎ queues ·
  ⌘⏎ sends now` while the agent works ([Send now](#send-now)); the chief's adds `c chief`
  (`c` comes to it from anywhere on Mission), and a reviewer's chat's says `to its worker`.
  A phone has no keys there. Both say, in their place, what came of a send (in `>_`), a
  refusal or a warning, and why the box takes nothing: "It isn't running: there's nothing
  to type to." (a closed task, or one not in the snapshot) or "Answer the card above first."
  (its prompt, with the keys above in `>_`: nothing is typed into a prompt).
- **What you send shows at once** (`web/src/page/sends.js`), as a bubble at the end of the
  chat, faint and "On its way…", before the server has answered. The box is empty and keeps
  the cursor (and a phone its keyboard), so you type on. The mark goes when the command
  says it's typed; one a coordinator's input waits with (`say`) keeps it, with its words.
  When the chat has the message its own item takes the bubble's place, each item one
  bubble's, so the same words sent twice are two. One Claude Code took as a paste is known
  too, whatever was typed around it. Antigravity takes in the messages typed while it works
  as one, a line each (Claude Code keeps them apart), so each line of such an item takes one
  bubble's place, as a whole item does. One the chat never has (a slash command)
  goes after 5 minutes, or when a later one's item comes; one a coordinator's input waits
  with, after an hour, or 5 seconds after a later one's item (the input was emptied, and the
  watcher types what waits within 3). One sent while its chat is still being read is told
  from older ones with its words by when the item says it is, on the server's clock (its
  answers' `Date`; a clock put right while the page is open is followed at the next answer).
  In `>_` the bubbles that aren't
  sent yet are over the box, and what was sent is said under it.
- **Several go in order**, one at a time for an agent (a second would be refused), each
  posted when the one before is answered. They wait as bubbles. Another agent's don't wait
  for them, and they go on while another chat is shown.
- **One that isn't sent stays**, its bubble outlined in red, with why in the command's words,
  **Retry** (it goes again, as the last one sent, as another message) and **Edit** (its words back in the box,
  before what's typed there since, and the bubble goes). Those waiting behind it aren't sent
  either, and each has its own Retry and Edit. It's there when you come back to its chat;
  while another is shown, a toast says it. Loading the page again keeps it ([A newer
  page](#a-newer-page)).
- **When the answer is lost** (the request drops, a 5xx with no answer in it, none in a
  minute) it isn't known whether it was sent, and its bubble says that. Nothing is ever sent
  again by itself: Retry is yours to press, and it's the same send ([below](#sent-once)), so
  it's typed only if it wasn't before. One the server says may have been typed all the same
  (the command failed once it was typing, or the server started again meanwhile) says so and
  why: look in its pane first, as Retry does send that one again. If its item comes (and isn't that of one known to be sent), it was sent, and the bubble
  goes; so does its mark if the answer comes after all.
- **A screen reader** hears once that a message was sent, or why it wasn't.
- **The task's actions** are its keys on the board, as buttons in the strip above the message box: a
  ready or finished task has Diff, Tour (ready only), Drop and Accept (Close when it's finished); a
  queued one Drop and Start; a stopped one Diff, Drop and Resume; one in review Diff and Tour. The
  header's `⋯` has Open in Rex, for any agent running and a coordinator (not on a phone: it moves
  the Rex app), and a coordinator's Hand off… ([below](#handing-a-coordinator-off)). Most
  have [a key](#keys). While one runs, its button says so and spins, and none can
  be pressed. Accept and Drop ask first in the board's words, red when it's risky, in the strip in
  place of its buttons (in Mission's Inbox, in the row; over the page from the tour's end and the
  chief's asks: [The look](web-look.md#the-strip-and-its-question)); a drop the worktree refuses
  (uncommitted changes) asks again there, to drop anyway (`--force`).
- **Diff** opens in a drawer beside the chat: `bullpen diff`'s files, then their hunks.
  **Tour** opens the [tour](#the-tour) in the chat's place.

### The tour

Tour (`g`) takes the chat's place (`web/src/page/tour.js`): a [guided tour](tours.md) of
the task's change, one step at a time, as the board's stepper is.

- **At the top** the task's title, its ID and the step it's on ("Tour, step 2 of 5"), the
  back arrow (`esc`) to the chat, and a mark for each step (seen, here, not yet): pressing
  one goes to that step.
- **A step** is its title, its note, what to check (in an amber box, when the step has a
  [check](tours.md)), your draft comments on it, then its code beside them, or under them
  when there's no room for two columns. The code is from git (`?step=N`, `bullpen tour
  --step`), never the agent's text: each file the step names, its hunks' lines numbered in
  the new file (a removed line has no number), added lines on green and removed on red.
  Lines don't wrap: a long one scrolls sideways in its box. When a step's code doesn't all
  fit, a note at its foot says how many files and hunks it has, until it's scrolled to its end.
  The next step's code is read ahead.
- **Moving.** Back and Next at the bottom, Next naming the next step's title (the last
  step's: the end), and `→` `j`, `←` `k`. Each move is kept as your place (`tour --at`,
  with the drafts), so the tour opens again there, on the page or on the board; opening it
  marks it toured, as the board does.
- **Comments.** Comment (`c`) opens a box under the step's note: `⏎` adds it as a draft
  (`tour-comment`, so the board sees the same drafts), `shift+⏎` starts a new line, `esc`
  or Cancel drops it. A draft shows under its step, with Remove.
- **The end**, after the last step: every step's check as a tick list, each with its step
  (pressed, it goes there) and **Ask the worker**, which adds a draft comment on that step
  asking for it. Ticks are the page's own, kept per tour in this browser only (none if it
  keeps nothing), and never bullpen's. Then your comments, and **Send comments** (`tour
  --send`: the tour closes once they're sent, the task working again) and **Accept
  anyway**, or **Accept** when there are none, asking first as the strip's Accept does; the
  tour closes once it's said yes to. A task in review has no Accept.
- **A tour that isn't there yet** says so in the same place: with none (or a failed one),
  Tour starts writing one and shows it once the task's file says it's written; a failed one
  says why, and a stale one ("of older code") says so over its steps, which still step.
  A tour written before there were checks has no amber boxes and nothing to tick.
- **On a phone** it's one column, the code under the note, and Back, Comment and Next are
  at the bottom, large enough to tap.

### Sent once

A POST can come twice: a browser sends one again by itself, with no word to the page, when its
connection is lost before the answer (Chromium does it for any request when the connection
doesn't answer its HTTP/2 ping in 10 seconds, as when a laptop changes networks), and you may
press Retry. So each `tell`, `say`, `reply` and Send now has an ID, the POST's `send`, and the
server (`web/src/sends.rs`) runs the first POST of an ID and no other. Another with that ID
is answered as the first was, or waits until it is; with another agent, action or text it's
refused (409). A request whose connection drops runs to its end all the same.

- **What's answered is final**: one refused before anything was typed is never run under that
  ID, so Retry of it has a new one. Retry of one whose answer never came keeps its ID.
- **One that failed once it was typing** is answered `{ok: false, unknown: true, error}`: the
  commands exit 4 for that (`cli/src/typing.rs`), and 1 when nothing was typed.
- **Over a restart**: the IDs are kept 30 days in `web-sends.jsonl` in the state folder, with
  what was answered and a hash of the words, never the words. A line is written before the
  command runs (one that can't be isn't run), so nothing is typed twice. One that was running
  when the server was stopped or started itself again has no answer there: it's `unknown`.
- **web.log** has a line for each such POST: when, the action, the agent, the start of its ID
  (`no-id` from a page loaded before they had one) and what came of it, `sent`, `waits` (for
  the coordinator's input to be empty, or still queued), `refused`, `unknown`, or `again` for one that came again.

### Prompts

While the agent the page watches is blocked at a prompt (a task stopped at one, its
worker's or its reviewer's, or a coordinator blocked), the server reads `bullpen
prompt` every second and sends its card as a `prompt` event when it changes, and
`null` once it's gone: `{who, question, options: [{key, label}], id, asked, review,
draft, several, checked}`, where `asked` is the lines above the question (the command it asks about:
"Bash command", the command, its description; read by core's `asked.rs`, as the board's
`i` reads it), `review` says the screen is an
AskUserQuestion's "Review your answers", `several` that any of its options may be chosen
(an Antigravity agent's ask_question), and `checked` the keys of those checked on its screen
now. The screen itself isn't sent. Nothing is read
for an agent nobody watches.

- **A permission prompt** (or a coordinator's own) is a card at the end of its chat:
  what it's about, the command, the question, its options, and a link to its screen (`>_`)
  ([The look](web-look.md#the-cards-that-ask)). A press posts `answer` with the
  prompt's ID, so a prompt that changed meanwhile is refused and nothing is pressed;
  the card says so and shows the one there now. After "No, and tell Claude what to do
  differently" the composer asks "Tell it what to do instead".
- **AskUserQuestion** is the card the transcript already has, now answered on the
  pane's screen a question at a time, with the keys it takes in a real pane
  ([the design](prd/web.md#prompt-cards)): the question the screen shows has its
  options to press (its number answers it), and after the last comes the screen's
  "Review your answers", whose Submit answers is pressed too. An answer of your own
  ("Type something"), and a Claude Code question where several can be chosen, are
  answered in the pane: its card says "Several can be chosen here: answer this one in its
  pane."
- **ask_question**, an Antigravity agent's, is answered the same way, and so is one where
  several can be chosen: once its pane shows it, its options are checked and unchecked on
  the card (by a click, or Space or Enter), starting from those its pane has checked, and
  nothing is sent until **Submit**. That posts `answer` with the keys checked, in the
  options' order, as `1,3`, so its pane has exactly those checked, and submits; Antigravity
  then shows its next question, if it has one. Submit can't be pressed with none checked.
  What's checked is kept for that prompt (by its ID) while the card is drawn again; it's
  sent, said and refused as one option is.
- **A coordinator's question** about a task (`bullpen ask`) is a card with a line to
  answer on, sent with `reply`, to the coordinator, never the worker. Your answer shows on
  the card at once, as a message does in the chat, the line empty with the cursor in it, and
  the card goes when the task no longer asks. One not sent has Retry and Edit; its question
  gone, it's in the chat.

### Handing a coordinator off

[`bullpen handoff`](handoff.md) from the page (`web/src/page/handoff.js`). A coordinator's
chat has **Hand off…** in its `⋯` menu, which opens the choice in the strip above the message
box: its words ("Hand c1 off · Claude Code now"), the switches **New conversation**
(`--fresh`) and **Cold** (`--cold`), Cancel, the agent it has **anew** (always fresh: the
agent's own conversation is the one it's in), and **To** the other agent, or **Back to** it
when the last handoff came from it (`--back`). While it runs the strip says "Handing off…";
its `done` says what it said.

The snapshot's coordinator `handoff.limit` is the usage limit that holds it: Claude Code's
limit message on its pane's screen while it's idle, errored or done (`says_limit`, as the
watcher reads a task's), or a limit in force (`limit.json`) for the models its
`coordinator_cmd` runs on, while it isn't working. The watcher notes limits for tasks only,
so a coordinator's own is read from its screen. With one, its chat's strip has the choice by
itself, Cold on (an agent at its limit can't write `handoff.md`), with "At Fable's limit,
resets 3:00 PM"; Mission's card and the Usage limit panel have the one press, a cold
handoff to the other agent, asked first in its line.

A repository's coordinators share one agent (`coordinator_cmd`), so `bullpen handoff` swaps
only the one running there. With another running (`handoff.others`), the strip says so in
place of its buttons ("c2 runs too: a handoff swaps bullpen's only running coordinator"),
and Mission's card and the Usage limit panel say "c2 runs too: no handoff".

## Send now

A message sent to an agent that works is queued by its Claude Code. Its bubble says so and
has **Send now**, which has it taken in at once; `⌘⏎` (or `ctrl+⏎`) in the message box sends
one that way from the start. A worker's chat and a coordinator's have both; in `>_` what's
queued is over the box. A reviewer's chat's box types to the worker, `⌘⏎` too, and what's
queued in the reviewer's own pane has no button. An item that's queued but wasn't sent from
here (typed in the pane, or by the coordinator) has the button as well: nothing is sent now
without a press.

What Claude Code does, seen in a real pane of 2.1.333 (2.1.334 for an input box in shell mode,
the transcript view and the truecolor themes; its key is `ctrl+enter`; `ctrl+x ctrl+s` does
the same, and it can be rebound, as `chat:sendNow`, by what its program says):

| When | What happens |
| --- | --- |
| Enter, a tool call running | queued; taken in when that step's calls end, before the next step |
| Enter, it's writing text | queued; taken in when the turn ends, as the next turn |
| Send now, a Bash command running | the command isn't stopped: it goes on in the background, and the message is taken in within about 2 seconds. The agent is told so, may end its turn, and hears when the command ends |
| Send now, reading a file | the read is cut short ("interrupted") |
| Send now, it's writing text | the text is cut off where it is, and the message starts the next turn |
| Send now, several queued | all of them go, in order, with one press; the line that names the key is under the last alone |
| Send now, a `!` command queued | it goes too, and what's running is stopped ("Interrupted"), a Bash command as well. So it's refused |
| Send now, a slash command queued | the messages go first; it runs after, in a turn of its own |
| Send now, a draft in the input | the draft is sent along, after what's queued |
| Send now, idle | with an empty input, nothing; a draft is sent |
| Send now, at a permission prompt or a question | nothing. The line isn't shown there; what was queued stays, and is taken in once it's answered |
| Send now, compacting | nothing, though the line is shown: what's queued is taken in when that ends |
| A dialog over the input (`/status`) | nothing: the line isn't shown |

So the page says: it cuts short what it's writing or reading, and a command goes on in the
background. What other tools do wasn't tried.

**`bullpen tell ID --now WORDS`** (`say --now` for a coordinator; from a shell or a script
too) types as `tell` does, then looks at the pane. It presses the key its own line names,
once, only when one look at the screen shows all of it: Rex says Claude Code runs there; the
message is in the queue, with that line of Claude Code's own under it (a long one is shown cut
short, "… +21 lines", and known by its start); nothing is half-typed on any line of the input
box, and it isn't in shell mode (its `!` is typed too); no prompt and no compaction; no `!`
command and no other message is queued. Otherwise it presses nothing and says why, and the
message stays queued ("queued for BP-3, not sent now: …"): that's no failure, so that nobody
sends it again. It says "queued" only when a look showed it there; when the screen can't tell
(a prompt or the transcript view, `ctrl+o`, covers the queue, Rex doesn't say what runs), it
says it's sent, and that whether it's queued isn't known. Then it looks for up to 3 seconds
and says whether the message was taken in. An agent that's idle has just taken it.

- **`--queued`** types nothing: the words are a message that's queued already. Anything in
  the way is an error, as is a message that isn't there (taken in, or taken back).
- **`--others N`**: up to N other messages queued there may go too. They all go with one
  press, so with more than that it isn't made. The page's button counts those it shows
  ("Send all 3 now") and gives that number, so one queued in the pane meanwhile isn't
  sent unasked; `⌘⏎` gives the ones queued from this
  page, so that one queued by hand in the pane isn't sent by it.
- The key is pressed only when it has ctrl or alt (and isn't `ctrl+c`, `ctrl+d` or
  `ctrl+z`), so it's never a letter, an Enter or an Esc. A line that names no key ("click to
  send now") has it refused.

The queue is read off the screen in colour (`cli/src/screen/queue.rs`): each message has a
background of its own. One that's queued has its words drawn as its `❯` is; one taken in right
above has them in one other colour, and anything between (a word with colours of its own)
counts as queued. The line that names the key is faint; under a truecolor theme (dark, light)
it's grey, and it's known by being right under a message and in one colour, that message's
`❯`'s or the input box's (with the message's start above the pane, the box's). What may be
queued and can't be read (a queue that reaches the top of the pane, a line hanging on a
message) has the press refused, whatever `--others` says. One message that is a single word
Claude Code draws in one colour of its own would be taken for one taken in; none was seen.
Between the look and the press a person could start typing in the pane; that draft would go
along. On the page a message and a press of Send now wait for each other, as two messages do.

## The working line

While its agent works, a chat ends with one quiet line: "Working", how long the turn has
run, and what the agent does when that's known and the chat doesn't say it already
("Thinking", "Compacting the conversation", or the tool it has started). A worker's chat, a
reviewer's (the reviewer's own) and a coordinator's have it. It goes when the turn ends, the
agent stops, a prompt or a question comes (its card says so) or the pane goes.

- **A message you send has it at once.** As the command says the message is typed, its
  bubble's "On its way…" becomes the line's; the line says "Working" once the agent is
  heard to work. One that never is (a slash command) leaves the line after 2 seconds; one
  that's in the chat as the agent's turn is heard to end, or as it isn't known any more
  whether the agent works, leaves it then.
- **A running tool keeps its own line**, and the working line then says neither the tool nor
  "Thinking". A tool that ended isn't said either: it's said only while the chat has nothing
  later than it, as when its input is still being written.
- **What isn't known isn't said.** Not while the stream is down, nor when the server hasn't
  been heard for 20 seconds (it pings every 15), nor once the stream is back until it says
  so. A time or an activity that isn't known is left out.
- **It moves nothing.** A chat at its end stays there as the line comes and goes; one
  scrolled up stays where it is. Each second changes its time alone. With reduced motion its
  mark is still, and a screen reader hears "Working" once a turn: again only once a turn was
  heard to end (or another chat is opened), not when the stream was down meanwhile, nor
  after a prompt. On a phone it's one line, a long tool cut short.

Where it's from, seen in real panes of Claude Code 2.1.333 (times are after Enter):

| Source | What it gives | When it lags or is wrong |
| --- | --- | --- |
| Rex's status record (`program_status`) | `working` within 0.2 s; not working (`done`, `idle`, `blocked`) within 0.1 s; no record once the program is gone (killed too) | it says `working` after a turn that left a shell ("1 shell still running" is its `msg`) or an agent of its own in the background |
| its `msg` | the tool as its input begins to be written, before the transcript has it | it stays after the tool has ended, until the next tool or the turn's end; a tool may have none. So the page shows it only as above |
| the pane's line (`✢ Forging… (7m 28s · …)`) | the turn's time (without what it waited at a prompt), thinking, compacting; a background agent it waits for | no time in its first second or two; it often isn't there while text is written; "thinking" stays a moment into the text |
| the transcript | your message, 0.15 to 0.2 s; the turn's end | nothing while a block is written |

So whether it works is the record's; the pane is read for the rest, and only while the
record says `working` (`cli/src/screen/spinner.rs`; the line is the first at the margin over
the input box, and one that isn't understood is left out). With the line hidden the turn
began when it was last known to have, or, when the read before found the agent idle, when
it was first seen to work; else no time is said. One turn can follow another at once, the
record saying `working` throughout. So a line with no time on it, which a turn has in its
first second, says one began now; and with the line hidden, an item in the transcript that
begins a turn drops a start known for more than 2.5 seconds. So does one while the line still
has no time: that turn began now.

An Antigravity agent's is read otherwise, its time from its conversation ([Antigravity: The
working line](antigravity.md#the-working-line)).

`working` events carry it: `{ms, doing, tool}`, how long the turn has run as it's sent,
`thinking`, `compacting` or `null`, and the tool started last with when (`{text, at}`, or
`null`); or `false` when the agent works in no turn (its pane gone too), `null` when that
isn't known (at a prompt too, as its turn goes on once that's answered). While a stream watches a
chat (not `>_`), the server runs `bullpen _turn` once a second, by one poll however many
streams watch, and the event is sent when it changes. A message typed from the page, and a
transcript's item that begins or ends a turn, have it read 0.1 s later. A read that fails is
`null`. A task that's queued or closed is never read, nor is an agent nobody watches.

## The suggested message

When an agent's turn ends, Claude Code may suggest what to say next, as faint text in its
empty input. The message box of that chat, when it's empty, shows the same, faint, in place
of its placeholder, with a "Tab" hint. Tab (or →) puts it in the box as ordinary text with
the cursor at its end, to edit or send; a click on the hint does too, and on a touch screen
it's a button, "Use", of 44 px or more. Nothing is sent but by Send or Enter on words in the
box, by `tell` or `say` as any message is, and nothing is pressed in the pane. Esc puts it
away until it goes, or another comes; Tab then moves on. Sending a message puts it away at
once. It's never shown over words being typed, at a prompt, or while the box asks what to
do instead; one that comes, changes or goes leaves what's typed as it is. A screen reader
hears it once, politely, and the box keeps its label.

It's only on the pane's screen, not in the transcript: `suggestion_in`
(`cli/src/news/mod.rs`) reads it there, with the reader that tells what's half-typed
(`draft_in`). It's the faint text after an idle pane's `❯`, between its box's rules. None
of these is one: Claude Code's own placeholders (a new session's `Try "…"`, the hints about
queued messages, what to do after an error), anything half-typed, a prompt's `❯ 1. Yes`,
and one that doesn't fit the pane, which Claude Code cuts short with `…`. So a narrow pane
gives a long one not at all.

`suggestion` events carry it: its text, or `null`. While a stream watches a chat whose agent
the snapshot says may be idle, the server reads it once a second with `bullpen
_suggestion`, by one poll however many streams watch, and the event is sent when it
changes (the first is sent whatever it is); a read that fails sends nothing, and the last
one stays. That command asks for the pane's own status first: while it's working, blocked
at a prompt or failed there's none, and the pane isn't read. Nor is one nobody watches. A worker's chat and a coordinator's have it. A reviewer's chat has
its worker's, as its box types to the worker.

Claude Code stops suggesting for a while after 20 in a row that weren't used ("Showing fewer
prompt suggestions · use one to bring them back"). Read from the program of 2.1.333, not
tried: it judges a suggestion when the next message is sent in that pane. It counts as used
when Tab took it there, or when the message equals it, whatever the capitals, however it
was typed. So one sent from here as it is counts as used; one that was edited, or any other
message, doesn't. A message a coordinator sends a worker has `Coordinator: ` before it, so
it never counts. One that's used starts the count again and ends the pause. Bullpen changes
no Claude Code setting.

## The pane's screen

`/api/screen/bullpen/BP-3` (or `?who=reviewer`, or `…/c1` for a coordinator) is the end
of that agent's pane's screen, read now with `bullpen peek --vt` (`--review` for a
reviewer, `--coordinator` for a coordinator), in its repository, as you (no
`REX_BLOCK`). While the snapshot says the agent waits at a prompt (a task that needs
you, stopped at a prompt by that agent; a coordinator blocked), it's read with `bullpen
prompt` instead, which has the same screen and the prompt's options.

| Field | What it is |
| --- | --- |
| `lines` | the screen's lines (up to 200, without the blank ones at its end), each as HTML (below) |
| `at` | when it was read |
| `prompt` | the prompt its agent waits at, as `bullpen prompt` has it: `{question, options, id}`, `options` each `[key, label]`; `null` when it isn't at one |
| `error` | why its screen couldn't be read (`BP-3's agent isn't running`, `BP-3 has no reviewer running`), with no lines; else `null` |

An unknown repository, task or coordinator is a 404, and a wrong `who` a 400, as for a
chat.

**A line is HTML the server escaped**: its text, with each run in a style a `<span>`
whose classes say how it looks, never a style of its own (the page's CSP allows none).
The screen is a terminal panel, the same in every theme, light and dark: a dark
background with light text, and xterm's 256 colours as they are, so each pair of
colours reads as it did in the pane. `c0`…`c255` are the colours as text and
`g0`…`g255` as a background; a true colour is the nearest of the 240 past the 16.
Then `bold`, `dim`, `ital`, `ul`, `strike`, and reversed text swaps its colours (`cbg`
and `gfg` are the panel's own, swapped). `/screen.css` has them all, made by the server
(`web/src/screen.rs`). Every other escape sequence is
dropped (cursor moves, a link's address, a title), as is one cut off at a line's end,
and every control character but a tab: whatever a pane prints stays text, so nothing
in it can run in the page.

### The `screen` event

`/events?watch=bullpen/BP-3&screen=1` also watches that agent's screen. Rex says
nothing when a screen changes, so a watched screen is read once a second, by one poll
however many streams watch it. A stream gets what the poll last read on connecting, and
then each read whose `lines`, `prompt` or `error` changed, as `/api/screen` has it. The
poll stops when the last stream watching it goes: a screen nobody has open is never
read.

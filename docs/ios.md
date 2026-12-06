# bullpen for iPhone

`ios/` is a native SwiftUI app (Swift 6, iOS 18 and later) on [bullpen web](web.md)'s API:
the fleet, what needs you, and each agent's chat, live, with what you type and press sent
through the same actions the page posts. It changes nothing on the server: everything it reads
and does is a route bullpen web already serves. Its code and how to build and test it, on a
Mac, are in [`ios/DESIGN.md`](../ios/DESIGN.md).

## What v1 has

- **Inbox**: what needs you across repositories, as Mission's inbox orders it (tasks that need
  you or stopped, coordinators blocked at a prompt, then ready or finished; the longest waiting
  first), on the amber, red and green washes. "Nothing needs you" when it's empty. Each row,
  the chief's and Done's too, is a card of its own on `raised`: rounded (radius 10), inset a
  little from the list's edges, with a gap and no separator between them, as the page's rows
  are, in the inbox and the sidebar alike; its wash and its selection outline are inside it.
- **Repositories**: a section for each coordinator with its tasks under it, in the sidebar's
  order (needs you, stopped, ready or finished, in review, working, the coordinator's, queued),
  and Done, closed until you open it, its chevron the weight of a row's.
- **Chats** of a worker, a reviewer, a coordinator and the chief, with every item kind
  (`core/src/chat/items.rs`): the brief as a pill, your messages and the coordinator's and
  the chief's as bubbles (a paste folded to its line count), news lines (a `` `span` `` in one
  drawn as code, copied as the text between its backticks), what the agent said
  (the server's HTML, drawn natively), runs of tool calls (one line, opened on a tap),
  AskUserQuestion cards, dividers (worked, compacted, interrupted), errors, queued messages,
  and the working line.
- **The composer**: Send, which queues while the agent works, and Send now (`now`), and a
  queued item's own Send now. Each send has its own ID (`send`), so a retry is sent once.
  Send is dim while the box is empty. What Claude Code suggests is a chip above the box,
  with Use on a tinted capsule.
- **Cards**: a permission prompt's options (`answer` with the prompt's ID), and a
  coordinator's question (`reply`).
- **Actions**: Accept, Close, Drop (and Drop anyway after a refused drop), Start and Resume,
  each asking first with the board's words from the snapshot's `confirm`, red when risky.
- **The chief**: its chat, Start when it isn't running, and Hold / Release.
- **Light and dark** from `web/src/page/themes.css`'s Bullpen tokens, VoiceOver labels,
  Dynamic Type, empty and error states, and an app icon. Dark goes up in the page's steps:
  the chat on `page`, the fleet's column on `side`, rows on `raised`; a working mark's ring
  is lifted to be seen on all three. An inline code span is drawn with the server's text as
  it is, and wraps as the words around it do, as the page's spans do: what's selected and
  copied from it is that text, so `git status` or `--changed` pastes as it was sent.

Later: the diff and the tour, Mission's panels, `>_`, the backlog's Keep and Drop, push
notifications.

## How it feels

- **Bars**: on iOS 26 and later, the bars above and below a chat are `safeAreaBar`s, so the
  chat fades under them at their edge, the message field is glass, and so is the round
  **To the latest** button that shows when you've scrolled up. Before iOS 26 they're on the
  bar material. A bar is there only with something in it: a coordinator's chat, or a task
  with no reviewer, has none above it, so its top edge is the navigation bar's soft fade, and
  the fleet's lists have the connection's banner above them only while it says something.
  A coordinator's chat says its ID once, in its title.
- **Haptics**, for what you did, never for what the server did: a light tap on Send (and on
  a reply's Send), a selection tick on pressing a prompt's option, a firm one on Hold,
  Release and Start the chief, a heavy one on confirming Accept, Close or Drop, a light one
  on pinning or unpinning the chief, and an error when a toast says something failed.
- **Motion** is kept for what you do, and is short: springs with no bounce, 0.25 s for a
  run of tool calls or the brief opening (its chevron turns) and the To the latest button
  (from 90%, never from nothing), 0.4 s for pinning the chief, its column and the fleet's
  moving in one spring. What the server does doesn't move: a chat at its end takes a new
  message at once, without a scroll animation, and the fleet's rows change in place. Your
  own Send and the To the latest button do scroll, smoothly. With Reduce Motion everything
  is a short fade or nothing, and the working marks stand still.
- **Press feedback**: the app's own buttons (a prompt's options, a run of tool calls, the
  brief, a pasted text, the suggestion, To the latest) sink to 97% and dim the moment
  they're touched, and come back in 120 ms.
- **Toasts** follow a finger down and go when dragged or flicked down, the way they came;
  dragged up, they resist, and settle back with a little bounce. A tap dismisses one too,
  and VoiceOver has a Dismiss action.
- **The keyboard** goes down with the chat, dragged.
- **Tap targets** are 44 points at least: Send, To the latest, a toast, the suggestion, the
  chief's Hold; a run of tool calls is tappable across the chat's width. The send button
  and the marks scale with Dynamic Type.
- **Long and odd data**: a row's repository gives way at its end, never its ID or its age,
  and at the accessibility text sizes each has its own line; the chief's buttons keep their size beside long words; counts say "1
  line", not "1 lines". At the accessibility text sizes the chief's buttons go under its
  words, a "Worked for" line wraps, and the Worker / Reviewer switch stops growing at the
  first of them, so a chat never gets wider than the screen. The bars above and below a
  chat stop growing there too, so the chat keeps room between them.
- **When nothing can be typed** (a task that's done, a coordinator that's gone, a card to
  answer first), the message box says why in its place, whole, instead of a field that
  can't be used with its reason cut short.

## Talking to the server

- **Address**: Settings, default `https://m7.tail745af4.ts.net:8445`. Tailscale's serve
  adds the login, so there's no sign-in. The launch argument `-serverURL <url>` overrides it.
- **Reads**: `GET /api/fleet`, `/api/chat/{repo}/{id}?who=`, `/api/chat/chief`,
  `/api/prompt/{repo}/{id}`, `/api/prompt/chief`.
- **Actions**: `POST /api/act/{repo}/{id}/{action}` and `/api/act/chief/{action}` with a
  JSON body, `X-Bullpen: 1` and `Origin` set to the server's own origin (its port included),
  as the server asks of anything but a GET. A slow action answers `{running, act}` and ends
  with the stream's `done`.
- **The stream**: `GET /events?watch=…&cursor=&transcript=&source=&last=`, parsed as SSE.
  The app opens every stream itself, as the page does one it opens (docs/web.md: When the
  stream drops): the last event's `id` goes back as `last=`, with the chat's own `cursor`,
  `transcript` and `source`, never as `Last-Event-ID`, whose chat position the server would
  take over the chat's own (from another chat's stream, the wrong one). It does so whenever
  the stream is opened again: after a drop (in 3 seconds), when the app comes back to the
  foreground, and when nothing, not even a `ping`, was heard for 40 seconds. So a phone that
  slept misses nothing and gets nothing twice.
- **Can't reach it**: every request has a timeout (10 s for a read, 60 s for an action), and
  what failed is said in words: off the tailnet (the name doesn't resolve, or the host
  can't be reached), refused (a bare 403: this login, host or origin isn't let in),
  or the server's own error. The fleet stays as last read, marked as not live. A stream that
  was live and drops is still called live for 6 seconds while it opens again, so a drop it
  gets over at once (the phone waking, a network handover, a restart) is never shown;
  one that lasts is, in the same words.
- **One snapshot**: every stream the server sends carries the `fleet` event, so with the
  pinned chief beside a chat two streams hear it. Only the first stream's is read, and it
  is decoded off the main thread; a newer one that comes while an older is decoded wins.

## Layout: iPhone Duo and every other size

Everything goes by the size class, never by the screen's bounds:

- **Compact** (the Duo folded, its 5.4" cover display, and any iPhone): a `TabView` of
  Inbox, Repositories, Chief and Settings, each a `NavigationStack`. A row pushes its chat.
  A row is known by its repository's folder and its ID (two repositories each have a `c1`),
  and a working row's words keep two lines' height as they change, so the rows under it
  don't move under a finger.
- **Regular** (the Duo unfolded, its 7.6" inner display, and an iPad): a two-column
  `NavigationSplitView`, the fleet (Inbox and Repositories in one list) beside the chat.
  **Pin the chief** puts the chief's chat in a column of its own beside any chat, as
  BP-323 does on the page: the split view has three columns, each chat with its own bar,
  and the fleet's column hides so the two chats share the width (the sidebar button
  brings it back). Unpinned, the chief is a row of the list.
- **Fold and unfold keep their place**: the selection (which chat is open) is the app's
  `AppModel.selection`, read by both layouts, so the chat that was open stays open; the
  composer's draft text is kept per agent in a `DraftStore` the app owns, not in a view's
  state; and each chat keeps its scroll place by the item at its top (`scrollPosition(id:)`
  kept per agent), put back once the chat is laid out again, so the layout changing under
  it doesn't move it. The space between items is each item's own, at its top, so the top
  of the chat is always in an item, never between two. A chat scrolled to its end keeps no
  item: it stays at its end and follows what comes. A chat opens at its newest message,
  at once; only your own scrolling takes it from its end, and the round button at its
  bottom right takes it back.
- **Bars**: the chief's bar and the worker and reviewer picker are a bar above the chat;
  the strip and the message box a bar below it. The chat scrolls under both, so neither
  covers its first or last line when it's at its start or its end.

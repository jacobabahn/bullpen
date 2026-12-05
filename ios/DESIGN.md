# Bullpen for iPhone

A native SwiftUI app (Swift 6, iOS 18 and later, Swift Testing) on [bullpen web](../docs/web.md)'s
API: the fleet, what needs you, and each agent's chat, live, with what you type and press sent
through the same actions the page posts. It changes nothing on the server: everything it reads
and does is a route `docs/web.md` already documents.

## What v1 has

- **Inbox**: what needs you across repositories, as Mission's inbox orders it (tasks that need
  you or stopped, coordinators blocked at a prompt, then ready or finished; the longest waiting
  first), on the amber, red and green washes. "Nothing needs you" when it's empty.
- **Repositories**: a section for each coordinator with its tasks under it, in the sidebar's
  order (needs you, stopped, ready or finished, in review, working, the coordinator's, queued),
  and Done, closed.
- **Chats** of a worker, a reviewer, a coordinator and the chief, with every item kind
  (`core/src/chat/items.rs`): the brief as a pill, your messages and the coordinator's and
  the chief's as bubbles (a paste folded to its line count), news lines, what the agent said
  (the server's HTML, drawn natively), runs of tool calls (one line, opened on a tap),
  AskUserQuestion cards, dividers (worked, compacted, interrupted), errors, queued messages,
  and the working line.
- **The composer**: Send, which queues while the agent works, and Send now (`now`), and a
  queued item's own Send now. Each send has its own ID (`send`), so a retry is sent once.
- **Cards**: a permission prompt's options (`answer` with the prompt's ID), and a
  coordinator's question (`reply`).
- **Actions**: Accept, Close, Drop (and Drop anyway after a refused drop), Start and Resume,
  each asking first with the board's words from the snapshot's `confirm`, red when risky.
- **The chief**: its chat, Start when it isn't running, and Hold / Release.
- **Light and dark** from `web/src/page/themes.css`'s Bullpen tokens, VoiceOver labels,
  Dynamic Type, empty and error states, and an app icon.

Later: the diff and the tour, Mission's panels, `>_`, the backlog's Keep and Drop, push
notifications.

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
  The last event's `id` is kept and sent back (`Last-Event-ID` and `last=`) whenever the stream
  is opened again: after a drop (in 3 seconds), when the app comes back to the foreground,
  and when nothing, not even a `ping`, was heard for 40 seconds. So a phone that slept
  misses nothing and gets nothing twice.
- **Can't reach it**: every request has a timeout (10 s for a read, 60 s for an action), and
  what failed is said in words: off the tailnet (the name doesn't resolve, or the host
  can't be reached), refused (a bare 403: this login, host or origin isn't let in),
  or the server's own error. The fleet stays as last read, marked as not live.

## Layout: iPhone Duo and every other size

Everything goes by the size class, never by the screen's bounds:

- **Compact** (the Duo folded, its 5.4" cover display, and any iPhone): a `TabView` of
  Inbox, Repositories, Chief and Settings, each a `NavigationStack`. A row pushes its chat.
- **Regular** (the Duo unfolded, its 7.6" inner display, and an iPad): a two-column
  `NavigationSplitView`, the fleet (Inbox and Repositories in one list) beside the chat.
  **Pin the chief** puts the chief's chat in a column of its own beside any chat, as
  BP-323 does on the page; unpinned, the chief is a row of the list.
- **Fold and unfold keep their place**: the selection (which chat is open) is the app's
  one `Selection`, read by both layouts, so the chat that was open stays open; the
  composer's draft text is kept per agent in a `DraftStore` the app owns, not in a view's
  state; and each chat keeps its scroll place by the item it was at (`scrollPosition(id:)`
  kept per agent), so the layout changing under it doesn't move it.

## Code

| Folder | What is in it |
| --- | --- |
| `Bullpen.xcodeproj` | Hand-written; both source folders are synchronized groups, so files are added by adding them |
| `Config/` | `Base.xcconfig`, `Local.xcconfig.example`, an Info.plist for Debug and for Release |
| `Bullpen/App` | The app, `AppModel` (the snapshot, the selection, the streams, the slow actions), the compact and regular roots |
| `Bullpen/Core/API` | `ServerAddress`, `APIClient`, `APIError`, `AgentRef` (an agent and its paths), `Models/` |
| `Bullpen/Core/Events` | `SSEParser`, `EventStream` (resumable) |
| `Bullpen/Core/Stores` | `FleetRows` (the inbox's and the sections' orders), `ChatStore`, `Sends`, `DraftStore` |
| `Bullpen/Core/Theme` | `Theme` (the tokens), `Marks` |
| `Bullpen/Core/Support` | `Words` (ages, spans, stamps), `SaidHTML` (the server's HTML into blocks) |
| `Bullpen/Components` | Empty and error states, the connection banner, toasts |
| `Bullpen/Features/*` | Fleet, Chat (the chief's too), Settings |
| `BullpenTests` | Swift Testing; no test reaches a network (`StubProtocol` answers) |

## Build and test

From `ios/`, on a Mac with Xcode:

```sh
xcodebuild -project Bullpen.xcodeproj -scheme Bullpen -derivedDataPath build \
  -destination "platform=iOS Simulator,name=iPhone 17" build test
```

`build/` and `Config/Local.xcconfig` are ignored by git. Nothing in bullpen's own test suite
builds this: `ios/` is a row of `tests/affected.py` that affects no Python module or crate.

# Bullpen for iPhone: the code

What the app does, how it talks to bullpen web and how it lays out on the iPhone Duo folded
and unfolded is in [docs/ios.md](../docs/ios.md). This is its code, and how to build and test it.

## Code

| Folder | What is in it |
| --- | --- |
| `Bullpen.xcodeproj` | Hand-written; both source folders are synchronized groups, so files are added by adding them |
| `Config/` | `Base.xcconfig`, `Local.xcconfig.example`, an Info.plist for Debug and for Release |
| `Bullpen/App` | The app, `AppModel` (the snapshot, the selection, the streams, the slow actions), the compact and regular roots |
| `Bullpen/Core/API` | `ServerAddress`, `APIClient`, `APIError`, `AgentRef` (an agent and its paths), `Models/` |
| `Bullpen/Core/Events` | `SSEParser`, `EventStream` (resumable) |
| `Bullpen/Core/Stores` | `FleetRows` (the inbox's and the sections' orders), `ChatStore`, `Sends`, `DraftStore`, `Liveness` (when a drop is shown) |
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

A debug build launched with `-worstCase` (Scheme → Run → Arguments) reads
`App/WorstCase.swift`'s data instead of the server: long repository names and titles,
unbreakable paths and URLs, one-letter and non-Latin titles, 130 rows, a held chief that
asks 12, and a 107-item chat; every action is refused. Try layout changes with it, folded
and unfolded, at the largest text size.

`build/` and `Config/Local.xcconfig` are ignored by git. The suites that wait on a stubbed
request have a one-minute time limit, so a broken one fails instead of hanging.

## Concurrency

Swift 6, complete checking. The app's state is on the main actor (`AppModel`, `ChatStore`,
`DraftStore`, `EventStream`); what's slow is not: `APIClient` (a `Sendable` class whose
address is in a `Mutex`) reads and decodes with `@concurrent` `get`, the stream's bytes are
parsed in its reading task, and the snapshot, about 600 KB, is decoded by
`AppModel.decodeFleet`, also `@concurrent`, a newer one winning over an older. Each stream
the app opens hears the snapshot (the server sends it on every stream); only the first's
is read. A stream's drops are logged with `Logger`, category `stream`, to read in Console. Nothing in bullpen's own test suite
builds this: `ios/` is a row of `tests/affected.py` that affects no Python module or crate.

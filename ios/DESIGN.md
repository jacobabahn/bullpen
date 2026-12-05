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

// Debug builds only: the launch argument `-worstCase` answers every request from here, not
// the server, with the realistic worst case: long repository names and titles, unbreakable
// paths and URLs, one-letter and non-Latin titles, 130 rows, a held chief that asks 12, and
// a long chat. Nothing is sent: every action is refused. For trying the layout, folded and
// unfolded, at any text size.
#if DEBUG
import Foundation

enum WorstCase {
    static var on: Bool { ProcessInfo.processInfo.arguments.contains("-worstCase") }
    static let server = URL(string: "https://worst-case.invalid")!

    static var configuration: URLSessionConfiguration {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [WorstCaseProtocol.self]
        return configuration
    }

    static let hourAgo = ISO8601DateFormatter().string(from: Date().addingTimeInterval(-3600))
    static let path = "/home/aleksandra.wisniewska-kowalczyk/.local/state/bullpen/repos/home-aleksandra-dev-northwind-industries-holdings/briefs/NW-1284.review-2.findings.md"
    static let refused = #"{"ok": false, "error": "Worst-case data: nothing is sent."}"#

    static func task(_ id: String, _ title: String, _ status: String, group: String, words: String, extra: String = "") -> String {
        #"""
        {"words": "\#(words)", "doing": "", "group": "\#(group)",
         "confirm": {"accept": {"ask": "Accept and rebase-merge \#(id) into main?", "risky": true}, "drop": {"ask": "Drop it?", "risky": true}},
         "task": {"id": "\#(id)", "title": "\#(title)", "status": "\#(status)", "since": "\#(hourAgo)", "coordinator": "c1"\#(extra)}}
        """#
    }

    static let tasks = [
        task(
            "NW-1284", "Übersetzung: 日本語のエラーメッセージを直す, and keep the Polish plural forms (1 plik, 2 pliki, 5 plików) 🚧", "needs",
            group: "needs", words: "Asks: should the fallback locale be pl-PL or the device's own, which may be ar-SA (right to left)?",
            extra: #", "ask": true, "why": "Should the fallback locale be pl-PL or the device's own?""#),
        task("NW-1285", "x", "stopped", group: "needs", words: "It stopped: \(path) is not writable"),
        task(
            "NW-1286", "Read \(path) and fix every finding the reviewer agreed with before the follow-up review", "ready", group: "needs",
            words: "Ready. High risk: 148 files changed",
            extra: #", "pr": "https://github.com/northwind-industries-holdings/infrastructure-monorepo/pull/128412", "diffstat": "148 files, +12,804 −9,311", "risk": {"level": "high", "why": "big"}, "review": {"round": 2}"#),
        task(
            "NW-1287", "Working with a title long enough to need its two lines and then some more words after them", "working",
            group: "active", words: "Running the whole test suite, then the linter, then the page's checks"),
    ] + (1...120).map { task("NW-\(2000 + $0)", "Done task number \($0) of the long tail", "done", group: "done", words: "Accepted.") }

    static let fleet = #"""
        {"repos": [
          {"name": "northwind-industries-holdings-infrastructure-monorepo", "dir": "/s/northwind",
           "coordinators": [
             {"id": "c1", "alive": true, "word": "working", "group": "active", "at": \#(Date().timeIntervalSince1970),
              "text": "Checking the cargo wrapper, the toolchain, the displaying tools, the reference tests and every setting before the next run"},
             {"id": "c12", "alive": true, "word": "blocked", "group": "needs", "text": "Bash command: rm -rf \#(path)"}],
           "tasks": [\#(tasks.joined(separator: ","))]},
          {"name": "a", "dir": "/s/a",
           "coordinators": [{"id": "c1", "alive": false, "word": "gone", "group": "active", "text": ""}],
           "tasks": [\#(task("A-1", "One", "finished", group: "needs", words: "Finished."))]}
        ],
        "chief": {"state": "working", "alive": true, "hold": {"by": "brake"}, "asks": 12}}
        """#.replacingOccurrences(of: "\n", with: " ")

    static let steps = (1...100).map {
        #"{"id": "s\#($0)", "kind": "said", "html": "<p>Step \#($0): checked <code>ledger_adjustments.rs</code> again, and it holds.</p>"}"#
    }

    static let chat = #"""
        {"agent": {"repo": "northwind", "id": "NW-1286", "who": "worker", "title": "Read the findings"},
         "source": "recorded", "cursor": 1, "transcript": "t", "more": true,
         "items": [
           {"id": "w1", "kind": "brief", "text": "You are the worker. Read \#(path).", "file": "\#(path)"},
           {"id": "w2", "kind": "you", "text": "Look at https://github.com/northwind-industries-holdings/infrastructure-monorepo/blob/9f8e7d6c5b4a39281706f5e4d3c2b1a0/services/billing/src/reconciliation/ledger_adjustments.rs#L1284-L1302",
            "parts": [{"text": "Look at https://github.com/northwind-industries-holdings/infrastructure-monorepo/blob/9f8e7d6c5b4a39281706f5e4d3c2b1a0/services/billing/src/reconciliation/ledger_adjustments.rs#L1284-L1302"}, {"pasted": "one pasted line", "lines": 1}]},
           {"id": "w3", "kind": "said", "html": "<p>Running <code>--changed</code>, <code>python3 tests/run.py --changed</code> and <code>cargo test -p bullpen-web --all-features</code> in <code>\#(path)</code>.</p><table><thead><tr><th>File</th><th>Lines</th></tr></thead><tbody><tr><td><code>services/billing/src/reconciliation/ledger_adjustments.rs</code></td><td>12,804</td></tr></tbody></table>"},
           {"id": "w4", "kind": "tools", "summary": "Ran 148 commands, read 312 files and edited 96 files across the whole workspace", "ms": 4000000,
            "calls": [{"id": "t1", "name": "Bash", "what": "cd \#(path) && cargo test --workspace --all-features -- --nocapture", "state": "failed", "error": "error[E0308]: mismatched types in \#(path)", "tail": null}]},
           {"id": "w5", "kind": "news", "text": "The reviewer asked for changes (review round 2 of 2). Read \#(path), fix the findings you agree with, commit, and run your ready command again."},
           {"id": "w6", "kind": "coordinator", "text": "ok", "parts": [{"text": "ok"}]},
           \#(steps.joined(separator: ",")),
           {"id": "w7", "kind": "worked", "ms": 8040000, "text": "Worked for 2 h 14 min"}
         ]}
        """#

    static let prompt = #"""
        {"who": "chief", "id": "p1", "question": "Do you want to allow the chief to run this command across all 14 repositories at once?",
         "options": [{"key": "1", "label": "Yes"}, {"key": "2", "label": "Yes, and don't ask again for commands like this one in any repository"},
                     {"key": "3", "label": "No, and tell the chief what to do differently"}],
         "asked": ["Bash command", "for d in \#(path) ; do bullpen up --here ; done"], "review": false}
        """#

    static func answer(_ url: URL) -> (Int, String, String) {
        let path = url.path()
        if path == "/api/fleet" { return (200, "application/json", fleet) }
        if path.hasPrefix("/api/chat/") { return (200, "application/json", chat) }
        if path == "/api/prompt/chief" { return (200, "application/json", prompt) }
        if path.hasPrefix("/api/prompt/") { return (200, "application/json", "null") }
        if path == "/events" { return (200, "text/event-stream", "id: w1\nevent: fleet\ndata: \(fleet)\n\n") }
        return (200, "application/json", refused)
    }
}

final class WorstCaseProtocol: URLProtocol {
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        guard let url = request.url else { return }
        let (status, type, body) = WorstCase.answer(url)
        let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: "HTTP/1.1", headerFields: ["Content-Type": type])!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Data(body.utf8))
        client?.urlProtocolDidFinishLoading(self)
    }

    override func stopLoading() {}
}
#endif

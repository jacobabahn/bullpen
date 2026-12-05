// What was sent from the app and isn't in the chat yet (docs/web.md: What you send shows
// at once): a bubble each, posted one at a time, in order, each with its own ID so a
// retry is typed only if it wasn't before.
import Foundation

struct Send: Identifiable, Equatable, Sendable {
    enum State: Equatable, Sendable {
        case waiting
        case sending
        case sent(String)
        case failed(String)
        case unknown(String)
    }

    var id = UUID()
    var uid: String
    var text: String
    var now: Bool
    var at: Date
    var state: State

    init(text: String, now: Bool, at: Date = Date()) {
        uid = UUID().uuidString.lowercased()
        self.text = text
        self.now = now
        self.at = at
        state = .waiting
    }

    var isOpen: Bool {
        switch state {
        case .waiting, .sending: true
        default: false
        }
    }

    var needsHand: Bool {
        switch state {
        case .failed, .unknown: true
        default: false
        }
    }

    var plainText: String { Send.plain(text) }

    static func plain(_ text: String) -> String {
        text.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }
}

enum Sends {
    static func answered(_ sends: [Send], by items: [ChatItem], claimed: Set<String>) -> (gone: Set<UUID>, claimed: Set<String>) {
        var claimed = claimed
        var gone: Set<UUID> = []
        for send in sends.sorted(by: { $0.at < $1.at }) where !send.needsHand || isUnknown(send) {
            guard send.state != .waiting else { continue }
            let match = items.first {
                ($0.kind == .you || $0.kind == .queued) && !claimed.contains($0.id) && $0.plainText == send.plainText
                    && !isBefore($0, send)
            }
            if let match {
                claimed.insert(match.id)
                gone.insert(send.id)
            }
        }
        return (gone, claimed)
    }

    private static func isUnknown(_ send: Send) -> Bool {
        if case .unknown = send.state { return true }
        return false
    }

    private static func isBefore(_ item: ChatItem, _ send: Send) -> Bool {
        guard let at = Words.date(item.at) else { return false }
        return at < send.at.addingTimeInterval(-120)
    }
}

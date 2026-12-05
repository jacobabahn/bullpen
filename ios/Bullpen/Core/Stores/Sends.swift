// What was sent from the app and isn't in the chat yet (docs/web.md: What you send shows
// at once): a bubble each, posted one at a time, in order, each with its own ID so a
// retry is typed only if it wasn't before.
import Foundation

struct Send: Identifiable, Equatable, Sendable {
    enum State: Equatable, Sendable {
        /// Behind another, not posted yet.
        case waiting
        case sending
        /// Typed: what the command said ("queued for BP-3", "sent").
        case sent(String)
        case failed(String)
        /// It isn't known whether it was typed: Retry sends the same ID again.
        case unknown(String)
    }

    var id = UUID()
    /// The POST's `send`: the server runs the first POST with it and no other.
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

    /// The words as the chat's item will have them, to know it by.
    var plainText: String { Send.plain(text) }

    /// A line break is sent as a space: typing one into a pane would send early.
    static func plain(_ text: String) -> String {
        text.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }
}

enum Sends {
    /// The sends that the items now in the chat answer: each item takes one send with its
    /// words, the oldest first, so the same words sent twice are two.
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

    /// An item from well before the message was sent is an older one with the same words.
    private static func isBefore(_ item: ChatItem, _ send: Send) -> Bool {
        guard let at = Words.date(item.at) else { return false }
        return at < send.at.addingTimeInterval(-120)
    }
}

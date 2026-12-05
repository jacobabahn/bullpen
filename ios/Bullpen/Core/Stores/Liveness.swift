// Whether the app says it's live. A stream that was live and drops is still called live
// while it opens again, for `grace` seconds, so a drop it gets over at once (the phone
// waking, a network handover, the server's restart) is never shown as the server down.
import Foundation

enum Connection: Equatable, Sendable {
    case connecting
    case live
    case down(APIError?)
}

struct Liveness: Equatable, Sendable {
    static let grace: TimeInterval = 6

    private(set) var connection: Connection = .connecting
    private(set) var droppedAt: Date?
    private var why: APIError?

    var waiting: Bool { droppedAt != nil }

    mutating func hear(_ state: EventStream.State, at now: Date = Date()) {
        switch state {
        case .live:
            connection = .live
            droppedAt = nil
            why = nil
        case .connecting:
            if connection != .live { connection = .connecting }
        case .dropped(let error):
            fail(error, at: now)
        }
    }

    mutating func fail(_ error: APIError?, at now: Date = Date()) {
        why = error
        guard connection == .live else { return connection = .down(error) }
        if droppedAt == nil { droppedAt = now }
        settle(at: now)
    }

    mutating func settle(at now: Date = Date()) {
        guard let droppedAt, now.timeIntervalSince(droppedAt) >= Self.grace else { return }
        connection = .down(why)
        self.droppedAt = nil
    }
}

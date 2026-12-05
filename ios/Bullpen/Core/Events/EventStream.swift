// The event stream, `GET /events` (docs/web.md: When the stream drops): opened again from
// its last event's ID after a drop (in 3 seconds), when the app is back in the foreground,
// and when nothing, not even a ping, was heard for 40 seconds.
import Foundation

@MainActor
final class EventStream {
    enum State: Equatable {
        case connecting
        case live
        case dropped(APIError?)
    }

    static let retryAfter: Duration = .seconds(3)
    static let quiet: TimeInterval = 40

    private let api: APIClient
    private let query: @MainActor () -> [URLQueryItem]
    private let onEvent: @MainActor (SSEEvent) -> Void
    private let onState: @MainActor (State) -> Void
    private var task: Task<Void, Never>?
    private var watchdog: Task<Void, Never>?
    private var heardAt = Date()
    private(set) var lastID: String
    private(set) var state: State = .connecting {
        didSet { if state != oldValue { onState(state) } }
    }

    init(
        api: APIClient, lastID: String = "", query: @escaping @MainActor () -> [URLQueryItem],
        onEvent: @escaping @MainActor (SSEEvent) -> Void, onState: @escaping @MainActor (State) -> Void = { _ in }
    ) {
        self.api = api
        self.lastID = lastID
        self.query = query
        self.onEvent = onEvent
        self.onState = onState
    }

    func start() {
        open()
        watchdog?.cancel()
        watchdog = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(5))
                guard let self else { return }
                if Date().timeIntervalSince(self.heardAt) > Self.quiet { self.open() }
            }
        }
    }

    func stop() {
        task?.cancel()
        task = nil
        watchdog?.cancel()
        watchdog = nil
    }

    /// Open it again now, from where it got to: after the app was in the background,
    /// or when what it watches from needs saying again (a chat read anew).
    func reopen() { open() }

    private func open() {
        task?.cancel()
        heardAt = Date()
        state = .connecting
        task = Task { [weak self] in
            while !Task.isCancelled {
                guard let self else { return }
                let error = await self.follow()
                if Task.isCancelled { return }
                self.state = .dropped(error)
                try? await Task.sleep(for: Self.retryAfter)
            }
        }
    }

    /// Follow one connection until it ends: why it did, nil when it ended by itself.
    private func follow() async -> APIError? {
        var items = query()
        if !lastID.isEmpty { items.append(URLQueryItem(name: "last", value: lastID)) }
        let request = api.eventsRequest(items, lastEventID: lastID)
        do {
            for try await event in Self.events(api.streamSession, request, host: api.host) {
                heardAt = Date()
                if state != .live { state = .live }
                if !event.id.isEmpty { lastID = event.id }
                onEvent(event)
            }
            return nil
        } catch {
            return error as? APIError
        }
    }

    nonisolated static func events(_ session: URLSession, _ request: URLRequest, host: String)
        -> AsyncThrowingStream<SSEEvent, any Error>
    {
        AsyncThrowingStream { continuation in
            let reading = Task {
                do {
                    let (bytes, response) = try await session.bytes(for: request)
                    if let http = response as? HTTPURLResponse, http.statusCode != 200 {
                        throw http.statusCode == 403 ? APIError.refused : APIError.server(status: http.statusCode, message: nil)
                    }
                    var lines = LineSplitter()
                    var parser = SSEParser()
                    for try await byte in bytes {
                        guard let line = lines.feed(byte), let event = parser.feed(line) else { continue }
                        continuation.yield(event)
                    }
                    continuation.finish()
                } catch {
                    continuation.finish(throwing: error.isCancellation ? error : APIError.from(error, host: host))
                }
            }
            continuation.onTermination = { _ in reading.cancel() }
        }
    }
}

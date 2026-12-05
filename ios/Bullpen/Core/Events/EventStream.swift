// The event stream, `GET /events` (docs/web.md: When the stream drops): opened again from
// its last event's ID after a drop (in 3 seconds), when the app is back in the foreground,
// and when nothing, not even a ping, was heard for 40 seconds. Each drop is logged, under
// the `stream` category.
import Foundation
import os

@MainActor
final class EventStream {
    enum State: Equatable {
        case connecting
        case live
        case dropped(APIError?)
    }

    static let quiet: TimeInterval = 40
    private static let log = Logger(subsystem: Bundle.main.bundleIdentifier ?? "bullpen", category: "stream")

    private let api: APIClient
    private let retry: Duration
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
        api: APIClient, lastID: String = "", retry: Duration = .seconds(3), query: @escaping @MainActor () -> [URLQueryItem],
        onEvent: @escaping @MainActor (SSEEvent) -> Void, onState: @escaping @MainActor (State) -> Void = { _ in }
    ) {
        self.api = api
        self.retry = retry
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
                Self.log.notice("dropped: \(error?.words ?? "it ended", privacy: .public); opening again from \(self.lastID, privacy: .public)")
                self.state = .dropped(error)
                try? await Task.sleep(for: self.retry)
            }
        }
    }

    private func follow() async -> APIError? {
        let request = api.eventsRequest(query(), last: lastID)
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

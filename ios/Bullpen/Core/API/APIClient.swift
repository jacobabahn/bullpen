// bullpen web's API (docs/web.md: What it serves), a method a route. Reads throw an
// `APIError`; an action never throws, and answers as the server would, `unknown` when
// it isn't known whether it ran.
import Foundation
import Synchronization

/// An action's body: only the fields set are sent.
struct ActBody: Encodable, Sendable, Equatable {
    var text: String?
    var send: String?
    var now: Bool?
    var others: Int?
    var key: String?
    var prompt: String?
    var force: Bool?
}

final class APIClient: Sendable {
    static let readTimeout: TimeInterval = 10
    static let actTimeout: TimeInterval = 60
    /// The server pings every 15 seconds: a stream quiet for this long has dropped.
    static let streamTimeout: TimeInterval = 45

    private let address: Mutex<URL>
    private let session: URLSession
    let streamSession: URLSession

    init(server: URL, configuration: URLSessionConfiguration = .default) {
        address = Mutex(server)
        configuration.urlCache = nil
        configuration.requestCachePolicy = .reloadIgnoringLocalCacheData
        configuration.timeoutIntervalForRequest = Self.readTimeout
        configuration.waitsForConnectivity = false
        session = URLSession(configuration: configuration)
        let streaming = configuration.copy() as! URLSessionConfiguration
        streaming.timeoutIntervalForRequest = Self.streamTimeout
        streaming.timeoutIntervalForResource = 7 * 24 * 3600
        streamSession = URLSession(configuration: streaming)
    }

    var server: URL {
        get { address.withLock { $0 } }
        set { address.withLock { $0 = newValue } }
    }

    var host: String { server.host() ?? server.absoluteString }

    func url(_ path: [String], query: [URLQueryItem] = []) -> URL {
        var parts = URLComponents(url: server, resolvingAgainstBaseURL: false) ?? URLComponents()
        let allowed = CharacterSet.urlPathAllowed.subtracting(CharacterSet(charactersIn: "/"))
        parts.percentEncodedPath = "/" + path.map { $0.addingPercentEncoding(withAllowedCharacters: allowed) ?? $0 }
            .joined(separator: "/")
        parts.queryItems = query.isEmpty ? nil : query
        return parts.url ?? server
    }

    // MARK: Reads

    func fleet() async throws -> Fleet { try await get(["api", "fleet"]) }

    func chat(_ agent: AgentRef, before: String? = nil) async throws -> ChatPage {
        var (path, query) = agent.chatPath
        if let before { query.append(URLQueryItem(name: "before", value: before)) }
        return try await get(path, query: query)
    }

    /// The prompt its agent waits at, or nil.
    func prompt(_ agent: AgentRef) async throws -> Prompt? {
        let value: Lenient<Prompt>? = try await get(agent.promptPath)
        return value?.value
    }

    /// Whether the server answers, and as bullpen web: the snapshot's repositories.
    func check() async throws -> Int { try await fleet().repos.count }

    func get<T: Decodable>(_ path: [String], query: [URLQueryItem] = []) async throws -> T {
        var request = URLRequest(url: url(path, query: query), timeoutInterval: Self.readTimeout)
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        let (data, response) = try await load(request)
        guard (200..<300).contains(response.statusCode) else {
            throw APIError.from(status: response.statusCode, body: data)
        }
        do {
            return try JSONDecoder().decode(T.self, from: data)
        } catch {
            throw APIError.badAnswer
        }
    }

    private func load(_ request: URLRequest) async throws -> (Data, HTTPURLResponse) {
        do {
            let (data, response) = try await session.data(for: request)
            guard let http = response as? HTTPURLResponse else { throw APIError.badAnswer }
            return (data, http)
        } catch {
            if error.isCancellation { throw CancellationError() }
            throw APIError.from(error, host: host)
        }
    }

    // MARK: Actions

    /// POST an action as the page does: JSON, `X-Bullpen: 1`, and the server's own `Origin`.
    func act(_ agent: AgentRef, _ action: String, _ body: ActBody = ActBody()) async -> ActAnswer {
        await post(agent.actPath(action), body)
    }

    func post(_ path: [String], _ body: ActBody) async -> ActAnswer {
        let request = actRequest(path, body)
        let data: Data, response: HTTPURLResponse
        do {
            (data, response) = try await load(request)
        } catch {
            let why = (error as? APIError)?.words ?? "The server didn't answer. Is bullpen web still running?"
            return ActAnswer(ok: false, error: why, unknown: true)
        }
        if let answer = try? JSONDecoder().decode(ActAnswer.self, from: data) { return answer }
        let lost = response.statusCode >= 500
        let why = APIError.from(status: response.statusCode, body: data).words
        return ActAnswer(ok: false, error: why, unknown: lost)
    }

    func actRequest(_ path: [String], _ body: ActBody) -> URLRequest {
        var request = URLRequest(url: url(path), timeoutInterval: Self.actTimeout)
        request.httpMethod = "POST"
        request.httpBody = try? JSONEncoder().encode(body)
        request.setValue("application/json", forHTTPHeaderField: "Content-Type")
        request.setValue("application/json", forHTTPHeaderField: "Accept")
        request.setValue("1", forHTTPHeaderField: "X-Bullpen")
        request.setValue(ServerAddress.origin(of: server), forHTTPHeaderField: "Origin")
        return request
    }

    // MARK: The stream

    func eventsRequest(_ query: [URLQueryItem], lastEventID: String?) -> URLRequest {
        var request = URLRequest(url: url(["events"], query: query), timeoutInterval: Self.streamTimeout)
        request.setValue("text/event-stream", forHTTPHeaderField: "Accept")
        if let lastEventID, !lastEventID.isEmpty { request.setValue(lastEventID, forHTTPHeaderField: "Last-Event-ID") }
        return request
    }
}

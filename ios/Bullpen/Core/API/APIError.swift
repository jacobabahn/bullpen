// Why a request failed, in words a person can act on: off the tailnet, refused, or the
// server's own error.
import Foundation

enum APIError: Error, Equatable, Sendable {
    /// No network at all.
    case offline
    /// The server's name doesn't resolve: this phone isn't on the tailnet (or Tailscale is off).
    case offTailnet(host: String)
    /// The name resolves but nothing answers there.
    case unreachable(host: String)
    case timedOut
    /// Its certificate couldn't be trusted.
    case insecure
    /// A bare 403: this login, address or origin isn't let in.
    case refused
    case server(status: Int, message: String?)
    case badAnswer
    case other(String)

    var words: String {
        switch self {
        case .offline:
            "This phone is offline."
        case .offTailnet(let host):
            "\(host) can't be found. Is Tailscale on, and this phone on your tailnet?"
        case .unreachable(let host):
            "Nothing answers at \(host). Is the machine awake, and bullpen web running with tailscale serve?"
        case .timedOut:
            "The server didn't answer in time. Is bullpen web still running?"
        case .insecure:
            "The server's certificate couldn't be trusted. Check the address in Settings."
        case .refused:
            "The server refused this phone (403). Check that it's your Tailscale login and the address and port are the page's; web.log says why."
        case .server(let status, let message):
            message ?? "The server answered \(status)."
        case .badAnswer:
            "The server's answer couldn't be read. Is this a bullpen web address?"
        case .other(let text):
            text
        }
    }

    /// Off the tailnet or offline: the app says so instead of an error.
    var isUnreachable: Bool {
        switch self {
        case .offline, .offTailnet, .unreachable, .timedOut: true
        default: false
        }
    }

    static func from(_ error: any Error, host: String) -> APIError {
        if let api = error as? APIError { return api }
        guard let url = error as? URLError else { return .other(error.localizedDescription) }
        switch url.code {
        case .notConnectedToInternet, .dataNotAllowed, .internationalRoamingOff:
            return .offline
        case .cannotFindHost, .dnsLookupFailed:
            return .offTailnet(host: host)
        case .cannotConnectToHost, .networkConnectionLost, .resourceUnavailable:
            return .unreachable(host: host)
        case .timedOut:
            return .timedOut
        case .secureConnectionFailed, .serverCertificateUntrusted, .serverCertificateHasBadDate,
            .serverCertificateNotYetValid, .serverCertificateHasUnknownRoot, .clientCertificateRejected:
            return .insecure
        default:
            return .other(url.localizedDescription)
        }
    }

    static func from(status: Int, body: Data) -> APIError {
        if status == 403 && body.isEmpty { return .refused }
        struct Said: Decodable { var error: String? }
        let message = (try? JSONDecoder().decode(Said.self, from: body))?.error
        return .server(status: status, message: message)
    }
}

extension Error {
    var isCancellation: Bool {
        if self is CancellationError { return true }
        return (self as? URLError)?.code == .cancelled
    }
}

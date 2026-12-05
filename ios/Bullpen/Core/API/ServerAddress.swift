// The server's address: the launch argument `-serverURL`, what was set in Settings, the
// build's `BULLPEN_SERVER_URL`, or the default, in that order.
import Foundation

enum ServerAddress {
    static let fallback = URL(string: "https://m7.tail745af4.ts.net:8445")!
    static let storageKey = "serverURL"

    static func current(defaults: UserDefaults = .standard, bundle: Bundle = .main) -> URL {
        if let typed = defaults.string(forKey: storageKey), let url = parse(typed) { return url }
        if let built = bundle.object(forInfoDictionaryKey: "BullpenServerURL") as? String, let url = parse(built) {
            return url
        }
        return fallback
    }

    /// An address as typed: `box.ts.net:8445` gets `https://`; a path or a query is
    /// dropped, as everything is asked of the server's root. Nil when it isn't one.
    static func parse(_ typed: String) -> URL? {
        var text = typed.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return nil }
        if !text.contains("://") { text = "https://" + text }
        guard var parts = URLComponents(string: text), let scheme = parts.scheme?.lowercased(),
            scheme == "https" || scheme == "http", let host = parts.host, !host.isEmpty
        else { return nil }
        parts.scheme = scheme
        parts.host = host.lowercased()
        parts.path = ""
        parts.query = nil
        parts.fragment = nil
        parts.user = nil
        parts.password = nil
        return parts.url
    }

    /// The origin the server checks a POST's `Origin` against: scheme, host, and its port.
    static func origin(of url: URL) -> String {
        let scheme = url.scheme ?? "https"
        let host = url.host() ?? ""
        guard let port = url.port else { return "\(scheme)://\(host)" }
        return "\(scheme)://\(host):\(port)"
    }
}

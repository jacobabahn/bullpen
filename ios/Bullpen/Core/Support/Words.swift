// Times as the board and the page say them: an age ("6m"), a span ("4 min 38 s"), and the
// server's stamps read as dates; and a count with its noun ("1 line", "1,284 lines").
import Foundation

enum Words {
    static func ago(_ date: Date?, now: Date = Date()) -> String {
        guard let date else { return "" }
        let s = max(0, now.timeIntervalSince(date))
        for (unit, size) in [("d", 86400.0), ("h", 3600.0), ("m", 60.0)] where s >= size {
            return "\(Int(s / size))\(unit)"
        }
        return "now"
    }

    static func span(ms: Double) -> String {
        let t = Int(max(0, ms) / 1000)
        let (h, m, s) = (t / 3600, t / 60 % 60, t % 60)
        if h == 0 && m == 0 { return "\(s) s" }
        if h == 0 { return m < 10 && s > 0 ? "\(m) min \(s) s" : "\(m) min" }
        return m > 0 ? "\(h) h \(m) min" : "\(h) h"
    }

    static func date(_ text: String?) -> Date? {
        guard var text, !text.isEmpty else { return nil }
        var fraction = 0.0
        if let dot = text.firstIndex(of: "."), let end = text[dot...].firstIndex(where: { !$0.isNumber && $0 != "." }) {
            fraction = Double("0" + text[dot..<end]) ?? 0
            text.removeSubrange(dot..<end)
        }
        guard let whole = try? Date(text, strategy: .iso8601) else { return nil }
        return whole.addingTimeInterval(fraction)
    }

    static func count(_ n: Int, _ one: String, _ many: String? = nil) -> String {
        "\(n.formatted()) \(n == 1 ? one : many ?? one + "s")"
    }

    static func capitalized(_ s: String) -> String {
        guard let first = s.first else { return s }
        return first.uppercased() + s.dropFirst()
    }
}

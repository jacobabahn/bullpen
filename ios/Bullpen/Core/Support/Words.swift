// Times as the board and the page say them: an age ("6m"), a span ("4 min 38 s"), and the
// server's stamps read as dates.
import Foundation

enum Words {
    /// "now", "6m", "2h", "1d".
    static func ago(_ date: Date?, now: Date = Date()) -> String {
        guard let date else { return "" }
        let s = max(0, now.timeIntervalSince(date))
        for (unit, size) in [("d", 86400.0), ("h", 3600.0), ("m", 60.0)] where s >= size {
            return "\(Int(s / size))\(unit)"
        }
        return "now"
    }

    /// "26 s", "4 min 38 s", "12 min", "1 h 29 min", as `span` in `web/src/page/base.js`.
    static func span(ms: Double) -> String {
        let t = Int(max(0, ms) / 1000)
        let (h, m, s) = (t / 3600, t / 60 % 60, t % 60)
        if h == 0 && m == 0 { return "\(s) s" }
        if h == 0 { return m < 10 && s > 0 ? "\(m) min \(s) s" : "\(m) min" }
        return m > 0 ? "\(h) h \(m) min" : "\(h) h"
    }

    /// A stamp as the server writes one: ISO 8601 with an offset or `Z`, with or without
    /// a fraction of a second (bullpen writes six digits).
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

    /// "Accept and rebase-merge into main?" and the like keep their words; this makes an
    /// action's name a button's.
    static func capitalized(_ s: String) -> String {
        guard let first = s.first else { return s }
        return first.uppercased() + s.dropFirst()
    }
}

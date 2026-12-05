// Server-sent events, line by line (the HTML standard's rules): `event:`, `data:` (lines
// joined), `id:`, comments and blank lines that end an event.
import Foundation

struct SSEEvent: Sendable, Equatable {
    var name: String
    var data: String
    /// The stream's last event ID as this event left it.
    var id: String
}

struct SSEParser: Sendable {
    private var name = ""
    private var data: [String] = []
    private var hasData = false
    private(set) var lastID = ""

    init(lastID: String = "") { self.lastID = lastID }

    /// Take one line (without its line break): the event it ends, if any.
    mutating func feed(_ line: String) -> SSEEvent? {
        if line.isEmpty { return dispatch() }
        if line.hasPrefix(":") { return nil }
        let field: Substring, value: Substring
        if let colon = line.firstIndex(of: ":") {
            field = line[..<colon]
            var rest = line[line.index(after: colon)...]
            if rest.hasPrefix(" ") { rest = rest.dropFirst() }
            value = rest
        } else {
            field = Substring(line)
            value = ""
        }
        switch field {
        case "event": name = String(value)
        case "data":
            data.append(String(value))
            hasData = true
        case "id" where !value.contains("\0"): lastID = String(value)
        default: break
        }
        return nil
    }

    private mutating func dispatch() -> SSEEvent? {
        defer {
            name = ""
            data = []
            hasData = false
        }
        guard hasData else { return nil }
        return SSEEvent(name: name.isEmpty ? "message" : name, data: data.joined(separator: "\n"), id: lastID)
    }
}

/// Splits bytes into lines at `\n`, `\r\n` or `\r`, as SSE does; a line is UTF-8.
struct LineSplitter: Sendable {
    private var buffer: [UInt8] = []
    private var afterCR = false

    mutating func feed(_ byte: UInt8) -> String? {
        if afterCR {
            afterCR = false
            if byte == 0x0A { return nil }
        }
        switch byte {
        case 0x0A: return take()
        case 0x0D:
            afterCR = true
            return take()
        default:
            buffer.append(byte)
            return nil
        }
    }

    private mutating func take() -> String {
        defer { buffer.removeAll(keepingCapacity: true) }
        return String(decoding: buffer, as: UTF8.self)
    }
}

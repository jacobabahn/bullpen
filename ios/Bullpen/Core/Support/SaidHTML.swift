// What the agent said, as the server's HTML (`web/src/markdown.rs`: p, strong, em, code,
// pre, ul, ol, li, table, a), made into blocks to draw natively, and a news line's `code`
// spans. Anything else in it is text: the server escaped it. A run's text is the server's,
// character for character, so what's selected and copied from it is too.
import Foundation
import Synchronization

enum SaidBlock: Equatable, Sendable {
    case paragraph([Run])
    case code(String)
    case item(marker: String, depth: Int, runs: [Run])
    case table(head: [[Run]], rows: [[[Run]]])
}

struct Run: Equatable, Sendable {
    var text: String
    var bold = false
    var italic = false
    var code = false
    var link: String?
}

enum SaidHTML {
    private static let cache = Mutex<[String: [SaidBlock]]>([:])

    static func cached(_ html: String) -> [SaidBlock] {
        if let known = cache.withLock({ $0[html] }) { return known }
        let made = blocks(html)
        cache.withLock {
            if $0.count > 400 { $0.removeAll() }
            $0[html] = made
        }
        return made
    }

    static func blocks(_ html: String) -> [SaidBlock] {
        var builder = Builder()
        for token in tokens(html) { builder.take(token) }
        builder.flush()
        return builder.out
    }

    static func codeSpans(_ text: String) -> [Run] {
        var out: [Run] = []
        var plain = ""
        var rest = Substring(text)
        while let open = rest.firstIndex(of: "`") {
            plain += rest[..<open]
            let after = rest[rest.index(after: open)...]
            let line = after.prefix { $0 != "\n" }
            if after.first == "`" {
                plain += "``"
                rest = after.dropFirst()
            } else if let close = line.firstIndex(of: "`") {
                if !plain.isEmpty { out.append(Run(text: plain)) }
                plain = ""
                out.append(Run(text: String(after[..<close]), code: true))
                rest = after[after.index(after: close)...]
            } else {
                plain += "`"
                rest = after
            }
        }
        plain += rest
        if !plain.isEmpty { out.append(Run(text: plain)) }
        return out
    }

    enum Token: Equatable {
        case open(String, [String: String])
        case close(String)
        case text(String)
    }

    static func tokens(_ html: String) -> [Token] {
        var out: [Token] = []
        var rest = Substring(html)
        while !rest.isEmpty {
            guard let lt = rest.firstIndex(of: "<") else {
                out.append(.text(entities(String(rest))))
                break
            }
            if lt > rest.startIndex { out.append(.text(entities(String(rest[..<lt])))) }
            guard let gt = rest[lt...].firstIndex(of: ">") else {
                out.append(.text(entities(String(rest[lt...]))))
                break
            }
            out.append(tag(String(rest[rest.index(after: lt)..<gt])))
            rest = rest[rest.index(after: gt)...]
        }
        return out
    }

    private static func tag(_ inside: String) -> Token {
        if inside.hasPrefix("/") { return .close(String(inside.dropFirst()).lowercased()) }
        let name = String(inside.prefix { !$0.isWhitespace && $0 != "/" }).lowercased()
        var attributes: [String: String] = [:]
        var scan = Substring(inside.dropFirst(name.count))
        while let eq = scan.firstIndex(of: "=") {
            let key = scan[..<eq].trimmingCharacters(in: .whitespaces).lowercased()
            var after = scan[scan.index(after: eq)...]
            guard after.first == "\"", let close = after.dropFirst().firstIndex(of: "\"") else { break }
            after = after.dropFirst()
            attributes[key] = entities(String(after[..<close]))
            scan = after[after.index(after: close)...]
        }
        return .open(name, attributes)
    }

    static func entities(_ text: String) -> String {
        guard text.contains("&") else { return text }
        var out = ""
        var rest = Substring(text)
        while let amp = rest.firstIndex(of: "&") {
            out += rest[..<amp]
            let after = rest[amp...]
            if let semi = after.prefix(10).firstIndex(of: ";"), let ch = entity(String(after[after.index(after: amp)..<semi])) {
                out.append(ch)
                rest = after[after.index(after: semi)...]
            } else {
                out.append("&")
                rest = after.dropFirst()
            }
        }
        return out + rest
    }

    private static func entity(_ name: String) -> Character? {
        switch name {
        case "amp": return "&"
        case "lt": return "<"
        case "gt": return ">"
        case "quot": return "\""
        case "apos": return "'"
        case "nbsp": return "\u{00A0}"
        default:
            let hex = name.hasPrefix("#x") || name.hasPrefix("#X")
            guard name.hasPrefix("#"), let n = UInt32(name.dropFirst(hex ? 2 : 1), radix: hex ? 16 : 10),
                let scalar = Unicode.Scalar(n)
            else { return nil }
            return Character(scalar)
        }
    }

    private struct List {
        var ordered: Bool
        var next: Int
    }

    private struct Builder {
        var out: [SaidBlock] = []
        var runs: [Run] = []
        var bold = 0, italic = 0, code = 0
        var link: String?
        var inPre = false
        var pre = ""
        var lists: [List] = []
        var marker: String?
        var table: (head: [[Run]], rows: [[[Run]]], row: [[Run]], inHead: Bool)?

        mutating func take(_ token: Token) {
            switch token {
            case .text(let text): add(text)
            case .open(let name, let attributes): open(name, attributes)
            case .close(let name): close(name)
            }
        }

        mutating func add(_ text: String) {
            if inPre { return pre += text }
            guard !text.isEmpty else { return }
            let run = Run(text: text, bold: bold > 0, italic: italic > 0, code: code > 0, link: link)
            if var last = runs.last, last.bold == run.bold, last.italic == run.italic, last.code == run.code,
                last.link == run.link
            {
                last.text += text
                runs[runs.count - 1] = last
            } else {
                runs.append(run)
            }
        }

        mutating func open(_ name: String, _ attributes: [String: String]) {
            switch name {
            case "strong", "b": bold += 1
            case "em", "i": italic += 1
            case "code": code += 1
            case "a":
                let href = attributes["href"] ?? ""
                link = href.hasPrefix("https://") || href.hasPrefix("http://") ? href : nil
            case "pre":
                flush()
                inPre = true
                pre = ""
            case "p":
                if marker == nil, table == nil { flush() } else if !runs.isEmpty { add("\n") }
            case "br": add("\n")
            case "ul", "ol":
                flush()
                lists.append(List(ordered: name == "ol", next: Int(attributes["start"] ?? "") ?? 1))
            case "li":
                flush()
                guard var list = lists.popLast() else { return marker = "•" }
                marker = list.ordered ? "\(list.next)." : "•"
                list.next += 1
                lists.append(list)
            case "table":
                flush()
                table = ([], [], [], false)
            case "thead": table?.inHead = true
            case "tr": table?.row = []
            case "th", "td": runs = []
            default: break
            }
        }

        mutating func close(_ name: String) {
            switch name {
            case "strong", "b": bold = max(0, bold - 1)
            case "em", "i": italic = max(0, italic - 1)
            case "code": code = max(0, code - 1)
            case "a": link = nil
            case "pre":
                inPre = false
                code = 0
                out.append(.code(pre.trimmingCharacters(in: .newlines)))
                pre = ""
            case "p":
                if marker == nil, table == nil { flush() }
            case "li": flush()
            case "ul", "ol":
                flush()
                _ = lists.popLast()
            case "th", "td":
                table?.row.append(runs)
                runs = []
            case "tr":
                guard var t = table else { return }
                if t.inHead { t.head = t.row } else { t.rows.append(t.row) }
                t.row = []
                table = t
            case "thead": table?.inHead = false
            case "table":
                if let t = table { out.append(.table(head: t.head, rows: t.rows)) }
                table = nil
            default: break
            }
        }

        mutating func flush() {
            guard table == nil else { return }
            let trimmed = trim(runs)
            runs = []
            if let marker {
                if !trimmed.isEmpty { out.append(.item(marker: marker, depth: max(0, lists.count - 1), runs: trimmed)) }
                self.marker = nil
            } else if !trimmed.isEmpty {
                out.append(.paragraph(trimmed))
            }
        }

        func trim(_ runs: [Run]) -> [Run] {
            var runs = runs
            while let first = runs.first, first.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                runs.removeFirst()
            }
            while let last = runs.last, last.text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                runs.removeLast()
            }
            return runs
        }
    }
}

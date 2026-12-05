// An agent's chat (`GET /api/chat/…` and the stream's `chat` event) and its items, as
// `core/src/chat/items.rs` makes them and `web/src/chat.rs` sends them.
import Foundation

struct ChatPage: Decodable, Sendable {
    var agent: ChatAgent?
    var source: String?
    var why: String?
    var items: [ChatItem]
    var cursor: Int?
    var transcript: String?
    var more: Bool
    /// In a `chat` event: the chat is drawn again from the start.
    var reset: Bool

    enum CodingKeys: String, CodingKey { case agent, source, why, items, cursor, transcript, more, reset }

    init(items: [ChatItem], cursor: Int? = nil, transcript: String? = nil, source: String? = nil, reset: Bool = false) {
        self.items = items
        self.cursor = cursor
        self.transcript = transcript
        self.source = source
        self.more = false
        self.reset = reset
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        agent = c.lenient(ChatAgent.self, .agent)
        source = c.lenient(String.self, .source)
        why = c.lenient(String.self, .why)
        items = (c.lenient([Lenient<ChatItem>].self, .items) ?? []).compactMap(\.value)
        cursor = c.lenient(Int.self, .cursor)
        transcript = c.lenient(String.self, .transcript)
        more = c.lenient(Bool.self, .more) ?? false
        reset = c.lenient(Bool.self, .reset) ?? false
    }
}

/// One element of an array that may not decode: nil then, and the rest still do.
struct Lenient<T: Decodable & Sendable>: Decodable, Sendable {
    var value: T?
    init(from decoder: any Decoder) throws { value = try? T(from: decoder) }
}

struct ChatAgent: Decodable, Sendable, Equatable {
    var repo: String?
    var id: String?
    var who: String?
    var title: String?
    var mode: String?
}

struct ChatItem: Decodable, Sendable, Equatable, Identifiable {
    enum Kind: String, Sendable {
        case brief, you, coordinator, chief, news, said, tools, question, worked, compacted, interrupted, error, queued
        case unknown
    }

    struct Part: Decodable, Sendable, Equatable {
        var text: String?
        var pasted: String?
        var lines: Int?
    }

    struct ToolCall: Decodable, Sendable, Equatable, Identifiable {
        var id: String
        var name: String
        var what: String
        var state: String
        var error: String?
        var tail: String?

        enum CodingKeys: String, CodingKey { case id, name, what, state, error, tail }

        init(from decoder: any Decoder) throws {
            let c = try decoder.container(keyedBy: CodingKeys.self)
            id = c.lenient(String.self, .id) ?? UUID().uuidString
            name = c.lenient(String.self, .name) ?? ""
            what = c.lenient(String.self, .what) ?? ""
            state = c.lenient(String.self, .state) ?? "done"
            error = c.lenient(String.self, .error)
            tail = c.lenient(String.self, .tail)
        }
    }

    struct Question: Decodable, Sendable, Equatable {
        struct Option: Decodable, Sendable, Equatable {
            var label: String
            var description: String?
        }

        var question: String
        var header: String?
        var multiSelect: Bool?
        var options: [Option]
    }

    var id: String
    var at: String?
    var kind: Kind
    var text: String?
    var html: String?
    var file: String?
    var task: String?
    var parts: [Part]?
    var summary: String?
    var doing: String?
    var ms: Double?
    var calls: [ToolCall]?
    var questions: [Question]?
    var answers: [String: String]?
    var error: String?
    var gone: Bool

    enum CodingKeys: String, CodingKey {
        case id, at, kind, text, html, file, task, parts, summary, doing, ms, calls, questions, answers, error, gone
    }

    init(id: String, kind: Kind, text: String? = nil, at: String? = nil, gone: Bool = false) {
        self.id = id
        self.kind = kind
        self.text = text
        self.at = at
        self.gone = gone
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        at = c.lenient(String.self, .at)
        kind = Kind(rawValue: c.lenient(String.self, .kind) ?? "") ?? .unknown
        text = c.lenient(String.self, .text)
        html = c.lenient(String.self, .html)
        file = c.lenient(String.self, .file)
        task = c.lenient(String.self, .task)
        parts = c.lenient([Part].self, .parts)
        summary = c.lenient(String.self, .summary)
        doing = c.lenient(String.self, .doing)
        ms = c.lenient(Double.self, .ms)
        calls = c.lenient([ToolCall].self, .calls)
        questions = c.lenient([Question].self, .questions)
        let raw = c.lenient([String: JSONValue].self, .answers)
        answers = raw?.compactMapValues(\.string)
        error = c.lenient(String.self, .error)
        gone = c.lenient(Bool.self, .gone) ?? false
    }

    /// Its words in one line, a paste's included, as the page compares a message it sent
    /// with the item that comes for it.
    var plainText: String {
        let whole = parts.map { $0.map { $0.pasted ?? $0.text ?? "" }.joined(separator: " ") } ?? text ?? ""
        return whole.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }
}

/// The prompt the agent waits at (`GET /api/prompt/…`, the `prompt` event), or none.
struct Prompt: Decodable, Sendable, Equatable {
    struct Option: Decodable, Sendable, Equatable {
        var key: String
        var label: String
    }

    var who: String?
    var question: String
    var options: [Option]
    var id: String
    var asked: [String]
    var review: Bool

    enum CodingKeys: String, CodingKey { case who, question, options, id, asked, review }

    init(id: String, question: String, options: [Option], who: String? = nil, asked: [String] = []) {
        self.id = id
        self.question = question
        self.options = options
        self.who = who
        self.asked = asked
        self.review = false
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = c.lenient(String.self, .id) ?? ""
        who = c.lenient(String.self, .who)
        question = c.lenient(String.self, .question) ?? ""
        options = c.lenient([Option].self, .options) ?? []
        asked = c.lenient([String].self, .asked) ?? []
        review = c.lenient(Bool.self, .review) ?? false
    }
}

/// Whether the agent works now (`working` event): how long its turn has run as it was
/// sent, and what it does when that's known.
enum Working: Sendable, Equatable {
    case unknown
    case idle
    case turn(ms: Double, doing: String?, tool: String?)

    init(_ value: JSONValue) {
        switch value {
        case .bool(false): self = .idle
        case .object(let o):
            var ms = 0.0
            if case .number(let n)? = o["ms"] { ms = n }
            var tool: String?
            if case .object(let t)? = o["tool"] { tool = t["text"]?.string }
            self = .turn(ms: ms, doing: o["doing"]?.string, tool: tool)
        default: self = .unknown
        }
    }
}

/// What an action answered: `{ok, said, error}`, or `{ok, running, act}` for a slow one.
struct ActAnswer: Decodable, Sendable, Equatable {
    var ok: Bool
    var said: String?
    var error: String?
    var running: Bool
    var act: String?
    /// It isn't known whether it was typed (it failed once it was typing).
    var unknown: Bool

    enum CodingKeys: String, CodingKey { case ok, said, error, running, act, unknown }

    init(ok: Bool, said: String? = nil, error: String? = nil, running: Bool = false, act: String? = nil, unknown: Bool = false) {
        self.ok = ok
        self.said = said
        self.error = error
        self.running = running
        self.act = act
        self.unknown = unknown
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        ok = c.lenient(Bool.self, .ok) ?? false
        said = c.lenient(String.self, .said)
        error = c.lenient(String.self, .error)
        running = c.lenient(Bool.self, .running) ?? false
        act = c.lenient(String.self, .act)
        unknown = c.lenient(Bool.self, .unknown) ?? false
    }
}

/// A slow action ended (`done` event).
struct Done: Decodable, Sendable, Equatable {
    var act: String?
    var repo: String?
    var task: String?
    var action: String?
    var ok: Bool
    var said: String?
    var error: String?
    var force: Bool?
}

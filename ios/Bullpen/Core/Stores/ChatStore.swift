// One agent's chat as the app has it: its items, read with `/api/chat` and kept up with the
// stream's `chat` events, its prompt, whether it works, what Claude Code suggests, and what
// was sent from here. Kept by the app across fold and unfold, with where it was scrolled to.
import Foundation
import Observation

@MainActor
@Observable
final class ChatStore {
    enum Load: Equatable {
        case loading
        case ok
        case failed(APIError)
    }

    struct Pressed: Equatable {
        var id: String
        var key: String
        var sent: Bool
    }

    struct Reply: Equatable {
        var text: String
        var state: Send.State
    }

    let agent: AgentRef
    private let api: APIClient
    var toast: (String, Bool) -> Void = { _, _ in }

    private(set) var load: Load = .loading
    private(set) var items: [ChatItem] = []
    private(set) var more = false
    private(set) var loadingEarlier = false
    private(set) var cursor: Int?
    private(set) var transcript: String?
    private(set) var source: String?
    private(set) var why: String?
    private(set) var title: String?

    private(set) var prompt: Prompt?
    private(set) var pressed: Pressed?
    private(set) var refused: String?

    private(set) var working: Working = .unknown
    private(set) var workingHeard = Date()
    private(set) var suggestion: String?

    private(set) var sends: [Send] = []
    private var claimed: Set<String> = []
    private(set) var reply: Reply?

    var anchor: String?
    var onRead: () -> Void = {}

    init(agent: AgentRef, api: APIClient) {
        self.agent = agent
        self.api = api
    }

    func read() async {
        if items.isEmpty { load = .loading }
        do {
            let page = try await api.chat(agent)
            take(page)
            load = .ok
            onRead()
        } catch {
            if error.isCancellation { return }
            load = .failed(error as? APIError ?? .other(error.localizedDescription))
        }
        await readPrompt()
    }

    func readPrompt() async {
        guard let p = try? await api.prompt(agent) else { return }
        hearPrompt(p)
    }

    func readEarlier() async {
        guard more, !loadingEarlier, let first = items.first else { return }
        loadingEarlier = true
        defer { loadingEarlier = false }
        guard let page = try? await api.chat(agent, before: first.id) else { return }
        let known = Set(items.map(\.id))
        items = page.items.filter { !known.contains($0.id) } + items
        more = page.more
    }

    private func take(_ page: ChatPage) {
        items = page.items
        more = page.more
        cursor = page.cursor
        transcript = page.transcript
        source = page.source
        why = page.why
        title = page.agent?.title
        settle()
    }

    var streamQuery: [URLQueryItem] {
        var q = [URLQueryItem(name: "watch", value: agent.watch)]
        guard load == .ok, let cursor else { return q }
        q.append(URLQueryItem(name: "cursor", value: String(cursor)))
        if let transcript { q.append(URLQueryItem(name: "transcript", value: transcript)) }
        if let source { q.append(URLQueryItem(name: "source", value: source)) }
        return q
    }

    func hear(_ event: SSEEvent) {
        let data = Data(event.data.utf8)
        switch event.name {
        case "chat":
            guard load == .ok, let page = try? JSONDecoder().decode(ChatPage.self, from: data) else { return }
            hearChat(page)
        case "prompt":
            hearPrompt(try? JSONDecoder().decode(Lenient<Prompt>.self, from: data).value)
        case "working":
            working = (try? JSONDecoder().decode(JSONValue.self, from: data)).map(Working.init) ?? .unknown
            workingHeard = Date()
        case "suggestion":
            suggestion = try? JSONDecoder().decode(String.self, from: data)
        default:
            break
        }
    }

    func hearChat(_ page: ChatPage) {
        if page.reset {
            items = []
            more = page.more
            source = page.source
            why = page.why
        }
        if let c = page.cursor {
            cursor = c
            transcript = page.transcript
        }
        merge(page.items)
    }

    func merge(_ new: [ChatItem]) {
        guard !new.isEmpty else { return }
        var at: [String: Int] = [:]
        for (i, item) in items.enumerated() { at[item.id] = i }
        for item in new {
            if let i = at[item.id] {
                items[i] = item
            } else {
                at[item.id] = items.count
                items.append(item)
            }
        }
        settle()
    }

    func hearPrompt(_ p: Prompt?) {
        if p?.id != prompt?.id {
            pressed = nil
            if p == nil { refused = nil }
        }
        prompt = p
    }

    func workingNow(_ now: Date = Date()) -> Working {
        guard case .turn(let ms, let doing, let tool) = working else { return working }
        return .turn(ms: ms + now.timeIntervalSince(workingHeard) * 1000, doing: doing, tool: tool)
    }

    var ownPrompt: Prompt? {
        guard let prompt else { return nil }
        guard let who = prompt.who else { return prompt }
        return who == agent.promptWho || (agent.isChief && who == "chief") ? prompt : nil
    }

    var queued: [ChatItem] { items.filter { $0.kind == .queued && !$0.gone } }

    func send(_ text: String, now: Bool) {
        let words = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty else { return }
        claimed.formUnion(items.map(\.id))
        sends.append(Send(text: words, now: now))
        suggestion = nil
        pump()
    }

    private func pump() {
        guard !sends.contains(where: { $0.state == .sending }),
            let i = sends.firstIndex(where: { $0.state == .waiting })
        else { return }
        sends[i].state = .sending
        let s = sends[i]
        let others = queued.count
        Task {
            var body = ActBody(text: Send.plain(s.text), send: s.uid)
            if s.now {
                body.now = true
                body.others = others
            }
            let answer = await api.act(agent, "tell", body)
            finish(s.id, answer)
        }
    }

    private func finish(_ id: UUID, _ answer: ActAnswer) {
        guard let i = sends.firstIndex(where: { $0.id == id }) else { return pump() }
        if answer.ok {
            sends[i].state = .sent(answer.said ?? "Sent")
            let done = id
            Task { [weak self] in
                try? await Task.sleep(for: .seconds(300))
                self?.sends.removeAll { $0.id == done }
            }
            settle()
            return pump()
        }
        let why = answer.error ?? "It wasn't sent."
        sends[i].state = answer.unknown ? .unknown(why) : .failed(why)
        for j in sends.indices where sends[j].state == .waiting {
            sends[j].state = .failed("Not sent: the one before it wasn't.")
        }
    }

    func retry(_ id: UUID) {
        guard let i = sends.firstIndex(where: { $0.id == id }) else { return }
        var s = sends.remove(at: i)
        if case .failed = s.state { s = Send(text: s.text, now: s.now) }
        s.state = .waiting
        s.at = Date()
        sends.append(s)
        pump()
    }

    func edit(_ id: UUID) -> String? {
        guard let i = sends.firstIndex(where: { $0.id == id }) else { return nil }
        return sends.remove(at: i).text
    }

    func sendNow(_ item: ChatItem) {
        let others = max(0, queued.count - 1)
        Task {
            let body = ActBody(text: item.text ?? item.plainText, send: UUID().uuidString.lowercased(), others: others)
            let answer = await api.act(agent, "now", body)
            toast(answer.ok ? answer.said ?? "Sent now" : answer.error ?? "It wasn't sent now.", !answer.ok)
        }
    }

    private func settle() {
        let (gone, now) = Sends.answered(sends, by: items, claimed: claimed)
        claimed = now
        if !gone.isEmpty { sends.removeAll { gone.contains($0.id) } }
    }

    func press(_ key: String, on p: Prompt) {
        pressed = Pressed(id: p.id, key: key, sent: false)
        refused = nil
        Task {
            let answer = await api.act(agent, "answer", ActBody(key: key, prompt: p.id))
            if answer.ok {
                if pressed?.id == p.id { pressed?.sent = true }
            } else {
                pressed = nil
                refused = answer.error ?? "It wasn't pressed."
                await readPrompt()
            }
        }
    }

    func sendReply(_ text: String) {
        let words = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !words.isEmpty else { return }
        reply = Reply(text: words, state: .sending)
        let uid = UUID().uuidString.lowercased()
        Task {
            let answer = await api.act(agent, "reply", ActBody(text: Send.plain(words), send: uid))
            let why = answer.error ?? "It wasn't sent."
            reply = Reply(text: words, state: answer.ok ? .sent(answer.said ?? "Sent") : answer.unknown ? .unknown(why) : .failed(why))
        }
    }

    func clearReply() { reply = nil }
}

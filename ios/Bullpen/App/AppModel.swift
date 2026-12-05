// What the app shares: the server, the snapshot, the chats it keeps, what's selected (one
// selection for the folded and the unfolded layout), the drafts, the event streams, and
// the slow actions it started.
import Foundation
import Observation
import SwiftUI

enum AppTab: String, Hashable, Codable { case inbox, repos, chief, settings }

enum Connection: Equatable {
    case connecting
    case live
    case down(APIError?)
}

@MainActor
@Observable
final class AppModel {
    let api: APIClient
    let drafts = DraftStore()

    private(set) var fleet: Fleet?
    private(set) var inbox: [FleetRow] = []
    private(set) var sections: [FleetSection] = []
    private(set) var tally = Tally()
    private(set) var connection: Connection = .connecting

    /// The chat that's open, in either layout.
    var selection: AgentRef? {
        didSet { if selection != oldValue { syncPaths() } }
    }
    var tab: AppTab = .inbox
    var inboxPath: [AgentRef] = [] {
        didSet { if tab == .inbox { selection = inboxPath.last } }
    }
    var reposPath: [AgentRef] = [] {
        didSet { if tab == .repos { selection = reposPath.last } }
    }
    /// The chief's chat in a column of its own beside the chat that's open (unfolded).
    var chiefPinned: Bool = UserDefaults.standard.bool(forKey: "chiefPinned") {
        didSet { UserDefaults.standard.set(chiefPinned, forKey: "chiefPinned") }
    }

    private(set) var toast: Toast?
    /// The slow actions started here, by task, until their `done`.
    private(set) var running: [String: Running] = [:]
    /// A drop the worktree refused: asks again, to drop anyway.
    var forceAsk: AgentRef?

    struct Toast: Equatable, Identifiable {
        let id = UUID()
        var text: String
        var bad: Bool
    }

    struct Running: Equatable {
        var action: String
        var act: String?
    }

    @ObservationIgnored private var chats: [AgentRef: ChatStore] = [:]
    @ObservationIgnored private var chatOrder: [AgentRef] = []
    @ObservationIgnored private var shown: [AgentRef] = []
    @ObservationIgnored private var streams: [String: EventStream] = [:]
    @ObservationIgnored private var feeder: String?
    @ObservationIgnored private var lastID = ""
    @ObservationIgnored private var reconcileTask: Task<Void, Never>?
    @ObservationIgnored private var backgroundAt: Date?

    init(server: URL = ServerAddress.current(), configuration: URLSessionConfiguration = .default) {
        api = APIClient(server: server, configuration: configuration)
    }

    // MARK: The snapshot

    func start() {
        reconcile()
        Task { await readFleet() }
    }

    func readFleet() async {
        do {
            setFleet(try await api.fleet())
        } catch {
            if error.isCancellation { return }
            if fleet == nil || connection != .live { connection = .down(error as? APIError) }
        }
    }

    func setFleet(_ f: Fleet) {
        guard f != fleet else { return }
        fleet = f
        inbox = FleetRows.inbox(f)
        sections = FleetRows.sections(f)
        tally = FleetRows.tally(inbox)
    }

    func row(_ agent: AgentRef) -> FleetRow? { FleetRows.row(fleet, agent) }

    // MARK: Chats

    func chat(_ agent: AgentRef) -> ChatStore {
        if let c = chats[agent] { return c }
        let c = ChatStore(agent: agent, api: api)
        c.toast = { [weak self] text, bad in self?.say(text, bad: bad) }
        c.onRead = { [weak self] in self?.streams[agent.watch]?.reopen() }
        chats[agent] = c
        chatOrder.append(agent)
        let keep = Set(shown).union([selection, .chief].compactMap { $0 })
        while chatOrder.count > 12, let old = chatOrder.first(where: { !keep.contains($0) }) {
            chatOrder.removeAll { $0 == old }
            chats[old] = nil
        }
        return c
    }

    /// A chat is on screen: its stream is opened (and closed once it isn't, a moment later,
    /// so a fold or unfold that redraws it doesn't drop it).
    func show(_ agent: AgentRef) {
        shown.append(agent)
        scheduleReconcile()
    }

    func hide(_ agent: AgentRef) {
        if let i = shown.firstIndex(of: agent) { shown.remove(at: i) }
        scheduleReconcile()
    }

    private func scheduleReconcile() {
        reconcileTask?.cancel()
        reconcileTask = Task {
            try? await Task.sleep(for: .milliseconds(400))
            if !Task.isCancelled { reconcile() }
        }
    }

    // MARK: Streams

    /// One stream for each chat on screen, or one for the snapshot alone with none; the
    /// first feeds the snapshot (each carries it), the rest their chats.
    private func reconcile() {
        var wanted: [String] = []
        var agents: [String: AgentRef] = [:]
        for a in shown where agents[a.watch] == nil {
            wanted.append(a.watch)
            agents[a.watch] = a
        }
        if wanted.isEmpty { wanted = ["fleet"] }
        for (key, stream) in streams where !wanted.contains(key) {
            stream.stop()
            streams[key] = nil
        }
        feeder = wanted.first
        for key in wanted where streams[key] == nil {
            let agent = agents[key]
            let stream = EventStream(
                api: api, lastID: lastID,
                query: { [weak self] in agent.flatMap { self?.chats[$0]?.streamQuery } ?? [] },
                onEvent: { [weak self] event in self?.hear(event, from: key, agent: agent) },
                onState: { [weak self] state in self?.streamState(state, from: key) })
            streams[key] = stream
            stream.start()
        }
    }

    private func streamState(_ state: EventStream.State, from key: String) {
        guard key == feeder else { return }
        switch state {
        case .live: connection = .live
        case .connecting: if connection != .live { connection = .connecting }
        case .dropped(let error): connection = .down(error)
        }
    }

    private func hear(_ event: SSEEvent, from key: String, agent: AgentRef?) {
        if !event.id.isEmpty { lastID = event.id }
        let data = Data(event.data.utf8)
        switch event.name {
        case "fleet":
            guard key == feeder, let f = try? JSONDecoder().decode(Fleet.self, from: data) else { return }
            connection = .live
            setFleet(f)
        case "done":
            if let d = try? JSONDecoder().decode(Done.self, from: data) { finished(d) }
        case "chat", "prompt", "working", "suggestion":
            if let agent { chats[agent]?.hear(event) }
        default:
            break
        }
    }

    /// Back in the foreground after 5 seconds or more: the phone may have cut the streams
    /// without saying, so each is opened again, from its last event.
    func phase(_ phase: ScenePhase) {
        switch phase {
        case .background:
            backgroundAt = Date()
            drafts.save()
        case .active:
            if let at = backgroundAt, Date().timeIntervalSince(at) > 5 {
                for stream in streams.values { stream.reopen() }
            }
            backgroundAt = nil
        default:
            break
        }
    }

    /// Talk to another server: everything read from the last one goes.
    func setServer(_ url: URL) {
        UserDefaults.standard.set(url.absoluteString, forKey: ServerAddress.storageKey)
        api.server = url
        for stream in streams.values { stream.stop() }
        streams = [:]
        chats = [:]
        chatOrder = []
        lastID = ""
        fleet = nil
        inbox = []
        sections = []
        tally = Tally()
        running = [:]
        connection = .connecting
        start()
    }

    // MARK: Actions

    static let slow: Set<String> = ["accept", "drop", "start", "resume", "up"]

    func isRunning(_ agent: AgentRef) -> String? { running[agent.taskKey]?.action }

    /// Run an action on a task, a coordinator or the chief. A slow one's end comes as `done`.
    func act(_ agent: AgentRef, _ action: String, _ body: ActBody = ActBody()) {
        let key = agent.taskKey
        let slow = Self.slow.contains(action)
        if slow { running[key] = Running(action: action) }
        Task {
            let answer = await api.act(agent, action, body)
            if slow && !answer.running { running[key] = nil }
            if answer.running, let act = answer.act {
                running[key] = Running(action: action, act: act)
                Task {
                    try? await Task.sleep(for: .seconds(300))
                    if running[key]?.act == act { running[key] = nil }
                }
            }
            if !answer.ok {
                say(answer.error ?? "It didn't work.", bad: true)
            } else if !answer.running, let said = answer.said, !said.isEmpty {
                say(said)
            }
        }
    }

    func finished(_ d: Done) {
        let key = "\(d.repo ?? "")/\(d.task ?? "")"
        guard let r = running[key], r.act != nil, r.act == d.act else { return }
        running[key] = nil
        say(d.ok ? (d.said ?? "\(d.task ?? ""): done") : "\(d.task ?? ""): \(d.error ?? "it didn't work")", bad: !d.ok)
        if d.action == "drop", d.force == true, let repo = d.repo, let task = d.task {
            forceAsk = .task(repo, task)
        }
    }

    func say(_ text: String, bad: Bool = false) {
        let t = Toast(text: text, bad: bad)
        toast = t
        Task {
            try? await Task.sleep(for: .seconds(bad ? 7 : 4))
            if toast == t { toast = nil }
        }
    }

    func dismissToast() { toast = nil }

    // MARK: Fold and unfold

    /// The folded layout's tabs and stacks follow the selection: the chief's tab for the
    /// chief, else the chat pushed on the tab it was opened from (the inbox by default).
    private func syncPaths() {
        guard let s = selection else { return }
        if s.isChief {
            if tab == .inbox || tab == .repos { return }
            tab = .chief
            return
        }
        switch tab {
        case .repos where reposPath.last != s: reposPath = [s]
        case .inbox where inboxPath.last != s: inboxPath = [s]
        case .chief, .settings:
            if inboxPath.last != s && reposPath.last != s { inboxPath = [s] }
        default: break
        }
    }

    /// The folded layout is shown: it opens on the chat that was open unfolded.
    func enterCompact() {
        guard let s = selection else { return }
        if s.isChief {
            tab = .chief
        } else if reposPath.last == s {
            tab = .repos
        } else {
            if inboxPath.last != s { inboxPath = [s] }
            tab = .inbox
        }
    }

    /// The unfolded layout is shown: it opens on the chat that was open folded.
    func enterRegular() {
        switch tab {
        case .chief: selection = .chief
        case .inbox: if let s = inboxPath.last { selection = s }
        case .repos: if let s = reposPath.last { selection = s }
        case .settings: break
        }
    }
}

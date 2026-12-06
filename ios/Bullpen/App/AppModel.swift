// What the app shares: the server, the snapshot, the chats it keeps, what's selected (one
// selection for the folded and the unfolded layout), which Done sections are open, the
// drafts, the event streams, and the slow actions it started.
import Foundation
import Observation
import SwiftUI

enum AppTab: String, Hashable, Codable { case inbox, repos, chief, settings }

@MainActor
@Observable
final class AppModel {
    let api: APIClient
    let drafts = DraftStore()

    private(set) var fleet: Fleet?
    private(set) var inbox: [FleetRow] = []
    private(set) var sections: [FleetSection] = []
    private(set) var tally = Tally()
    private(set) var liveness = Liveness()
    var connection: Connection { liveness.connection }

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
    var chiefPinned: Bool = UserDefaults.standard.bool(forKey: "chiefPinned") {
        didSet { UserDefaults.standard.set(chiefPinned, forKey: "chiefPinned") }
    }

    private(set) var toast: Toast?
    private(set) var running: [String: Running] = [:]
    var forceAsk: AgentRef?
    var doneOpen: Set<String> = []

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
    @ObservationIgnored private var settleTask: Task<Void, Never>?
    @ObservationIgnored private var fleetsHeard = 0
    @ObservationIgnored private var backgroundAt: Date?

    init(server: URL = ServerAddress.current(), configuration: URLSessionConfiguration = .default) {
        api = APIClient(server: server, configuration: configuration)
    }

    func start() {
        reconcile()
        Task { await readFleet() }
    }

    func readFleet() async {
        do {
            setFleet(try await api.fleet())
        } catch {
            if error.isCancellation { return }
            if fleet == nil || connection != .live { liveness.fail(error as? APIError) }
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
        liveness.hear(state)
        if liveness.waiting { settleLater() }
    }

    private func settleLater() {
        guard settleTask == nil else { return }
        settleTask = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(1))
                guard let self else { return }
                self.liveness.settle()
                if !self.liveness.waiting { return self.settleTask = nil }
            }
        }
    }

    private func hear(_ event: SSEEvent, from key: String, agent: AgentRef?) {
        if !event.id.isEmpty { lastID = event.id }
        switch event.name {
        case "fleet":
            guard key == feeder else { return }
            liveness.hear(.live)
            fleetsHeard += 1
            let heard = fleetsHeard
            let text = event.data
            Task {
                guard let f = await Self.decodeFleet(text), heard == fleetsHeard else { return }
                setFleet(f)
            }
        case "done":
            if let d = try? JSONDecoder().decode(Done.self, from: Data(event.data.utf8)) { finished(d) }
        case "chat", "prompt", "working", "suggestion":
            if let agent { chats[agent]?.hear(event) }
        default:
            break
        }
    }

    @concurrent nonisolated static func decodeFleet(_ text: String) async -> Fleet? {
        try? JSONDecoder().decode(Fleet.self, from: Data(text.utf8))
    }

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

    func setServer(_ url: URL) {
        UserDefaults.standard.set(url.absoluteString, forKey: ServerAddress.storageKey)
        api.server = url
        for stream in streams.values { stream.stop() }
        streams = [:]
        chats = [:]
        chatOrder = []
        lastID = ""
        fleetsHeard += 1
        fleet = nil
        inbox = []
        sections = []
        tally = Tally()
        running = [:]
        settleTask?.cancel()
        settleTask = nil
        liveness = Liveness()
        start()
    }

    static let slow: Set<String> = ["accept", "drop", "start", "resume", "up"]

    func isRunning(_ agent: AgentRef) -> String? { running[agent.taskKey]?.action }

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

    func enterRegular() {
        switch tab {
        case .chief: selection = .chief
        case .inbox: if let s = inboxPath.last { selection = s }
        case .repos: if let s = reposPath.last { selection = s }
        case .settings: break
        }
    }
}

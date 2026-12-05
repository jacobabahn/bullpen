// The snapshot as rows: the inbox (what needs you, across repositories) and each
// coordinator's section, in the orders `web/src/page/sections.js` and Mission keep.
// Plain functions over the snapshot.
import Foundation

struct FleetRow: Identifiable, Equatable, Sendable {
    enum Kind: Sendable { case task, coordinator }

    var kind: Kind
    var repo: String
    var dir: String
    var id: String
    var group: String
    var status: String
    var title: String
    var line: String
    var since: Date?
    var entry: TaskEntry?
    var coordinator: Coordinator?

    var key: String { "\(dir)/\(id)" }
    var agent: AgentRef { kind == .coordinator ? .coordinator(repo, id) : .task(repo, id) }
    var mark: MarkKind { kind == .coordinator ? .coordinator(status) : .task(status) }

    var wash: Wash {
        guard group == "needs" else { return .none }
        if kind == .coordinator || status == "needs" { return .amber }
        return status == "stopped" ? .red : .green
    }

    /// Needed you for over 5 minutes: its age is a filled pill.
    func overdue(now: Date = Date()) -> Bool {
        guard let since, wash == .amber else { return false }
        return now.timeIntervalSince(since) > 5 * 60
    }

    static func task(_ repo: Repo, _ t: TaskEntry) -> FleetRow {
        let task = t.task
        return FleetRow(
            kind: .task, repo: repo.name, dir: repo.dir, id: task.id, group: t.group, status: task.status,
            title: task.title, line: t.words, since: Words.date(task.since ?? task.updated), entry: t)
    }

    static func coordinator(_ repo: Repo, _ c: Coordinator) -> FleetRow {
        let state = MarkKind.coordinator(c.word).words
        return FleetRow(
            kind: .coordinator, repo: repo.name, dir: repo.dir, id: c.id, group: c.group, status: c.word,
            title: "\(repo.name)'s coordinator", line: c.text.isEmpty ? state : "\(state): \(c.text)",
            since: c.at.map { Date(timeIntervalSince1970: $0) }, coordinator: c)
    }
}

struct FleetSection: Identifiable, Equatable, Sendable {
    var id: String
    var repo: String
    var coordinator: FleetRow?
    var tasks: [FleetRow]
    var done: [FleetRow]
    /// Its coordinator is gone and nothing of it needs you, is ready or finished.
    var quiet: Bool
}

struct Tally: Equatable, Sendable {
    var amber = 0
    var red = 0
    var green = 0

    var needsYou: Int { amber + red }

    /// "2 need you · 1 stopped · 3 ready", what has any.
    var words: String {
        var out: [String] = []
        if amber > 0 { out.append("\(amber) \(amber == 1 ? "needs" : "need") you") }
        if red > 0 { out.append("\(red) stopped") }
        if green > 0 { out.append("\(green) ready") }
        return out.joined(separator: " · ")
    }
}

enum FleetRows {
    static let inboxOrder = ["needs": 0, "stopped": 0, "ready": 2, "finished": 2]
    static let sectionOrder = [
        "needs": 0, "stopped": 1, "ready": 2, "finished": 2, "review": 3, "working": 4, "triage": 5, "todo": 6,
    ]

    /// What needs you, across repositories: tasks that need you or stopped, coordinators
    /// blocked at a prompt, then what's ready or finished; each the longest waiting first.
    static func inbox(_ fleet: Fleet) -> [FleetRow] {
        var rows: [FleetRow] = []
        for repo in fleet.repos {
            rows += repo.coordinators.map { FleetRow.coordinator(repo, $0) }.filter { $0.group == "needs" }
            rows += repo.tasks.map { FleetRow.task(repo, $0) }.filter { $0.group == "needs" }
        }
        func rank(_ r: FleetRow) -> Int { r.kind == .coordinator ? 1 : inboxOrder[r.status] ?? 3 }
        return rows.sorted { a, b in
            rank(a) != rank(b) ? rank(a) < rank(b) : (a.since ?? .distantFuture) < (b.since ?? .distantFuture)
        }
    }

    static func tally(_ rows: [FleetRow]) -> Tally {
        var t = Tally()
        for r in rows {
            switch r.wash {
            case .amber: t.amber += 1
            case .red: t.red += 1
            case .green: t.green += 1
            case .none: break
            }
        }
        return t
    }

    /// A section for each coordinator, its tasks under it (a task whose coordinator isn't
    /// listed is under its repository's first), and one of a repository's own when it has
    /// tasks and no coordinator. Quiet ones go last.
    static func sections(_ fleet: Fleet) -> [FleetSection] {
        var out: [FleetSection] = []
        for repo in fleet.repos {
            var mine = repo.coordinators.map { c in
                FleetSection(
                    id: "\(repo.dir)/\(c.id)", repo: repo.name, coordinator: FleetRow.coordinator(repo, c), tasks: [], done: [],
                    quiet: false)
            }
            if mine.isEmpty && !repo.tasks.isEmpty {
                mine = [FleetSection(id: repo.dir, repo: repo.name, coordinator: nil, tasks: [], done: [], quiet: false)]
            }
            for t in repo.tasks {
                let row = FleetRow.task(repo, t)
                let at = mine.firstIndex { $0.coordinator?.id == t.task.coordinator } ?? 0
                guard mine.indices.contains(at) else { continue }
                if row.group == "done" { mine[at].done.append(row) } else { mine[at].tasks.append(row) }
            }
            for i in mine.indices {
                mine[i].tasks.sort { a, b in
                    let (ra, rb) = (sectionOrder[a.status] ?? 7, sectionOrder[b.status] ?? 7)
                    return ra != rb ? ra < rb : (a.since ?? .distantFuture) < (b.since ?? .distantFuture)
                }
                mine[i].done.sort { ($0.since ?? .distantPast) > ($1.since ?? .distantPast) }
                let gone = mine[i].coordinator?.status == "gone"
                mine[i].quiet = gone && !mine[i].tasks.contains { $0.group == "needs" }
            }
            out += mine
        }
        return out.filter { !$0.quiet } + out.filter(\.quiet)
    }

    /// The task's row in the snapshot, whoever's chat (worker or reviewer) is open.
    static func row(_ fleet: Fleet?, _ agent: AgentRef) -> FleetRow? {
        guard let fleet, !agent.isChief else { return nil }
        for repo in fleet.repos where repo.name == agent.repo {
            if agent.isCoordinator, let c = repo.coordinators.first(where: { $0.id == agent.id }) {
                return FleetRow.coordinator(repo, c)
            }
            if let t = repo.tasks.first(where: { $0.task.id == agent.id }) { return FleetRow.task(repo, t) }
        }
        return nil
    }
}

// The snapshot, `GET /api/fleet` and the stream's `fleet` event: `bullpen repos --json`'s
// shape with what bullpen web adds (each row's `group`, a task's `confirm`, the chief).
import Foundation

struct Fleet: Decodable, Sendable, Equatable {
    var repos: [Repo] = []
    var chief: Chief?
    var error: String?

    enum CodingKeys: String, CodingKey { case repos, chief, error }

    init(repos: [Repo] = [], chief: Chief? = nil, error: String? = nil) {
        self.repos = repos
        self.chief = chief
        self.error = error
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        repos = c.lenient([Repo].self, .repos) ?? []
        chief = c.lenient(Chief.self, .chief)
        error = c.lenient(String.self, .error)
    }
}

struct Repo: Decodable, Sendable, Equatable, Identifiable {
    var name: String
    var dir: String
    var coordinators: [Coordinator]
    var tasks: [TaskEntry]
    var running: Running?

    var id: String { dir }

    struct Running: Decodable, Sendable, Equatable {
        var now: Int
        var max: Int
        var queued: Int
    }

    enum CodingKeys: String, CodingKey { case name, dir, coordinators, tasks, running }

    init(name: String, dir: String, coordinators: [Coordinator] = [], tasks: [TaskEntry] = [], running: Running? = nil) {
        self.name = name
        self.dir = dir
        self.coordinators = coordinators
        self.tasks = tasks
        self.running = running
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        name = try c.decode(String.self, forKey: .name)
        dir = c.lenient(String.self, .dir) ?? name
        coordinators = c.lenient([Coordinator].self, .coordinators) ?? []
        tasks = c.lenient([TaskEntry].self, .tasks) ?? []
        running = c.lenient(Running.self, .running)
    }
}

struct Coordinator: Decodable, Sendable, Equatable {
    var id: String
    var alive: Bool
    /// working, idle, blocked, gone or unknown: what its mark shows.
    var word: String
    var text: String
    /// When it was last known to have changed, in seconds since 1970.
    var at: Double?
    var group: String
    var block: String?

    enum CodingKeys: String, CodingKey { case id, alive, word, text, at, group, block }

    init(id: String, word: String, text: String = "", group: String = "active", at: Double? = nil, alive: Bool = true) {
        self.id = id
        self.word = word
        self.text = text
        self.group = group
        self.at = at
        self.alive = alive
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        alive = c.lenient(Bool.self, .alive) ?? false
        word = c.lenient(String.self, .word) ?? "idle"
        text = c.lenient(String.self, .text) ?? ""
        at = c.lenient(Double.self, .at)
        group = c.lenient(String.self, .group) ?? "active"
        block = c.lenient(String.self, .block)
    }
}

struct TaskEntry: Decodable, Sendable, Equatable {
    var words: String
    var doing: String
    var group: String
    var task: TaskInfo
    var confirm: Confirm?

    enum CodingKeys: String, CodingKey { case words, doing, group, task, confirm }

    init(task: TaskInfo, words: String = "", group: String = "active", confirm: Confirm? = nil) {
        self.task = task
        self.words = words
        self.doing = ""
        self.group = group
        self.confirm = confirm
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        task = try c.decode(TaskInfo.self, forKey: .task)
        words = c.lenient(String.self, .words) ?? ""
        doing = c.lenient(String.self, .doing) ?? ""
        group = c.lenient(String.self, .group) ?? "active"
        confirm = c.lenient(Confirm.self, .confirm)
    }
}

/// What Accept and Drop ask first, in the board's words; `accept` only for a task that's
/// ready or finished, `force` for a drop the worktree refused.
struct Confirm: Decodable, Sendable, Equatable {
    struct Ask: Decodable, Sendable, Equatable {
        var ask: String
        var risky: Bool
    }

    var accept: Ask?
    var drop: Ask?
    var force: Ask?
}

struct TaskInfo: Decodable, Sendable, Equatable {
    var id: String
    var title: String
    var status: String
    var since: String?
    var updated: String?
    var coordinator: String?
    var pr: String?
    var local: Bool
    var diffstat: String?
    var risk: Risk?
    var why: String?
    var model: String?
    /// Set while the coordinator asks the person about it (`bullpen ask`); its question is `why`.
    var ask: JSONValue?
    var hasReview: Bool
    var reviewRound: Int?

    struct Risk: Decodable, Sendable, Equatable {
        var level: String?
        var why: String?
    }

    private struct Review: Decodable { var round: Int? }

    enum CodingKeys: String, CodingKey {
        case id, title, status, since, updated, coordinator, pr, local, diffstat, risk, why, model, ask, review
    }

    init(id: String, title: String, status: String, since: String? = nil, why: String? = nil, ask: JSONValue? = nil) {
        self.id = id
        self.title = title
        self.status = status
        self.since = since
        self.why = why
        self.ask = ask
        self.local = false
        self.hasReview = false
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        id = try c.decode(String.self, forKey: .id)
        title = c.lenient(String.self, .title) ?? ""
        status = c.lenient(String.self, .status) ?? ""
        since = c.lenient(String.self, .since)
        updated = c.lenient(String.self, .updated)
        coordinator = c.lenient(String.self, .coordinator)
        pr = c.lenient(String.self, .pr)
        local = c.lenient(Bool.self, .local) ?? false
        diffstat = c.lenient(String.self, .diffstat)
        risk = c.lenient(Risk.self, .risk)
        why = c.lenient(String.self, .why)
        model = c.lenient(String.self, .model)
        ask = c.lenient(JSONValue.self, .ask)
        let review = c.lenient(Review.self, .review)
        hasReview = review != nil
        reviewRound = review?.round
    }

    /// The coordinator asks the person about it, and waits for a `reply`.
    var asks: Bool { status == "needs" && (ask?.isTruthy ?? false) }
}

struct Chief: Decodable, Sendable, Equatable {
    /// working, idle, blocked, gone or unknown.
    var state: String
    var alive: Bool
    var hold: Hold?
    var asks: Int

    struct Hold: Decodable, Sendable, Equatable {
        var by: String?
        var since: String?
    }

    enum CodingKeys: String, CodingKey { case state, alive, hold, asks }

    init(state: String, alive: Bool = true, hold: Hold? = nil, asks: Int = 0) {
        self.state = state
        self.alive = alive
        self.hold = hold
        self.asks = asks
    }

    init(from decoder: any Decoder) throws {
        let c = try decoder.container(keyedBy: CodingKeys.self)
        state = c.lenient(String.self, .state) ?? "unknown"
        alive = c.lenient(Bool.self, .alive) ?? false
        hold = c.lenient(Hold.self, .hold)
        asks = c.lenient(Int.self, .asks) ?? 0
    }
}

// Which agent a chat is: a task's worker or reviewer, a coordinator, or the chief, and
// the server's paths for it.
import Foundation

struct AgentRef: Hashable, Codable, Sendable, Identifiable {
    enum Who: String, Codable, Sendable { case worker, reviewer, coordinator, chief }

    var repo: String
    var id: String
    var who: Who

    static let chief = AgentRef(repo: "", id: "chief", who: .chief)

    static func task(_ repo: String, _ id: String, reviewer: Bool = false) -> AgentRef {
        AgentRef(repo: repo, id: id, who: reviewer ? .reviewer : .worker)
    }

    static func coordinator(_ repo: String, _ id: String) -> AgentRef {
        AgentRef(repo: repo, id: id, who: .coordinator)
    }

    var isChief: Bool { who == .chief }
    var isCoordinator: Bool { who == .coordinator }
    var isTask: Bool { who == .worker || who == .reviewer }
    /// The task or coordinator, whoever's chat it is: a reviewer's acts go to its task.
    var taskKey: String { "\(repo)/\(id)" }

    /// `/api/chat/…`'s path and query.
    var chatPath: (path: [String], query: [URLQueryItem]) {
        switch who {
        case .chief: (["api", "chat", "chief"], [])
        case .coordinator: (["api", "chat", repo, id], [])
        case .worker, .reviewer: (["api", "chat", repo, id], [URLQueryItem(name: "who", value: who.rawValue)])
        }
    }

    var promptPath: [String] { isChief ? ["api", "prompt", "chief"] : ["api", "prompt", repo, id] }

    func actPath(_ action: String) -> [String] {
        isChief ? ["api", "act", "chief", action] : ["api", "act", repo, id, action]
    }

    /// The stream's `watch=`.
    var watch: String {
        switch who {
        case .chief: "chief"
        case .coordinator: "\(repo)/\(id)"
        case .worker, .reviewer: "\(repo)/\(id)/\(who.rawValue)"
        }
    }

    /// Who the prompt event names for this chat's own agent.
    var promptWho: String { who.rawValue }
}

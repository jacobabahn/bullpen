// What's typed in each agent's message box and reply line, not sent yet: the app's to
// keep, not a view's, so folding or unfolding the phone (another layout, other views)
// loses none of it; kept on the phone too, for the next launch.
import Foundation
import Observation

@MainActor
@Observable
final class DraftStore {
    private(set) var texts: [String: String] = [:]
    @ObservationIgnored private let defaults: UserDefaults
    @ObservationIgnored private let key = "drafts"

    init(defaults: UserDefaults = .standard) {
        self.defaults = defaults
        if let data = defaults.data(forKey: key), let saved = try? JSONDecoder().decode([String: String].self, from: data) {
            texts = saved
        }
    }

    static func box(_ agent: AgentRef) -> String { "box:\(agent.taskKey)/\(agent.who.rawValue)" }
    static func reply(_ agent: AgentRef) -> String { "reply:\(agent.taskKey)" }

    subscript(_ name: String) -> String {
        get { texts[name] ?? "" }
        set {
            texts[name] = newValue.isEmpty ? nil : newValue
        }
    }

    func save() {
        if let data = try? JSONEncoder().encode(texts) { defaults.set(data, forKey: key) }
    }
}

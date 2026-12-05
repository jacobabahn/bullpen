// The strip above the message box: what there is to decide about the task, when there's
// something to do (ready, finished, stopped, queued), with its button. Accept, Close and
// Drop ask first, in the board's words.
import SwiftUI

/// A question asked before an action, from the snapshot's `confirm`.
struct Ask: Identifiable, Equatable {
    var id: String { action + (force ? "!" : "") }
    var action: String
    var verb: String
    var question: String
    var risky: Bool
    var force = false

    static func accept(_ row: FleetRow) -> Ask? {
        guard let q = row.entry?.confirm?.accept else { return nil }
        return Ask(action: "accept", verb: row.status == "finished" ? "Close" : "Accept", question: q.ask, risky: q.risky)
    }

    static func drop(_ row: FleetRow) -> Ask? {
        guard let q = row.entry?.confirm?.drop else { return nil }
        return Ask(action: "drop", verb: "Drop", question: q.ask, risky: q.risky)
    }

    static func force(_ row: FleetRow) -> Ask {
        let q = row.entry?.confirm?.force
        return Ask(action: "drop", verb: "Drop anyway", question: q?.ask ?? "Discard uncommitted changes?", risky: true, force: true)
    }
}

enum Actions {
    static let doing = ["accept": "Accepting…", "drop": "Dropping…", "start": "Starting…", "resume": "Resuming…", "up": "Starting…"]

    /// What moves the task on, as the board's keys: Accept, Close, Resume, Start.
    static func main(_ status: String) -> (action: String, label: String)? {
        switch status {
        case "ready": ("accept", "Accept")
        case "finished": ("accept", "Close")
        case "stopped": ("resume", "Resume")
        case "todo": ("start", "Start")
        default: nil
        }
    }

    static func canDrop(_ status: String) -> Bool { ["todo", "stopped", "ready", "finished"].contains(status) }
}

struct Strip: View {
    var row: FleetRow
    var ask: (Ask) -> Void
    @Environment(AppModel.self) private var model

    var body: some View {
        if let main = Actions.main(row.status) {
            let busy = model.isRunning(row.agent)
            ViewThatFits(in: .horizontal) {
                HStack(spacing: 10) {
                    words.frame(maxWidth: .infinity, alignment: .leading)
                    button(main, busy: busy)
                }
                VStack(alignment: .leading, spacing: 8) {
                    words
                    button(main, busy: busy).frame(maxWidth: .infinity, alignment: .trailing)
                }
            }
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .background(background)
            .overlay(alignment: .top) { Rectangle().fill(edge).frame(height: row.status == "stopped" ? 2 : 1) }
            .accessibilityElement(children: .contain)
            .accessibilityLabel("\(row.id): \(row.mark.words)")
        }
    }

    private var background: Color {
        switch row.status {
        case "ready", "finished": Theme.greenFill
        case "stopped": Theme.redWash
        default: Theme.side
        }
    }

    private var edge: Color { row.status == "stopped" ? Theme.red : Theme.line }

    @ViewBuilder private var words: some View {
        let task = row.entry?.task
        if model.isRunning(row.agent) == "drop" {
            Label("Dropping…", systemImage: "hourglass").font(.footnote)
        } else if row.status == "ready" || row.status == "finished", let task {
            VStack(alignment: .leading, spacing: 2) {
                HStack(spacing: 8) {
                    if let level = task.risk?.level {
                        Text("\(Words.capitalized(level)) risk")
                            .font(.footnote.weight(.semibold))
                            .foregroundStyle(level == "high" ? Theme.redInk : level == "medium" ? Theme.amberInk : Theme.greenInk)
                    }
                    if let stat = task.diffstat { Text(stat).font(.footnote.monospacedDigit()).foregroundStyle(Theme.ink2) }
                }
                if let pr = task.pr, let url = URL(string: pr), pr.hasPrefix("http") {
                    Link(prWords(pr), destination: url).font(.footnote)
                } else if task.local {
                    Text("Local branch").font(.footnote).foregroundStyle(Theme.ink2)
                }
            }
        } else {
            Text(row.line.isEmpty ? row.mark.words : row.line)
                .font(.footnote)
                .foregroundStyle(row.status == "stopped" ? Theme.redInk : Theme.ink2)
                .lineLimit(3)
        }
    }

    private func button(_ main: (action: String, label: String), busy: String?) -> some View {
        Button {
            if main.action == "accept", let a = Ask.accept(row) {
                ask(a)
            } else {
                model.act(row.agent, main.action)
            }
        } label: {
            if busy == main.action {
                HStack(spacing: 6) {
                    ProgressView().controlSize(.small)
                    Text(Actions.doing[main.action] ?? "…")
                }
            } else {
                Text(main.label).fontWeight(.semibold)
            }
        }
        .buttonStyle(.borderedProminent)
        .tint(main.action == "accept" ? Theme.green : Theme.primary)
        .controlSize(.large)
        .disabled(busy != nil)
    }

    private func prWords(_ url: String) -> String {
        guard let r = url.range(of: "/pull/") else { return "Pull request" }
        let n = url[r.upperBound...].prefix { $0.isNumber }
        return n.isEmpty ? "Pull request" : "Pull request #\(n)"
    }
}

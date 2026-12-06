// The fleet's lists: the inbox (what needs you, first), the repositories' sections, and
// both in one list for the unfolded layout's sidebar.
import SwiftUI

struct RowLink<Label: View>: View {
    var agent: AgentRef
    var selects: Bool
    var wash: Wash = .none
    @ViewBuilder var label: () -> Label
    @Environment(AppModel.self) private var model

    var body: some View {
        Group {
            if selects {
                label().tag(agent)
            } else {
                NavigationLink(value: agent) { label() }
            }
        }
        .listRowBackground(WashBackground(wash: wash, selected: selects && model.selection == agent))
        .listRowSeparator(.hidden)
    }
}

struct WashBackground: View {
    var wash: Wash
    var selected = false

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: 10, style: .continuous)
        shape.fill(Theme.raised)
            .overlay { shape.fill(wash.fill) }
            .overlay(alignment: .leading) {
                if wash != .none { Capsule().fill(wash.edge).frame(width: 3) }
            }
            .overlay {
                if selected {
                    shape.strokeBorder(Theme.accent, lineWidth: 2)
                        .background(shape.fill(Theme.accent.opacity(0.08)))
                }
            }
            .clipShape(shape)
            .padding(.horizontal, 6)
            .padding(.vertical, 2)
    }
}

extension View {
    func cardRow() -> some View {
        listRowBackground(WashBackground(wash: .none)).listRowSeparator(.hidden)
    }

    @ViewBuilder func connectionBanner(_ shows: Bool) -> some View {
        if shows {
            safeAreaInset(edge: .top, spacing: 0) { ConnectionBanner() }
        } else {
            self
        }
    }
}

struct InboxRows: View {
    var selects = false
    @Environment(AppModel.self) private var model

    var body: some View {
        if let chief = model.fleet?.chief, chief.asks > 0 {
            RowLink(agent: .chief, selects: selects, wash: .amber) {
                Label("The chief asks you \(chief.asks)", systemImage: "questionmark.bubble")
                    .foregroundStyle(Theme.amberInk)
            }
        }
        ForEach(model.inbox, id: \.key) { row in
            RowLink(agent: row.agent, selects: selects, wash: row.wash) { FleetRowView(row: row) }
        }
    }
}

struct SectionRows: View {
    var section: FleetSection
    var selects = false
    @Environment(AppModel.self) private var model
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    private var showDone: Bool { model.doneOpen.contains(section.id) }

    var body: some View {
        Section {
            if let c = section.coordinator {
                RowLink(agent: c.agent, selects: selects, wash: c.wash) { FleetRowView(row: c, showRepo: false) }
                if c.status == "gone" {
                    Button {
                        model.act(c.agent, "up")
                    } label: {
                        Label(model.isRunning(c.agent) == "up" ? "Starting…" : "Start its coordinator", systemImage: "play")
                    }
                    .disabled(model.isRunning(c.agent) != nil)
                    .cardRow()
                }
            }
            ForEach(section.tasks, id: \.key) { row in
                RowLink(agent: row.agent, selects: selects, wash: row.wash) { FleetRowView(row: row, showRepo: false) }
            }
            if !section.done.isEmpty {
                doneRow
                if showDone {
                    ForEach(section.done, id: \.key) { row in
                        RowLink(agent: row.agent, selects: selects, wash: row.wash) { FleetRowView(row: row, showRepo: false) }
                    }
                }
            }
        } header: {
            HStack {
                Text(section.repo)
                if section.quiet { Text("· quiet").foregroundStyle(Theme.ink3) }
            }
        }
    }

    private var doneRow: some View {
        Button {
            withAnimation(reduceMotion ? nil : .spring(duration: 0.25, bounce: 0)) {
                if showDone { model.doneOpen.remove(section.id) } else { model.doneOpen.insert(section.id) }
            }
        } label: {
            HStack {
                Text("Done · \(section.done.count)").foregroundStyle(Theme.ink2)
                Spacer(minLength: 8)
                Image(systemName: "chevron.right")
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(Theme.ink3)
                    .rotationEffect(.degrees(showDone ? 90 : 0))
            }
            .frame(minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityValue(showDone ? "Shown" : "Hidden")
        .accessibilityHint(showDone ? "Hides the finished tasks" : "Shows the finished tasks")
        .cardRow()
    }
}

struct InboxView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        List {
            if model.fleet != nil {
                Section {
                    InboxRows()
                } header: {
                    if !model.tally.words.isEmpty { Text(model.tally.words).foregroundStyle(Theme.amberInk) }
                }
            }
        }
        .overlay { FleetEmpty(inbox: true) }
        .scrollContentBackground(.hidden)
        .background(Theme.page)
        .refreshable { await model.readFleet() }
        .connectionBanner(ConnectionBanner.shows(model.connection, read: model.fleet != nil))
        .navigationTitle("Inbox")
    }
}

struct ReposView: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        List {
            ForEach(model.sections) { SectionRows(section: $0) }
        }
        .overlay { FleetEmpty(inbox: false) }
        .scrollContentBackground(.hidden)
        .background(Theme.page)
        .refreshable { await model.readFleet() }
        .connectionBanner(ConnectionBanner.shows(model.connection, read: model.fleet != nil))
        .navigationTitle("Repositories")
    }
}

struct FleetList: View {
    @Binding var selection: AgentRef?
    @Environment(AppModel.self) private var model

    var body: some View {
        List(selection: $selection) {
            Section("Chief") {
                RowLink(agent: .chief, selects: true) { ChiefRow() }
            }
            Section {
                InboxRows(selects: true)
                if model.fleet != nil && model.inbox.isEmpty {
                    Text("Nothing needs you").foregroundStyle(Theme.ink3).cardRow()
                }
            } header: {
                Text(model.tally.words.isEmpty ? "Inbox" : "Inbox · \(model.tally.words)")
            }
            ForEach(model.sections) { SectionRows(section: $0, selects: true) }
        }
        .overlay { if model.fleet == nil { FleetEmpty(inbox: false) } }
        .scrollContentBackground(.hidden)
        .background(Theme.side)
        .refreshable { await model.readFleet() }
        .connectionBanner(ConnectionBanner.shows(model.connection, read: model.fleet != nil))
    }
}

struct ChiefRow: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        let chief = model.fleet?.chief
        HStack(spacing: 10) {
            MarkView(kind: chief.map { .coordinator($0.state) } ?? .coordUnknown)
            VStack(alignment: .leading, spacing: 2) {
                Text("Chief").foregroundStyle(Theme.ink)
                Text(ChiefWords.says(chief)).font(.footnote).foregroundStyle(Theme.ink2)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

struct FleetEmpty: View {
    var inbox: Bool
    @Environment(AppModel.self) private var model

    var body: some View {
        if let fleet = model.fleet {
            if let error = fleet.error {
                EmptyState(title: "The fleet can't be read", symbol: "exclamationmark.triangle", words: error)
            } else if inbox && model.inbox.isEmpty && (model.fleet?.chief?.asks ?? 0) == 0 {
                EmptyState(title: "Nothing needs you", symbol: "checkmark.circle", words: runningWords(fleet))
            } else if !inbox && model.sections.isEmpty {
                EmptyState(title: "No repositories", symbol: "square.grid.2x2", words: "Start a coordinator with bullpen up.")
            }
        } else if case .down(let error) = model.connection {
            EmptyState(
                title: "Can't reach bullpen web", symbol: "wifi.exclamationmark",
                words: error?.words ?? "The stream dropped.") {
                Button("Try again") { Task { await model.readFleet() } }
                    .buttonStyle(.borderedProminent)
            }
        } else {
            ProgressView("Reading the fleet…")
        }
    }

    private func runningWords(_ fleet: Fleet) -> String {
        let now = fleet.repos.reduce(0) { $0 + ($1.running?.now ?? 0) }
        let queued = fleet.repos.reduce(0) { $0 + ($1.running?.queued ?? 0) }
        if now == 0 && queued == 0 { return "Nothing is running." }
        return queued > 0 ? "\(now) running, \(queued) queued." : "\(now) running."
    }
}

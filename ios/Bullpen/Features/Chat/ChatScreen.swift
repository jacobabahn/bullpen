// An agent's chat: its header, its items and the cards that ask, the strip, and the
// message box. The same view folded and unfolded; where it's scrolled to and what's typed
// are the app's, so a fold or an unfold keeps them.
import SwiftUI

struct ChatScreen: View {
    var agent: AgentRef
    @Environment(AppModel.self) private var model
    @Environment(\.horizontalSizeClass) private var sizeClass
    @State private var asking: Ask?

    var body: some View {
        let store = model.chat(agent)
        let row = model.row(agent)
        VStack(spacing: 0) {
            if agent.isChief { ChiefBar() }
            if let row, row.entry?.task.hasReview == true { WhoPicker(agent: agent) }
            ChatScroll(store: store, row: row)
            if let row, row.kind == .task { Strip(row: row) { asking = $0 } }
            Composer(store: store, off: off(row), placeholder: placeholder)
        }
        .background(Theme.page)
        .navigationTitle(title(row))
        .navigationBarTitleDisplayMode(.inline)
        .toolbar { toolbar(row) }
        .keepsNavigationBar()
        .task(id: agent) {
            model.show(agent)
            await store.read()
        }
        .onDisappear { model.hide(agent) }
        .confirmationDialog(asking?.question ?? "", isPresented: isAsking, titleVisibility: .visible, presenting: asking) { a in
            Button(a.verb, role: a.risky ? .destructive : nil) {
                model.act(agent.isTask ? .task(agent.repo, agent.id) : agent, a.action, a.force ? ActBody(force: true) : ActBody())
            }
            Button("Cancel", role: .cancel) {}
        }
        .onChange(of: model.forceAsk) { _, force in
            guard let force, force.taskKey == agent.taskKey, let row else { return }
            model.forceAsk = nil
            asking = Ask.force(row)
        }
    }

    private var isAsking: Binding<Bool> {
        Binding(get: { asking != nil }, set: { if !$0 { asking = nil } })
    }

    private var placeholder: String {
        switch agent.who {
        case .chief: "Tell the chief"
        case .coordinator: "Say to the coordinator"
        case .reviewer: "Tell its worker"
        case .worker: "Tell \(agent.id)"
        }
    }

    /// Why the box takes nothing now: a closed task, or a prompt to answer first.
    private func off(_ row: FleetRow?) -> String? {
        let store = model.chat(agent)
        if store.ownPrompt != nil { return "Answer the card above first." }
        if agent.isChief { return model.fleet?.chief == nil ? "The chief isn't running." : nil }
        guard let row else { return model.fleet == nil ? nil : "It isn't running: there's nothing to type to." }
        if row.kind == .task && ["done", "dropped"].contains(row.status) {
            return "It isn't running: there's nothing to type to."
        }
        if row.kind == .coordinator && row.status == "gone" { return "Its coordinator is gone: start it first." }
        return nil
    }

    private func title(_ row: FleetRow?) -> String {
        if agent.isChief { return "Chief" }
        if agent.isCoordinator { return "\(agent.repo) · \(agent.id)" }
        return row?.title.isEmpty == false ? row!.title : agent.id
    }

    @ToolbarContentBuilder private func toolbar(_ row: FleetRow?) -> some ToolbarContent {
        ToolbarItem(placement: .principal) {
            VStack(spacing: 0) {
                Text(title(row)).font(.headline).lineLimit(1)
                Text(subtitle(row)).font(.caption).foregroundStyle(Theme.ink2).lineLimit(1)
            }
            .accessibilityElement(children: .combine)
        }
        ToolbarItem(placement: .topBarTrailing) {
            Menu {
                if sizeClass == .regular && !agent.isChief {
                    Button(model.chiefPinned ? "Unpin the chief" : "Pin the chief beside this chat",
                        systemImage: model.chiefPinned ? "pin.slash" : "pin") { model.chiefPinned.toggle() }
                }
                if let row, row.kind == .task, Actions.canDrop(row.status), let drop = Ask.drop(row) {
                    Button("Drop…", systemImage: "trash", role: .destructive) { asking = drop }
                        .disabled(model.isRunning(row.agent) != nil)
                }
                if let row, row.kind == .coordinator, row.status == "gone" {
                    Button("Start its coordinator", systemImage: "play") { model.act(row.agent, "up") }
                }
                Button("Read again", systemImage: "arrow.clockwise") { Task { await model.chat(agent).read() } }
            } label: {
                Image(systemName: "ellipsis.circle").accessibilityLabel("More")
            }
        }
        if sizeClass == .regular && agent.isChief && model.chiefPinned {
            ToolbarItem(placement: .topBarTrailing) {
                Button("Unpin", systemImage: "pin.slash") { model.chiefPinned = false }
            }
        }
    }

    private func subtitle(_ row: FleetRow?) -> String {
        if agent.isChief { return ChiefWords.says(model.fleet?.chief) }
        guard let row else { return agent.id }
        var parts = [row.id, row.mark.words]
        if let model = row.entry?.task.model { parts.append(model) }
        if agent.isTask { parts.append(row.repo) }
        return parts.joined(separator: " · ")
    }
}

/// Worker or Reviewer, once the task has a review.
struct WhoPicker: View {
    var agent: AgentRef
    @Environment(AppModel.self) private var model

    var body: some View {
        Picker("Whose chat", selection: Binding(
            get: { agent.who },
            set: { open(AgentRef.task(agent.repo, agent.id, reviewer: $0 == .reviewer)) })
        ) {
            Text("Worker").tag(AgentRef.Who.worker)
            Text("Reviewer").tag(AgentRef.Who.reviewer)
        }
        .pickerStyle(.segmented)
        .padding(.horizontal, 14)
        .padding(.vertical, 6)
    }

    private func open(_ other: AgentRef) {
        if model.selection == agent { model.selection = other }
        switch model.tab {
        case .inbox where model.inboxPath.last == agent: model.inboxPath[model.inboxPath.count - 1] = other
        case .repos where model.reposPath.last == agent: model.reposPath[model.reposPath.count - 1] = other
        default: break
        }
    }
}

/// The items, the bubbles of what was sent, the cards that ask and the working line; at
/// its end, it stays at its end as items come.
struct ChatScroll: View {
    @Bindable var store: ChatStore
    var row: FleetRow?
    @Environment(AppModel.self) private var model
    @State private var atEnd = true
    @State private var scrolling = false
    private static let end = "end"

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: 12) {
                    header
                    ForEach(store.items) { item in
                        ChatItemView(item: item, store: store).id(item.id)
                    }
                    ForEach(store.sends) { send in
                        SendBubble(send: send, store: store) { text in
                            let key = DraftStore.box(store.agent)
                            let typed = model.drafts[key]
                            model.drafts[key] = typed.isEmpty ? text : text + "\n" + typed
                        }
                        .id(send.id.uuidString)
                    }
                    cards
                    WorkingLine(store: store).id("working")
                    Color.clear.frame(height: 1).id(Self.end)
                }
                .scrollTargetLayout()
                .padding(.horizontal, 14)
                .padding(.vertical, 12)
            }
            .scrollPosition(id: $store.anchor, anchor: .top)
            .defaultScrollAnchor(.bottom)
            .scrollDismissesKeyboard(.interactively)
            .onAppear {
                atEnd = store.anchor == nil
                Task { restore(proxy) }
            }
            .onScrollGeometryChange(for: Bool.self) { g in
                g.contentOffset.y + g.containerSize.height >= g.contentSize.height + g.contentInsets.bottom - 24
            } action: { _, end in
                guard scrolling else { return }
                atEnd = end
                if end { store.anchor = nil }
            }
            .onScrollPhaseChange { _, phase in scrolling = phase != .idle }
            .onChange(of: store.anchor) { _, anchor in
                if atEnd && anchor != nil { store.anchor = nil }
            }
            .onChange(of: store.items.last?.id) { _, _ in follow(proxy) }
            .onChange(of: store.sends.count) { _, _ in follow(proxy) }
            .onChange(of: store.prompt?.id) { _, _ in follow(proxy) }
        }
    }

    private func restore(_ proxy: ScrollViewProxy) {
        guard !store.items.isEmpty else { return }
        if let anchor = store.anchor {
            proxy.scrollTo(anchor, anchor: .top)
        } else {
            proxy.scrollTo(Self.end, anchor: .bottom)
        }
    }

    /// At its end (nothing kept to come back to), it stays there.
    private func follow(_ proxy: ScrollViewProxy) {
        guard store.anchor == nil || store.anchor == Self.end || store.anchor == "working" else { return }
        withAnimation(.snappy) { proxy.scrollTo(Self.end, anchor: .bottom) }
    }

    @ViewBuilder private var header: some View {
        switch store.load {
        case .loading where store.items.isEmpty:
            ProgressView("Reading its chat…").frame(maxWidth: .infinity).padding(.top, 40)
        case .failed(let error) where store.items.isEmpty:
            EmptyState(title: "Its chat can't be read", symbol: "exclamationmark.bubble", words: error.words) {
                Button("Try again") { Task { await store.read() } }.buttonStyle(.borderedProminent)
            }
        default:
            if store.more {
                Button(store.loadingEarlier ? "Reading…" : "Earlier") { Task { await store.readEarlier() } }
                    .frame(maxWidth: .infinity)
                    .disabled(store.loadingEarlier)
            }
            if store.source == "title" {
                Text("Its conversation was matched by its title: a guess.")
                    .font(.caption).foregroundStyle(Theme.ink3)
            }
            if store.items.isEmpty && store.load == .ok {
                EmptyState(
                    title: "Nothing said yet", symbol: "bubble.left",
                    words: store.why ?? "Its chat starts with its first message.")
            }
        }
    }

    @ViewBuilder private var cards: some View {
        if let row, let task = row.entry?.task, task.asks, store.agent.who == .worker {
            AskCard(question: task.why ?? "", store: store)
        }
        if let prompt = store.prompt {
            if store.ownPrompt != nil {
                PromptCard(prompt: prompt, agentName: store.agent.isChief ? "The chief" : store.agent.id, store: store)
            } else if let who = prompt.who {
                Label("Its \(who) is at a prompt: answer it in the \(who)'s chat.", systemImage: "exclamationmark.bubble")
                    .font(.footnote)
                    .foregroundStyle(Theme.amberInk)
            }
        }
    }
}

/// The chief's state, Start when it isn't running, and Hold or Release.
struct ChiefBar: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        let chief = model.fleet?.chief
        let busy = model.isRunning(.chief)
        HStack(spacing: 10) {
            MarkView(kind: chief.map { .coordinator($0.state) } ?? .coordUnknown)
            Text(ChiefWords.says(chief))
                .font(.footnote)
                .foregroundStyle(chief?.hold != nil ? Theme.amberInk : Theme.ink2)
                .frame(maxWidth: .infinity, alignment: .leading)
            if chief == nil || chief?.state == "gone" {
                Button(busy == "start" ? "Starting…" : "Start the chief") { model.act(.chief, "start") }
                    .buttonStyle(.borderedProminent)
                    .disabled(busy != nil || model.connection != .live)
            }
            if let chief {
                let held = chief.hold != nil
                Button(held ? "Release" : "Hold") { model.act(.chief, held ? "release" : "hold") }
                    .buttonStyle(.bordered)
                    .tint(held ? Theme.amber : Theme.red)
                    .disabled(busy != nil)
                    .accessibilityHint(held ? "Lets it act again" : "Stops every act of the chief's at once")
            }
        }
        .controlSize(.small)
        .padding(.horizontal, 14)
        .padding(.vertical, 8)
        .background(Theme.side)
    }
}

private extension View {
    @ViewBuilder func keepsNavigationBar() -> some View {
        if #available(iOS 27, *) {
            toolbarMinimizationBehavior(.never, for: .navigationBar)
        } else {
            self
        }
    }
}

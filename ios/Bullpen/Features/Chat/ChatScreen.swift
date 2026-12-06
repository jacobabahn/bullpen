// An agent's chat: its header, its items and the cards that ask, the strip, and the
// message box. The same view folded and unfolded; where it's scrolled to and what's typed
// are the app's, so a fold or an unfold keeps them. The chief's bar and the worker and
// reviewer picker sit above the chat, the strip and the message box below it, as bars the
// chat scrolls under, so its first and last lines are never behind them.
import SwiftUI

struct ChatScreen: View {
    var agent: AgentRef
    @Environment(AppModel.self) private var model
    @Environment(\.horizontalSizeClass) private var sizeClass
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var asking: Ask?
    @State private var confirmed = 0

    var body: some View {
        let store = model.chat(agent)
        let row = model.row(agent)
        ChatScroll(store: store, row: row)
        .bar(.top, when: Self.hasTopBar(agent, row)) {
            Group {
                if agent.isChief { ChiefBar() }
                if let row, row.entry?.task.hasReview == true { WhoPicker(agent: agent) }
            }
            .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        }
        .bar(.bottom) {
            Group {
                if let row, row.kind == .task { Strip(row: row) { asking = $0 } }
                Composer(store: store, off: off(row), placeholder: placeholder)
            }
            .dynamicTypeSize(...DynamicTypeSize.accessibility1)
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
        .sensoryFeedback(.impact(weight: .heavy), trigger: confirmed)
        .confirmationDialog(asking?.question ?? "", isPresented: isAsking, titleVisibility: .visible, presenting: asking) { a in
            Button(a.verb, role: a.risky ? .destructive : nil) {
                confirmed += 1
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

    static func hasTopBar(_ agent: AgentRef, _ row: FleetRow?) -> Bool {
        agent.isChief || row?.entry?.task.hasReview == true
    }

    private func pin(_ pinned: Bool) {
        withAnimation(RegularRoot.columnMotion(reduceMotion)) { model.chiefPinned = pinned }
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
        guard let title = row?.title, !title.isEmpty else { return agent.id }
        return title
    }

    @ToolbarContentBuilder private func toolbar(_ row: FleetRow?) -> some ToolbarContent {
        ToolbarItem(placement: .principal) {
            VStack(spacing: 0) {
                let under = Self.subtitle(agent, row, chief: model.fleet?.chief)
                Text(title(row)).font(.headline).lineLimit(1)
                if !under.isEmpty {
                    Text(under).font(.caption).foregroundStyle(Theme.ink2).lineLimit(1)
                }
            }
            .accessibilityElement(children: .combine)
        }
        ToolbarItem(placement: .topBarTrailing) {
            Menu {
                if sizeClass == .regular && !agent.isChief {
                    Button(model.chiefPinned ? "Unpin the chief" : "Pin the chief beside this chat",
                        systemImage: model.chiefPinned ? "pin.slash" : "pin") { pin(!model.chiefPinned) }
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
                Button("Unpin", systemImage: "pin.slash") { pin(false) }
            }
        }
    }

    static func subtitle(_ agent: AgentRef, _ row: FleetRow?, chief: Chief?) -> String {
        if agent.isChief { return ChiefWords.says(chief) }
        guard let row else { return agent.isCoordinator ? "" : agent.id }
        var parts = agent.isCoordinator ? [] : [row.id]
        parts.append(row.mark.words)
        if let model = row.entry?.task.model { parts.append(model) }
        if agent.isTask { parts.append(row.repo) }
        return parts.joined(separator: " · ")
    }
}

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
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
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

struct ChatScroll: View {
    @Bindable var store: ChatStore
    var row: FleetRow?
    @Environment(AppModel.self) private var model
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var atEnd = true
    @State private var nearEnd = true
    @State private var dragged = false
    private static let end = "end"
    private static let gap: CGFloat = 12

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                VStack(alignment: .leading, spacing: 0) {
                    Group { header }.padding(.top, Self.gap)
                    ForEach(store.items) { item in
                        ChatItemView(item: item, store: store).padding(.top, Self.gap).id(item.id)
                    }
                    ForEach(store.sends) { send in
                        SendBubble(send: send, store: store) { text in
                            let key = DraftStore.box(store.agent)
                            let typed = model.drafts[key]
                            model.drafts[key] = typed.isEmpty ? text : text + "\n" + typed
                        }
                        .padding(.top, Self.gap)
                        .id(send.id.uuidString)
                    }
                    Group { cards }.padding(.top, Self.gap)
                    WorkingLine(store: store, gap: Self.gap).id("working")
                    Color.clear.frame(height: Self.gap).id(Self.end)
                }
                .scrollTargetLayout()
                .padding(.horizontal, 14)
            }
            .scrollPosition(id: $store.anchor, anchor: .top)
            .defaultScrollAnchor(.bottom)
            .scrollDismissesKeyboard(.interactively)
            .softTopEdge()
            .onAppear {
                atEnd = store.anchor == nil
                Task { restore(proxy) }
            }
            .onScrollGeometryChange(for: Bool.self) { g in
                g.contentOffset.y + g.contentInsets.top + g.containerSize.height >= g.contentSize.height - 24
            } action: { _, end in
                nearEnd = end
                if dragged { settle(end) }
            }
            .onScrollPhaseChange { old, phase in
                dragged = Self.byHand(phase)
                if Self.byHand(old) && !dragged { settle(nearEnd) }
            }
            .onChange(of: store.anchor) { _, anchor in
                if atEnd && !dragged && anchor != nil { store.anchor = nil }
            }
            .onChange(of: store.items.last?.id) { _, _ in follow(proxy, animated: false) }
            .onChange(of: store.sends.count) { old, new in if new > old { toEnd(proxy) } }
            .onChange(of: store.prompt?.id) { _, _ in follow(proxy, animated: false) }
            .overlay(alignment: .bottomTrailing) {
                let shows = !atEnd && !store.items.isEmpty
                ZStack {
                    if shows {
                        LatestButton { toEnd(proxy) }
                            .transition(reduceMotion ? .opacity : .scale(scale: 0.9).combined(with: .opacity))
                    }
                }
                .padding(16)
                .animation(reduceMotion ? .easeOut(duration: 0.15) : .spring(duration: 0.25, bounce: 0), value: shows)
            }
        }
    }

    private static func byHand(_ phase: ScrollPhase) -> Bool {
        phase == .tracking || phase == .interacting || phase == .decelerating
    }

    private func settle(_ end: Bool) {
        atEnd = end
        if end { store.anchor = nil }
    }

    private func restore(_ proxy: ScrollViewProxy) {
        guard !store.items.isEmpty else { return }
        if let anchor = store.anchor {
            proxy.scrollTo(anchor, anchor: .top)
        } else {
            proxy.scrollTo(Self.end, anchor: .bottom)
        }
    }

    private func follow(_ proxy: ScrollViewProxy, animated: Bool = true) {
        guard atEnd || store.anchor == nil else { return }
        store.anchor = nil
        if animated && !reduceMotion {
            withAnimation(.snappy) { proxy.scrollTo(Self.end, anchor: .bottom) }
        } else {
            proxy.scrollTo(Self.end, anchor: .bottom)
        }
    }

    private func toEnd(_ proxy: ScrollViewProxy) {
        atEnd = true
        follow(proxy)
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

struct ChiefBar: View {
    @Environment(AppModel.self) private var model
    @ScaledMetric(relativeTo: .footnote) private var markSize: CGFloat = 16
    @Environment(\.dynamicTypeSize) private var typeSize
    @State private var pressed = 0

    var body: some View {
        let chief = model.fleet?.chief
        Group {
            if typeSize.isAccessibilitySize {
                VStack(alignment: .leading, spacing: 6) {
                    words(chief)
                    HStack(spacing: 10) { buttons(chief) }
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            } else {
                HStack(spacing: 10) {
                    words(chief).frame(maxWidth: .infinity, alignment: .leading)
                    buttons(chief)
                }
            }
        }
        .padding(.horizontal, 14)
        .padding(.vertical, 6)
        .sensoryFeedback(.impact(weight: .medium), trigger: pressed)
    }

    private func words(_ chief: Chief?) -> some View {
        HStack(spacing: 10) {
            MarkView(kind: chief.map { .coordinator($0.state) } ?? .coordUnknown, size: markSize)
            Text(ChiefWords.says(chief))
                .font(.footnote)
                .foregroundStyle(chief?.hold != nil ? Theme.amberInk : Theme.ink2)
        }
    }

    @ViewBuilder private func buttons(_ chief: Chief?) -> some View {
        let busy = model.isRunning(.chief)
        if chief == nil || chief?.state == "gone" {
            Button(busy == "start" ? "Starting…" : "Start the chief") {
                pressed += 1
                model.act(.chief, "start")
            }
            .buttonStyle(.borderedProminent)
            .fixedSize()
            .disabled(busy != nil || model.connection != .live)
        }
        if let chief {
            let held = chief.hold != nil
            Button(held ? "Release" : "Hold") {
                pressed += 1
                model.act(.chief, held ? "release" : "hold")
            }
            .buttonStyle(.bordered)
            .fixedSize()
            .tint(held ? Theme.amber : Theme.red)
            .disabled(busy != nil)
            .accessibilityHint(held ? "Lets it act again" : "Stops every act of the chief's at once")
        }
    }
}

struct LatestButton: View {
    var action: () -> Void

    var body: some View {
        Button(action: action) {
            Image(systemName: "arrow.down")
                .font(.body.weight(.semibold))
                .foregroundStyle(Theme.ink)
                .frame(width: 44, height: 44)
                .contentShape(Circle())
        }
        .buttonStyle(.press)
        .floating(Circle())
        .accessibilityLabel("To the latest")
        .accessibilityHint("Scrolls to its newest message")
    }
}

extension View {
    @ViewBuilder func bar<Content: View>(
        _ edge: VerticalEdge, when shown: Bool = true, @ViewBuilder content: @escaping () -> Content
    ) -> some View {
        if !shown {
            self
        } else if #available(iOS 26, *) {
            safeAreaBar(edge: edge, spacing: 0) { VStack(spacing: 0, content: content) }
        } else {
            safeAreaInset(edge: edge, spacing: 0) { VStack(spacing: 0, content: content).background(.bar) }
        }
    }

    @ViewBuilder func softTopEdge() -> some View {
        if #available(iOS 26, *) {
            scrollEdgeEffectStyle(.soft, for: .top)
        } else {
            self
        }
    }

    @ViewBuilder func floating(_ shape: some Shape) -> some View {
        if #available(iOS 26, *) {
            glassEffect(.regular.interactive(), in: shape)
        } else {
            background(.regularMaterial, in: shape)
                .overlay(shape.stroke(Theme.line2, lineWidth: 0.5))
                .shadow(color: .black.opacity(0.12), radius: 8, y: 2)
        }
    }

    @ViewBuilder func keepsNavigationBar() -> some View {
        if #available(iOS 27, *) {
            toolbarMinimizationBehavior(.never, for: .navigationBar)
        } else {
            self
        }
    }
}

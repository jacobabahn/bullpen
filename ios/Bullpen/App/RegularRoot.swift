// Unfolded, and on an iPad: the fleet beside the chat that's open, and the chief, when it's
// pinned, in a column of its own beside that chat. Pinning it hides the fleet's column, so
// the two chats share the width; the sidebar button brings the fleet back. The pin and the
// fleet's column move together, in one spring.
import SwiftUI

struct RegularRoot: View {
    @Environment(AppModel.self) private var model
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var columns: NavigationSplitViewVisibility = .all
    @State private var settings = false

    var body: some View {
        Group {
            if side {
                NavigationSplitView(columnVisibility: $columns) {
                    fleet
                } content: {
                    chat.navigationSplitViewColumnWidth(min: 320, ideal: 480)
                } detail: {
                    ChatScreen(agent: .chief)
                }
                .navigationSplitViewStyle(.balanced)
            } else {
                NavigationSplitView(columnVisibility: $columns) {
                    fleet
                } detail: {
                    NavigationStack { chat }
                }
            }
        }
        .sheet(isPresented: $settings) {
            NavigationStack { SettingsView() }
        }
        .onAppear { if model.chiefPinned { columns = .doubleColumn } }
        .onChange(of: model.chiefPinned) { _, pinned in
            withAnimation(Self.columnMotion(reduceMotion)) { columns = pinned ? .doubleColumn : .all }
        }
        .sensoryFeedback(.impact(weight: .light), trigger: model.chiefPinned)
    }

    private var side: Bool { model.chiefPinned && model.selection != .chief }

    static func columnMotion(_ reduceMotion: Bool) -> Animation? {
        reduceMotion ? nil : .spring(duration: 0.4, bounce: 0)
    }

    @ViewBuilder private var fleet: some View {
        @Bindable var model = model
        FleetList(selection: $model.selection)
            .navigationTitle("Bullpen")
            .toolbar {
                ToolbarItem(placement: .topBarTrailing) {
                    Button("Settings", systemImage: "gearshape") { settings = true }
                }
            }
            .navigationSplitViewColumnWidth(min: 260, ideal: 300, max: 360)
    }

    @ViewBuilder private var chat: some View {
        if let agent = model.selection {
            ChatScreen(agent: agent).id(agent)
        } else {
            EmptyState(
                title: "Nothing open", symbol: "bubble.left.and.bubble.right",
                words: model.tally.needsYou > 0 ? "\(model.tally.words). Pick one from the inbox." : "Pick a chat from the list.")
        }
    }
}

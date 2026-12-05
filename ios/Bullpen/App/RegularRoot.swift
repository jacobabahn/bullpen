// Unfolded, and on an iPad: the fleet beside the chat that's open, and the chief, when it's
// pinned, in a column of its own beside that chat. Pinning it hides the fleet's column, so
// the two chats share the width; the sidebar button brings the fleet back.
import SwiftUI

struct RegularRoot: View {
    @Environment(AppModel.self) private var model
    @State private var columns: NavigationSplitViewVisibility = .all
    @State private var settings = false

    var body: some View {
        @Bindable var model = model
        NavigationSplitView(columnVisibility: $columns) {
            FleetList(selection: $model.selection)
                .navigationTitle("Bullpen")
                .toolbar {
                    ToolbarItem(placement: .topBarTrailing) {
                        Button("Settings", systemImage: "gearshape") { settings = true }
                    }
                }
                .navigationSplitViewColumnWidth(min: 260, ideal: 300, max: 360)
        } detail: {
            detail
        }
        .sheet(isPresented: $settings) {
            NavigationStack { SettingsView() }
        }
        .onChange(of: model.chiefPinned) { _, pinned in
            withAnimation { columns = pinned ? .detailOnly : .all }
        }
    }

    @ViewBuilder private var detail: some View {
        let side = model.chiefPinned && model.selection != .chief
        HStack(spacing: 0) {
            NavigationStack {
                if let agent = model.selection {
                    ChatScreen(agent: agent).id(agent)
                } else {
                    EmptyState(
                        title: "Nothing open", symbol: "bubble.left.and.bubble.right",
                        words: model.tally.needsYou > 0 ? "\(model.tally.words). Pick one from the inbox." : "Pick a chat from the list.")
                }
            }
            .frame(maxWidth: .infinity)
            if side {
                Divider()
                NavigationStack { ChatScreen(agent: .chief) }
                    .frame(maxWidth: .infinity)
                    .transition(.move(edge: .trailing))
            }
        }
        .animation(.default, value: side)
    }
}

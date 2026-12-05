// Folded, and on any iPhone: Inbox, Repositories, the Chief and Settings as tabs; a row
// pushes its chat.
import SwiftUI

struct CompactRoot: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        @Bindable var model = model
        TabView(selection: $model.tab) {
            Tab("Inbox", systemImage: "tray", value: AppTab.inbox) {
                NavigationStack(path: $model.inboxPath) {
                    InboxView()
                        .navigationDestination(for: AgentRef.self) { ChatScreen(agent: $0) }
                }
            }
            .badge(model.tally.needsYou)

            Tab("Repositories", systemImage: "square.grid.2x2", value: AppTab.repos) {
                NavigationStack(path: $model.reposPath) {
                    ReposView()
                        .navigationDestination(for: AgentRef.self) { ChatScreen(agent: $0) }
                }
            }

            Tab("Chief", systemImage: "person.crop.circle.badge.checkmark", value: AppTab.chief) {
                NavigationStack {
                    ChatScreen(agent: .chief)
                }
            }
            .badge(model.fleet?.chief?.asks ?? 0)

            Tab("Settings", systemImage: "gearshape", value: AppTab.settings) {
                NavigationStack { SettingsView() }
            }
        }
        .tabViewStyle(.sidebarAdaptable)
    }
}

// The app: one model, shared by both layouts.
import SwiftUI

@main
struct BullpenApp: App {
    @State private var model = AppModel()
    @Environment(\.scenePhase) private var scenePhase

    var body: some Scene {
        WindowGroup {
            RootView()
                .environment(model)
                .tint(Theme.accent)
                .task { model.start() }
                .onChange(of: scenePhase) { _, phase in model.phase(phase) }
        }
    }
}

// The app: one model, shared by both layouts. A debug build launched with `-worstCase`
// reads the worst-case data instead of the server.
import SwiftUI

@main
struct BullpenApp: App {
    @State private var model = BullpenApp.model()
    @Environment(\.scenePhase) private var scenePhase

    static func model() -> AppModel {
        #if DEBUG
        if WorstCase.on { return AppModel(server: WorstCase.server, configuration: WorstCase.configuration) }
        #endif
        return AppModel()
    }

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

// The layout by the size class, never the screen's bounds: compact (the Duo folded, any
// iPhone) is tabs and a stack; regular (the Duo unfolded, an iPad) is a split view. Both
// read the app's one selection, so a fold or an unfold keeps the chat that's open.
import SwiftUI

struct RootView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.horizontalSizeClass) private var sizeClass

    var body: some View {
        Group {
            if sizeClass == .regular {
                RegularRoot()
                    .onAppear { model.enterRegular() }
            } else {
                CompactRoot()
                    .onAppear { model.enterCompact() }
            }
        }
        .background(Theme.page)
        .overlay(alignment: .bottom) { ToastHost() }
    }
}

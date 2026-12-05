// What the app says about itself: an empty or failed screen, the connection when it isn't
// live, and a toast for what an action said.
import SwiftUI

struct EmptyState<Actions: View>: View {
    var title: String
    var symbol: String
    var words: String
    @ViewBuilder var actions: () -> Actions

    init(title: String, symbol: String, words: String, @ViewBuilder actions: @escaping () -> Actions = { EmptyView() }) {
        self.title = title
        self.symbol = symbol
        self.words = words
        self.actions = actions
    }

    var body: some View {
        ContentUnavailableView {
            Label(title, systemImage: symbol).foregroundStyle(Theme.ink2)
        } description: {
            Text(words).foregroundStyle(Theme.ink2)
        } actions: {
            actions()
        }
    }
}

/// Over the fleet when the stream isn't live: reconnecting, or why it can't (off the
/// tailnet, refused), with what was read last still below it.
struct ConnectionBanner: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        switch model.connection {
        case .live:
            EmptyView()
        case .connecting:
            if model.fleet != nil { bar("Reconnecting…", symbol: "arrow.triangle.2.circlepath", bad: false) }
        case .down(let error):
            if model.fleet != nil {
                bar(error?.words ?? "Reconnecting…", symbol: error?.isUnreachable == true ? "wifi.slash" : "exclamationmark.triangle",
                    bad: error != nil)
            }
        }
    }

    private func bar(_ text: String, symbol: String, bad: Bool) -> some View {
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Image(systemName: symbol)
            Text(text).frame(maxWidth: .infinity, alignment: .leading)
            if bad {
                Button("Retry") { Task { await model.readFleet() } }
                    .font(.footnote.weight(.semibold))
            }
        }
        .font(.footnote)
        .foregroundStyle(bad ? Theme.redInk : Theme.ink2)
        .padding(.horizontal, 16)
        .padding(.vertical, 8)
        .background(bad ? Theme.redWash : Theme.side)
        .accessibilityElement(children: .combine)
    }
}

struct ToastHost: View {
    @Environment(AppModel.self) private var model

    var body: some View {
        if let toast = model.toast {
            Text(toast.text)
                .font(.callout)
                .foregroundStyle(toast.bad ? Theme.redInk : Theme.ink)
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .background(
                    RoundedRectangle(cornerRadius: 12).fill(toast.bad ? Theme.redFill : Theme.raised)
                        .shadow(color: .black.opacity(0.15), radius: 12, y: 4)
                )
                .padding(.horizontal, 16)
                .padding(.bottom, 90)
                .onTapGesture { model.dismissToast() }
                .transition(.move(edge: .bottom).combined(with: .opacity))
                .id(toast.id)
                .accessibilityAddTraits(.isStaticText)
                .onAppear { AccessibilityNotification.Announcement(toast.text).post() }
        }
    }
}

enum ChiefWords {
    static func says(_ chief: Chief?) -> String {
        guard let chief else { return "Not running" }
        var out = [MarkKind.coordinator(chief.state).words]
        if let hold = chief.hold { out.append(hold.by == "brake" ? "on hold: too many acts at once" : "on hold") }
        if chief.asks > 0 { out.append("asks you \(chief.asks)") }
        return out.joined(separator: " · ")
    }
}

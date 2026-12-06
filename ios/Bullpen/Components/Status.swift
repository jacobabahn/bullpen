// What the app says about itself: an empty or failed screen, the connection when it isn't
// live, and a toast for what an action said. A toast follows a finger down and goes when
// dragged or flicked down, the way it came; up, it resists. A tap dismisses it too.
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

struct ConnectionBanner: View {
    @Environment(AppModel.self) private var model

    static func shows(_ connection: Connection, read: Bool) -> Bool {
        read && connection != .live
    }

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
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack(alignment: .bottom) {
            if let toast = model.toast {
                ToastCard(toast: toast) { model.dismissToast() }
                    .transition(reduceMotion ? .opacity : .move(edge: .bottom).combined(with: .opacity))
                    .id(toast.id)
            }
        }
        .padding(.horizontal, 16)
        .padding(.bottom, 90)
        .animation(reduceMotion ? .easeOut(duration: 0.2) : .spring(duration: 0.35, bounce: 0), value: model.toast)
        .sensoryFeedback(trigger: model.toast) { _, new in new?.bad == true ? .error : nil }
    }
}

struct ToastCard: View {
    var toast: AppModel.Toast
    var dismiss: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var drag: CGFloat = 0

    var body: some View {
        Text(toast.text)
            .font(.callout)
            .foregroundStyle(toast.bad ? Theme.redInk : Theme.ink)
            .padding(.horizontal, 14)
            .padding(.vertical, 10)
            .frame(minHeight: 44)
            .background(
                RoundedRectangle(cornerRadius: 14, style: .continuous).fill(toast.bad ? Theme.redFill : Theme.raised)
                    .shadow(color: .black.opacity(0.15), radius: 12, y: 4)
            )
            .offset(y: drag)
            .onTapGesture(perform: dismiss)
            .gesture(swipe)
            .accessibilityAddTraits(.isStaticText)
            .accessibilityAction(named: "Dismiss", dismiss)
            .onAppear { AccessibilityNotification.Announcement(toast.text).post() }
    }

    private var swipe: some Gesture {
        DragGesture(minimumDistance: 8)
            .onChanged { value in drag = Self.follow(value.translation.height) }
            .onEnded { value in
                if value.translation.height > 40 || value.predictedEndTranslation.height > 120 {
                    dismiss()
                } else {
                    withAnimation(reduceMotion ? .easeOut(duration: 0.15) : .spring(duration: 0.3, bounce: 0.2)) { drag = 0 }
                }
            }
    }

    static func follow(_ y: CGFloat) -> CGFloat {
        guard y < 0 else { return y }
        let reach: CGFloat = 60
        return (y * reach * 0.55) / (reach + 0.55 * -y)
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

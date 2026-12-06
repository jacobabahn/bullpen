// The message box: Send (queued by Claude Code while the agent works) and Send now, what's
// typed kept per agent by the app, and what Claude Code suggests, to use with a tap. A
// glass field on iOS 26; when nothing can be typed, the reason, whole, in its place.
import SwiftUI

struct Composer: View {
    var store: ChatStore
    var off: String?
    var placeholder: String
    @Environment(AppModel.self) private var model
    @FocusState private var focused: Bool
    @ScaledMetric(relativeTo: .body) private var sendSize: CGFloat = 32
    @State private var sent = 0

    private var key: String { DraftStore.box(store.agent) }
    private var works: Bool {
        if case .turn = store.working { return true }
        return false
    }

    var body: some View {
        @Bindable var drafts = model.drafts
        let empty = drafts[key].trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        VStack(alignment: .leading, spacing: 6) {
            if let off {
                Label(off, systemImage: "text.bubble")
                    .font(.footnote)
                    .foregroundStyle(Theme.ink2)
                    .frame(maxWidth: .infinity, minHeight: 44)
                    .multilineTextAlignment(.center)
            } else {
                if let suggestion = store.suggestion, empty {
                    Button {
                        drafts[key] = suggestion
                        focused = true
                    } label: {
                        HStack(spacing: 8) {
                            Text(suggestion).lineLimit(2).foregroundStyle(Theme.ink2)
                            Spacer(minLength: 4)
                            Text("Use")
                                .font(.footnote.weight(.semibold))
                                .foregroundStyle(Theme.accent)
                                .padding(.horizontal, 10)
                                .padding(.vertical, 4)
                                .background(Capsule().fill(Theme.accent.opacity(0.14)))
                        }
                        .padding(.leading, 12)
                        .padding(.trailing, 6)
                        .padding(.vertical, 6)
                        .frame(minHeight: 44)
                        .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(Theme.side))
                        .contentShape(RoundedRectangle(cornerRadius: 14, style: .continuous))
                    }
                    .buttonStyle(.press)
                    .accessibilityLabel("Suggested: \(suggestion)")
                    .accessibilityHint("Puts it in the message box")
                }
                HStack(alignment: .bottom, spacing: 8) {
                    TextField(placeholder, text: $drafts[key], axis: .vertical)
                        .lineLimit(1...6)
                        .focused($focused)
                        .padding(.horizontal, 14)
                        .padding(.vertical, 11)
                        .field()
                        .accessibilityLabel(placeholder)
                    if works {
                        Menu {
                            Button("Queue it", systemImage: "text.append") { send(now: false) }
                            Button("Send now", systemImage: "bolt") { send(now: true) }
                        } label: {
                            sendIcon(enabled: !empty)
                        } primaryAction: {
                            send(now: false)
                        }
                        .disabled(empty)
                        .accessibilityLabel("Queue it")
                        .accessibilityHint("Hold for Send now, which cuts short what it's writing or reading.")
                    } else {
                        Button { send(now: false) } label: { sendIcon(enabled: !empty) }
                            .disabled(empty)
                            .accessibilityLabel("Send")
                    }
                }
                if works {
                    Text("Send queues while it works · hold for Send now")
                        .font(.caption2)
                        .foregroundStyle(Theme.ink3)
                        .padding(.leading, 14)
                }
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .sensoryFeedback(.impact(weight: .light), trigger: sent)
    }

    static func sendColors(enabled: Bool) -> (arrow: Color, disc: Color) {
        enabled ? (Theme.onPrimary, Theme.primary) : (Theme.ink3, Theme.line)
    }

    private func sendIcon(enabled: Bool) -> some View {
        let colors = Self.sendColors(enabled: enabled)
        return Image(systemName: "arrow.up.circle.fill")
            .font(.system(size: sendSize))
            .symbolRenderingMode(.palette)
            .foregroundStyle(colors.arrow, colors.disc)
            .frame(minWidth: 44, minHeight: 44)
            .contentShape(Circle())
    }

    private func send(now: Bool) {
        let text = model.drafts[key]
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        store.send(text, now: now)
        model.drafts[key] = ""
        sent += 1
    }
}

private extension View {
    @ViewBuilder func field() -> some View {
        let shape = RoundedRectangle(cornerRadius: 20, style: .continuous)
        if #available(iOS 26, *) {
            glassEffect(.regular.interactive(), in: shape)
        } else {
            background(shape.fill(Theme.raised)).overlay(shape.strokeBorder(Theme.line2))
        }
    }
}

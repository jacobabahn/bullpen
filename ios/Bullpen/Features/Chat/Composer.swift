// The message box: Send (queued by Claude Code while the agent works) and Send now, what's
// typed kept per agent by the app, and what Claude Code suggests, to use with a tap.
import SwiftUI

struct Composer: View {
    var store: ChatStore
    /// Why nothing can be typed now, or nil.
    var off: String?
    var placeholder: String
    @Environment(AppModel.self) private var model
    @FocusState private var focused: Bool

    private var key: String { DraftStore.box(store.agent) }
    private var works: Bool {
        if case .turn = store.working { return true }
        return false
    }

    var body: some View {
        @Bindable var drafts = model.drafts
        let empty = drafts[key].trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        VStack(alignment: .leading, spacing: 6) {
            if let suggestion = store.suggestion, empty, off == nil {
                Button {
                    drafts[key] = suggestion
                    focused = true
                } label: {
                    HStack(spacing: 6) {
                        Text(suggestion).lineLimit(2).foregroundStyle(Theme.ink3)
                        Spacer(minLength: 4)
                        Text("Use").font(.footnote.weight(.semibold))
                    }
                    .frame(minHeight: 44)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Suggested: \(suggestion)")
                .accessibilityHint("Puts it in the message box")
            }
            HStack(alignment: .bottom, spacing: 8) {
                TextField(off ?? placeholder, text: $drafts[key], axis: .vertical)
                    .lineLimit(1...6)
                    .focused($focused)
                    .disabled(off != nil)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 10)
                    .background(RoundedRectangle(cornerRadius: 18, style: .continuous).fill(Theme.raised))
                    .overlay(RoundedRectangle(cornerRadius: 18, style: .continuous).strokeBorder(Theme.line2))
                    .accessibilityLabel(placeholder)
                if works {
                    Menu {
                        Button("Queue it", systemImage: "text.append") { send(now: false) }
                        Button("Send now", systemImage: "bolt") { send(now: true) }
                    } label: {
                        sendIcon
                    } primaryAction: {
                        send(now: false)
                    }
                    .disabled(empty || off != nil)
                    .accessibilityLabel("Queue it")
                    .accessibilityHint("Hold for Send now, which cuts short what it's writing or reading.")
                } else {
                    Button { send(now: false) } label: { sendIcon }
                        .disabled(empty || off != nil)
                        .accessibilityLabel("Send")
                }
            }
            if works && off == nil {
                Text("Send queues while it works · hold for Send now")
                    .font(.caption2)
                    .foregroundStyle(Theme.ink3)
            }
        }
        .padding(.horizontal, 12)
        .padding(.vertical, 8)
        .background(Theme.page)
    }

    private var sendIcon: some View {
        Image(systemName: "arrow.up.circle.fill")
            .font(.system(size: 32))
            .symbolRenderingMode(.palette)
            .foregroundStyle(Theme.onPrimary, Theme.primary)
            .frame(minWidth: 44, minHeight: 44)
    }

    private func send(now: Bool) {
        let text = model.drafts[key]
        guard !text.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty else { return }
        store.send(text, now: now)
        model.drafts[key] = ""
    }
}

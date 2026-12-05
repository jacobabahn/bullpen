// The cards that ask, at the chat's end: a permission prompt (or a coordinator's own), an
// AskUserQuestion, and a coordinator's question about a task (`bullpen ask`). And what was
// sent from here and isn't in the chat yet, and the working line.
import SwiftUI

struct Card<Content: View>: View {
    var title: String
    var source: String?
    @ViewBuilder var content: () -> Content

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            HStack(spacing: 8) {
                MarkView(kind: .needs)
                Text(title).font(.subheadline.weight(.semibold)).foregroundStyle(Theme.amberInk)
                Spacer()
                if let source { Text(source).font(.caption).foregroundStyle(Theme.ink3) }
            }
            content()
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(Theme.amberFill))
        .overlay(RoundedRectangle(cornerRadius: 14, style: .continuous).strokeBorder(Theme.amberEdge, lineWidth: 1))
        .accessibilityElement(children: .contain)
    }
}

/// An option to press: its key, its label; at least 50 points tall.
struct OptionButton: View {
    var key: String
    var label: String
    var detail: String?
    var chosen: Bool
    var action: () -> Void

    var body: some View {
        Button(action: action) {
            HStack(alignment: .firstTextBaseline, spacing: 10) {
                Text(key)
                    .font(.footnote.monospaced().weight(.semibold))
                    .frame(minWidth: 22)
                    .padding(.vertical, 2)
                    .background(RoundedRectangle(cornerRadius: 5).strokeBorder(Theme.line2))
                VStack(alignment: .leading, spacing: 2) {
                    Text(label).foregroundStyle(Theme.ink)
                    if let detail, !detail.isEmpty { Text(detail).font(.footnote).foregroundStyle(Theme.ink2) }
                }
                Spacer(minLength: 0)
            }
            .multilineTextAlignment(.leading)
            .padding(.horizontal, 12)
            .frame(minHeight: 50)
            .background(RoundedRectangle(cornerRadius: 10).fill(chosen ? Theme.blueFill : Theme.raised))
            .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(chosen ? Theme.accent : Theme.line))
        }
        .buttonStyle(.plain)
        .accessibilityLabel("\(label), key \(key)")
        .accessibilityAddTraits(chosen ? .isSelected : [])
    }
}

struct PromptCard: View {
    var prompt: Prompt
    var agentName: String
    var store: ChatStore

    var body: some View {
        Card(title: "\(agentName) needs your answer", source: "Read from its pane") {
            if let refused = store.refused {
                Text("\(refused). This is the prompt there now.").font(.footnote).foregroundStyle(Theme.redInk)
            }
            if !prompt.question.isEmpty { Text(prompt.question).font(.body.weight(.medium)).foregroundStyle(Theme.ink) }
            if let what = prompt.asked.first {
                Text(what).font(.footnote.weight(.semibold)).foregroundStyle(Theme.ink2)
                if prompt.asked.count > 1 { CodeBox(text: prompt.asked.dropFirst().joined(separator: "\n")) }
            }
            ForEach(prompt.options, id: \.key) { option in
                OptionButton(key: option.key, label: option.label, chosen: store.pressed?.key == option.key) {
                    store.press(option.key, on: prompt)
                }
                .disabled(store.pressed?.id == prompt.id)
            }
            Text(pressedLine).font(.footnote).foregroundStyle(Theme.ink2)
        }
    }

    private var pressedLine: String {
        guard let pressed = store.pressed, pressed.id == prompt.id else {
            return "Its option is pressed in its pane, as the board's i presses it."
        }
        return pressed.sent ? "Pressed \(pressed.key) in its pane: the chat goes on when it does."
            : "Pressing \(pressed.key) in its pane…"
    }
}

/// An AskUserQuestion from the transcript: each question with its options, and the answers
/// once it has them. While it waits, the prompt card under it has the keys that answer it.
struct QuestionCard: View {
    var item: ChatItem
    var store: ChatStore

    var body: some View {
        let answered = item.answers != nil || item.error != nil
        VStack(alignment: .leading, spacing: 10) {
            Label(answered ? "Asked" : "Asks you", systemImage: "questionmark.bubble")
                .font(.subheadline.weight(.semibold))
                .foregroundStyle(answered ? Theme.ink2 : Theme.amberInk)
            if let error = item.error { Text(error).font(.footnote).foregroundStyle(Theme.redInk) }
            ForEach(Array((item.questions ?? []).enumerated()), id: \.offset) { _, q in
                VStack(alignment: .leading, spacing: 6) {
                    if let header = q.header, !header.isEmpty {
                        Text(header.uppercased()).font(.caption2.weight(.semibold)).foregroundStyle(Theme.ink3)
                    }
                    Text(q.question).font(.body.weight(.medium)).foregroundStyle(Theme.ink)
                    let chosen = item.answers?[q.question]
                    ForEach(Array(q.options.enumerated()), id: \.offset) { i, o in
                        HStack(alignment: .firstTextBaseline, spacing: 8) {
                            Text("\(i + 1).").font(.footnote.monospacedDigit()).foregroundStyle(Theme.ink3)
                            VStack(alignment: .leading, spacing: 1) {
                                Text(o.label).foregroundStyle(chosen == o.label ? Theme.accent : Theme.ink)
                                    .fontWeight(chosen == o.label ? .semibold : .regular)
                                if let d = o.description, !d.isEmpty {
                                    Text(d).font(.footnote).foregroundStyle(Theme.ink2)
                                }
                            }
                        }
                    }
                    if let chosen, !q.options.contains(where: { $0.label == chosen }) {
                        Text("Answered: \(chosen)").font(.footnote).foregroundStyle(Theme.accent)
                    }
                }
            }
        }
        .padding(14)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(answered ? Theme.side : Theme.amberFill))
        .accessibilityElement(children: .combine)
    }
}

/// A coordinator's question about the task, answered on a line of its own with `reply`.
struct AskCard: View {
    var question: String
    var store: ChatStore
    @Environment(AppModel.self) private var model
    @FocusState private var focused: Bool

    var body: some View {
        @Bindable var drafts = model.drafts
        let key = DraftStore.reply(store.agent)
        Card(title: "The coordinator asks you", source: nil) {
            Text(question).foregroundStyle(Theme.ink).textSelection(.enabled)
            if let reply = store.reply {
                HStack(alignment: .firstTextBaseline) {
                    Text(reply.text).foregroundStyle(Theme.ink2)
                    Spacer()
                    Text(words(reply.state)).font(.caption).foregroundStyle(isBad(reply.state) ? Theme.redInk : Theme.ink3)
                }
                if isBad(reply.state) {
                    HStack {
                        Button("Retry") { store.sendReply(reply.text) }
                        Button("Edit") {
                            drafts[key] = reply.text
                            store.clearReply()
                        }
                    }
                    .buttonStyle(.bordered)
                }
            }
            HStack(spacing: 8) {
                TextField("Your answer, for the coordinator", text: $drafts[key], axis: .vertical)
                    .textFieldStyle(.roundedBorder)
                    .focused($focused)
                    .submitLabel(.send)
                    .onSubmit(send)
                Button("Send", action: send)
                    .buttonStyle(.borderedProminent)
                    .disabled(drafts[key].trimmingCharacters(in: .whitespacesAndNewlines).isEmpty)
            }
        }
    }

    private func send() {
        let key = DraftStore.reply(store.agent)
        store.sendReply(model.drafts[key])
        model.drafts[key] = ""
    }

    private func words(_ state: Send.State) -> String {
        switch state {
        case .waiting, .sending: "Sending…"
        case .sent(let said): said
        case .failed(let why), .unknown(let why): why
        }
    }

    private func isBad(_ state: Send.State) -> Bool {
        switch state {
        case .failed, .unknown: true
        default: false
        }
    }
}

/// A message sent from here, before its item comes: "On its way…", what the command said,
/// or why it wasn't sent, with Retry and Edit.
struct SendBubble: View {
    var send: Send
    var store: ChatStore
    var edit: (String) -> Void

    var body: some View {
        HStack {
            Spacer(minLength: 40)
            VStack(alignment: .trailing, spacing: 6) {
                Text(send.text)
                    .foregroundStyle(Theme.ink)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 8)
                    .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(Theme.me))
                    .opacity(send.isOpen ? 0.6 : 1)
                    .overlay(
                        RoundedRectangle(cornerRadius: 14, style: .continuous)
                            .strokeBorder(send.needsHand ? Theme.red : .clear, lineWidth: 1.5))
                Text(status).font(.caption).foregroundStyle(send.needsHand ? Theme.redInk : Theme.ink3)
                    .multilineTextAlignment(.trailing)
                if send.needsHand {
                    HStack(spacing: 8) {
                        Button("Retry") { store.retry(send.id) }
                        Button("Edit") { if let text = store.edit(send.id) { edit(text) } }
                    }
                    .buttonStyle(.bordered)
                    .font(.caption)
                }
            }
        }
        .accessibilityElement(children: .contain)
    }

    private var status: String {
        switch send.state {
        case .waiting: "Waiting for the one before"
        case .sending: send.now ? "Sending now…" : "On its way…"
        case .sent(let said): Words.capitalized(said)
        case .failed(let why): why
        case .unknown(let why): "Not known whether it was sent: \(why) Look in its pane first, as Retry sends it again."
        }
    }
}

/// While its agent works: "Working", how long the turn has run, and what it does.
struct WorkingLine: View {
    var store: ChatStore
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        if case .turn = store.working {
            TimelineView(.periodic(from: .now, by: 1)) { context in
                if case .turn(let ms, let doing, let tool) = store.workingNow(context.date) {
                    HStack(spacing: 8) {
                        MarkView(kind: .working, size: 14)
                        Text(line(ms: ms, doing: doing, tool: tool)).lineLimit(1)
                    }
                    .font(.footnote)
                    .foregroundStyle(Theme.ink2)
                }
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel("Working")
        }
    }

    private func line(ms: Double, doing: String?, tool: String?) -> String {
        var parts = ["Working", Words.span(ms: ms)]
        switch doing {
        case "thinking": parts.append("Thinking")
        case "compacting": parts.append("Compacting the conversation")
        default: if let tool, !tool.isEmpty { parts.append(tool) }
        }
        return parts.joined(separator: " · ")
    }
}

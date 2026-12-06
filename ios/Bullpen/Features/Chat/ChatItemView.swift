// One item of a chat, by its kind (core/src/chat/items.rs): the brief as a pill, your
// messages and the coordinator's and the chief's as bubbles, news lines, what the agent
// said, a run of tool calls as one line, an AskUserQuestion, dividers, errors and what's
// queued.
import SwiftUI

struct ChatItemView: View {
    var item: ChatItem
    var store: ChatStore
    @Environment(AppModel.self) private var model

    var body: some View {
        switch item.kind {
        case .brief: BriefPill(item: item)
        case .you: Bubble(item: item, who: "You", fill: Theme.me, mine: true)
        case .coordinator: Bubble(item: item, who: "Coordinator", fill: Theme.coord, mine: false)
        case .chief: Bubble(item: item, who: "Chief", fill: Theme.coord, mine: false)
        case .news: NewsLine(item: item)
        case .said:
            if let html = item.html {
                SaidView(html: html)
            } else {
                Text(item.text ?? "").foregroundStyle(Theme.ink).textSelection(.enabled)
            }
        case .tools: ToolsLine(item: item)
        case .question: QuestionCard(item: item, store: store)
        case .worked, .compacted, .interrupted: Divided(text: item.text ?? "")
        case .error:
            Label(item.text ?? "Error", systemImage: "exclamationmark.octagon")
                .font(.callout)
                .foregroundStyle(Theme.redInk)
                .padding(10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 10).fill(Theme.redWash))
        case .queued: QueuedBubble(item: item, store: store)
        case .unknown: EmptyView()
        }
    }
}

struct BriefPill: View {
    var item: ChatItem
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var open = false

    var body: some View {
        Button {
            withAnimation(reduceMotion ? nil : .spring(duration: 0.25, bounce: 0)) { open.toggle() }
        } label: {
            VStack(alignment: .leading, spacing: 6) {
                Label(item.file.map { "Brief · \(($0 as NSString).lastPathComponent)" } ?? "Brief", systemImage: "doc.text")
                    .font(.footnote.weight(.semibold))
                    .foregroundStyle(Theme.ink2)
                if open {
                    Text(item.text ?? "").font(.footnote).foregroundStyle(Theme.ink).multilineTextAlignment(.leading)
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            .background(Capsule(style: .continuous).fill(Theme.side).opacity(open ? 0 : 1))
            .background(RoundedRectangle(cornerRadius: 12).fill(Theme.side).opacity(open ? 1 : 0))
        }
        .buttonStyle(.press)
        .accessibilityHint(open ? "Hides the brief" : "Shows the brief")
    }
}

struct MessageText: View {
    var item: ChatItem
    @State private var unfolded: Set<Int> = []

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let parts = item.parts, !parts.isEmpty {
                ForEach(Array(parts.enumerated()), id: \.offset) { i, part in
                    if let pasted = part.pasted {
                        Button {
                            if unfolded.contains(i) { unfolded.remove(i) } else { unfolded.insert(i) }
                        } label: {
                            if unfolded.contains(i) {
                                Text(pasted).font(.callout.monospaced()).multilineTextAlignment(.leading)
                            } else {
                                Label("Pasted text · \(Words.count(part.lines ?? 1, "line"))", systemImage: "doc.on.clipboard")
                                    .font(.footnote)
                            }
                        }
                        .buttonStyle(.press)
                    } else {
                        Text(part.text ?? "")
                    }
                }
            } else {
                Text(item.text ?? "")
            }
        }
        .foregroundStyle(Theme.ink)
        .textSelection(.enabled)
    }
}

struct Bubble: View {
    var item: ChatItem
    var who: String
    var fill: Color
    var mine: Bool

    var body: some View {
        HStack {
            if mine { Spacer(minLength: 40) }
            VStack(alignment: .leading, spacing: 4) {
                if !mine { Text(who).font(.caption.weight(.semibold)).foregroundStyle(Theme.ink2) }
                MessageText(item: item)
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 8)
            .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(fill))
            if !mine { Spacer(minLength: 40) }
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("\(who): \(item.plainText)")
    }
}

struct NewsLine: View {
    var item: ChatItem

    var body: some View {
        let runs = SaidHTML.codeSpans(item.text ?? "")
        HStack(alignment: .firstTextBaseline, spacing: 8) {
            Image(systemName: "newspaper").foregroundStyle(Theme.ink3)
            Text(SaidView.attributed(runs, font: .callout))
                .font(.callout)
                .foregroundStyle(Theme.ink2)
                .textSelection(.enabled)
        }
        .padding(.vertical, 2)
        .accessibilityElement(children: .combine)
        .accessibilityLabel("bullpen: \(runs.map(\.text).joined())")
    }
}

struct Divided: View {
    var text: String

    var body: some View {
        HStack(spacing: 10) {
            Rectangle().fill(Theme.line).frame(minWidth: 12, maxHeight: 1)
            Text(text).font(.caption).foregroundStyle(Theme.ink3).multilineTextAlignment(.center).layoutPriority(1)
            Rectangle().fill(Theme.line).frame(minWidth: 12, maxHeight: 1)
        }
        .padding(.vertical, 4)
        .accessibilityElement(children: .combine)
    }
}

struct ToolsLine: View {
    var item: ChatItem
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var open = false

    private var failed: Bool { item.calls?.contains { $0.state == "failed" } ?? false }

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Button {
                withAnimation(reduceMotion ? nil : .spring(duration: 0.25, bounce: 0)) { open.toggle() }
            } label: {
                HStack(alignment: .firstTextBaseline, spacing: 6) {
                    Image(systemName: "chevron.right")
                        .font(.caption2.weight(.semibold))
                        .rotationEffect(.degrees(open ? 90 : 0))
                    if let doing = item.doing, !doing.isEmpty {
                        MarkView(kind: .working, size: 12)
                        Text(doing).lineLimit(1)
                    } else {
                        Text(item.summary ?? "Tools").lineLimit(2)
                    }
                    if failed { Image(systemName: "xmark.circle.fill").foregroundStyle(Theme.red) }
                    if let ms = item.ms, item.doing == nil { Text(Words.span(ms: ms)).foregroundStyle(Theme.ink3) }
                }
                .font(.footnote)
                .foregroundStyle(Theme.ink2)
                .frame(maxWidth: .infinity, minHeight: 36, alignment: .leading)
                .contentShape(Rectangle())
            }
            .buttonStyle(.press)
            .accessibilityLabel(item.doing ?? item.summary ?? "Tools")
            .accessibilityHint(open ? "Hides its calls" : "Shows its calls")
            if open {
                VStack(alignment: .leading, spacing: 6) {
                    ForEach(item.calls ?? []) { call in
                        VStack(alignment: .leading, spacing: 2) {
                            HStack(alignment: .firstTextBaseline, spacing: 6) {
                                Image(systemName: call.state == "failed" ? "xmark" : call.state == "running" ? "ellipsis" : "checkmark")
                                    .foregroundStyle(call.state == "failed" ? Theme.red : Theme.ink3)
                                Text(call.name).font(.footnote.weight(.semibold))
                                Text(call.what).font(.footnote.monospaced()).lineLimit(3)
                            }
                            if let error = call.error { CodeBox(text: error).foregroundStyle(Theme.redInk) }
                            if let tail = call.tail { CodeBox(text: tail) }
                        }
                    }
                }
                .foregroundStyle(Theme.ink2)
                .padding(.leading, 18)
            }
        }
    }
}

struct QueuedBubble: View {
    var item: ChatItem
    var store: ChatStore

    var body: some View {
        HStack {
            Spacer(minLength: 40)
            VStack(alignment: .trailing, spacing: 6) {
                MessageText(item: item)
                    .padding(.horizontal, 12)
                    .padding(.vertical, 8)
                    .background(
                        RoundedRectangle(cornerRadius: 14, style: .continuous)
                            .strokeBorder(Theme.line2, style: StrokeStyle(lineWidth: 1, dash: [4, 3])))
                if item.gone {
                    Text("Taken in").font(.caption).foregroundStyle(Theme.ink3)
                } else {
                    HStack(spacing: 8) {
                        Text("Queued").font(.caption).foregroundStyle(Theme.ink3)
                        Button(store.queued.count > 1 ? "Send all \(store.queued.count) now" : "Send now") {
                            store.sendNow(item)
                        }
                        .font(.caption.weight(.semibold))
                        .buttonStyle(.bordered)
                        .accessibilityHint("Cuts short what it's writing or reading; a command goes on in the background.")
                    }
                }
            }
        }
    }
}

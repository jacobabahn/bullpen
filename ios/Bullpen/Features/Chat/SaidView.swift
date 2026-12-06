// What the agent said, drawn from the server's HTML: paragraphs, lists, code and tables,
// with emphasis, inline code and links to web pages.
import SwiftUI

struct SaidView: View {
    var blocks: [SaidBlock]

    init(html: String) { blocks = SaidHTML.cached(html) }

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach(Array(blocks.enumerated()), id: \.offset) { _, block in
                view(block)
            }
        }
        .textSelection(.enabled)
    }

    @ViewBuilder private func view(_ block: SaidBlock) -> some View {
        switch block {
        case .paragraph(let runs):
            Text(Self.attributed(runs)).font(.body).foregroundStyle(Theme.ink)
                .fixedSize(horizontal: false, vertical: true)
        case .item(let marker, let depth, let runs):
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                Text(marker).font(.body.monospacedDigit()).foregroundStyle(Theme.ink2)
                Text(Self.attributed(runs)).font(.body).foregroundStyle(Theme.ink)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(.leading, CGFloat(depth) * 18)
        case .code(let code):
            CodeBox(text: code)
        case .table(let head, let rows):
            ScrollView(.horizontal) {
                Grid(alignment: .leading, horizontalSpacing: 14, verticalSpacing: 6) {
                    if !head.isEmpty {
                        GridRow { ForEach(Array(head.enumerated()), id: \.offset) { Text(Self.attributed($0.element)).bold() } }
                        Divider()
                    }
                    ForEach(Array(rows.enumerated()), id: \.offset) { _, row in
                        GridRow { ForEach(Array(row.enumerated()), id: \.offset) { Text(Self.attributed($0.element)) } }
                    }
                }
                .font(.callout)
                .foregroundStyle(Theme.ink)
                .padding(10)
            }
            .background(RoundedRectangle(cornerRadius: 8).strokeBorder(Theme.line))
        }
    }

    static func attributed(_ runs: [Run], font: Font = .body) -> AttributedString {
        var out = AttributedString()
        for run in runs {
            var piece = AttributedString(run.text)
            if run.code {
                piece.font = font.monospaced()
                piece.backgroundColor = Theme.codeBg
            } else if run.bold && run.italic {
                piece.font = font.bold().italic()
            } else if run.bold {
                piece.font = font.bold()
            } else if run.italic {
                piece.font = font.italic()
            }
            if run.bold && run.code { piece.font = font.monospaced().bold() }
            if let link = run.link, let url = URL(string: link) {
                piece.link = url
                piece.foregroundColor = Theme.accent
            }
            out += piece
        }
        return out
    }
}

struct CodeBox: View {
    var text: String

    var body: some View {
        ScrollView(.horizontal) {
            Text(text)
                .font(.callout.monospaced())
                .foregroundStyle(Theme.codeFg)
                .fixedSize(horizontal: true, vertical: true)
                .padding(10)
        }
        .background(RoundedRectangle(cornerRadius: 8).fill(Theme.codeBg))
    }
}

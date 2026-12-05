// A row of the fleet, as the sidebar's: its mark, repository and ID, title, age and words,
// on the amber, red or green wash when it needs you, stopped, or is ready. A working row's
// words change as it works, so they keep two lines' height and the rows under them stay put.
// A long repository name gives way at its end, so its ID and the age stay whole; at the
// accessibility text sizes the repository, the ID and the age each have a line.
import SwiftUI

struct FleetRowView: View {
    var row: FleetRow
    var showRepo = true
    @Environment(AppModel.self) private var model
    @ScaledMetric(relativeTo: .body) private var markSize: CGFloat = 16
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        TimelineView(.periodic(from: .now, by: 30)) { context in
            HStack(alignment: .top, spacing: 10) {
                mark.padding(.top, 1)
                VStack(alignment: .leading, spacing: 3) {
                    heading(context.date)
                    Text(row.title)
                        .font(.body)
                        .foregroundStyle(Theme.ink)
                        .lineLimit(2)
                    if !row.line.isEmpty {
                        Text(row.line)
                            .font(.footnote)
                            .foregroundStyle(row.wash == .red ? Theme.redInk : Theme.ink2)
                            .lineLimit(row.mark.spins ? 2 : 3, reservesSpace: row.mark.spins)
                    }
                }
            }
            .padding(.vertical, 4)
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(label(context.date))
        }
    }

    @ViewBuilder private func heading(_ now: Date) -> some View {
        if typeSize.isAccessibilitySize {
            VStack(alignment: .leading, spacing: 2) {
                if showRepo { Text(row.repo).truncationMode(.tail) }
                Text(row.id).minimumScaleFactor(0.6)
                age(now)
            }
            .font(.caption.monospaced())
            .foregroundStyle(Theme.ink2)
            .lineLimit(1)
        } else {
            HStack(alignment: .firstTextBaseline, spacing: 6) {
                HStack(spacing: 0) {
                    if showRepo { Text(row.repo).truncationMode(.tail); Text(" · ").layoutPriority(1) }
                    Text(row.id).layoutPriority(1)
                }
                .font(.caption.monospaced())
                .foregroundStyle(Theme.ink2)
                .lineLimit(1)
                Spacer(minLength: 4)
                age(now).lineLimit(1).fixedSize()
            }
        }
    }

    private var mark: some View {
        MarkView(kind: model.isRunning(row.agent) != nil ? .working : row.mark, size: markSize)
    }

    @ViewBuilder private func age(_ now: Date) -> some View {
        let text = Words.ago(row.since, now: now)
        if row.overdue(now: now) {
            Text(text)
                .font(.caption2.weight(.semibold).monospacedDigit())
                .padding(.horizontal, 6)
                .padding(.vertical, 1)
                .background(Capsule().fill(Theme.amber))
                .foregroundStyle(Theme.onGo)
        } else {
            Text(text).font(.caption.monospacedDigit()).foregroundStyle(Theme.ink3)
        }
    }

    private func label(_ now: Date) -> String {
        var parts = [row.repo, row.id, row.title, row.mark.words]
        if !row.line.isEmpty { parts.append(row.line) }
        let age = Words.ago(row.since, now: now)
        if !age.isEmpty { parts.append(age == "now" ? "just now" : "\(age) ago") }
        return parts.joined(separator: ", ")
    }
}

// The board's marks, drawn as `web/src/page/base.js` draws them: a task's by its status, a
// coordinator's (and the chief's) by its word. Working and in review spin, once in 1.6 s
// as the page's do, unless motion is reduced.
import SwiftUI

enum MarkKind: String, Sendable {
    case needs, stopped, triage, ready, finished, review, working, todo, done, dropped
    case coordWorking, coordIdle, coordBlocked, coordUnknown, coordGone

    static func task(_ status: String) -> MarkKind { MarkKind(rawValue: status) ?? .done }

    static func coordinator(_ word: String) -> MarkKind {
        switch word {
        case "working": .coordWorking
        case "idle", "done": .coordIdle
        case "blocked": .coordBlocked
        case "gone": .coordGone
        default: .coordUnknown
        }
    }

    var spins: Bool { self == .working || self == .review || self == .coordWorking }
}

struct MarkView: View {
    var kind: MarkKind
    var size: CGFloat = 16
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        ZStack {
            shape
            if kind.spins { arc }
        }
        .frame(width: size, height: size)
        .accessibilityHidden(true)
    }

    private var unit: CGFloat { size / 16 }

    @ViewBuilder private var shape: some View {
        switch kind {
        case .needs, .coordBlocked:
            Circle().fill(Theme.amber).frame(width: 10 * unit, height: 10 * unit)
        case .stopped:
            RoundedRectangle(cornerRadius: 2.5 * unit).fill(Theme.red).frame(width: 10 * unit, height: 10 * unit)
        case .triage:
            ZStack {
                Circle().stroke(Theme.ink2, lineWidth: 1.5 * unit).frame(width: 10.4 * unit, height: 10.4 * unit)
                Circle().stroke(Theme.ink2, lineWidth: 1.5 * unit).frame(width: 4.4 * unit, height: 4.4 * unit)
            }
        case .ready:
            Path { p in
                p.move(to: CGPoint(x: 3.5, y: 8.4))
                p.addLine(to: CGPoint(x: 6.5, y: 11.4))
                p.addLine(to: CGPoint(x: 12.5, y: 4.8))
            }
            .applying(CGAffineTransform(scaleX: unit, y: unit))
            .stroke(Theme.green, style: StrokeStyle(lineWidth: 2.2 * unit, lineCap: .round, lineJoin: .round))
        case .finished:
            Path { p in
                p.move(to: CGPoint(x: 8, y: 2.5))
                p.addLine(to: CGPoint(x: 13.5, y: 8))
                p.addLine(to: CGPoint(x: 8, y: 13.5))
                p.addLine(to: CGPoint(x: 2.5, y: 8))
                p.closeSubpath()
            }
            .applying(CGAffineTransform(scaleX: unit, y: unit))
            .fill(Theme.green)
        case .review:
            Circle().stroke(Theme.blueFill, lineWidth: 2 * unit).frame(width: 10 * unit, height: 10 * unit)
        case .working, .coordWorking:
            Circle().stroke(Theme.track, lineWidth: 2 * unit).frame(width: 10 * unit, height: 10 * unit)
        case .todo, .coordUnknown:
            Circle().stroke(Theme.ink3, style: StrokeStyle(lineWidth: 1.6 * unit, dash: [1.6 * unit, 2.3 * unit]))
                .frame(width: 10 * unit, height: 10 * unit)
        case .done:
            Circle().fill(Theme.ink3).frame(width: 4.4 * unit, height: 4.4 * unit)
        case .dropped:
            Capsule().fill(Theme.ink3).frame(width: 8.8 * unit, height: 1.8 * unit)
        case .coordIdle:
            Circle().stroke(Theme.ink3, lineWidth: 1.6 * unit).frame(width: 10 * unit, height: 10 * unit)
        case .coordGone:
            Path { p in
                p.move(to: CGPoint(x: 4.5, y: 4.5))
                p.addLine(to: CGPoint(x: 11.5, y: 11.5))
                p.move(to: CGPoint(x: 11.5, y: 4.5))
                p.addLine(to: CGPoint(x: 4.5, y: 11.5))
            }
            .applying(CGAffineTransform(scaleX: unit, y: unit))
            .stroke(Theme.amber, style: StrokeStyle(lineWidth: 2 * unit, lineCap: .round))
        }
    }

    private var arc: some View {
        TimelineView(.animation(paused: reduceMotion)) { context in
            Circle()
                .trim(from: 0, to: 0.25)
                .stroke(kind == .review ? Theme.blue : Theme.ink2, style: StrokeStyle(lineWidth: 2 * unit, lineCap: .round))
                .frame(width: 10 * unit, height: 10 * unit)
                .rotationEffect(.degrees(reduceMotion ? 0 : Self.turn(at: context.date)))
        }
    }

    static func turn(at date: Date) -> Double {
        date.timeIntervalSinceReferenceDate.truncatingRemainder(dividingBy: 1.6) / 1.6 * 360 - 90
    }
}

extension MarkKind {
    var words: String {
        switch self {
        case .needs: "Needs you"
        case .stopped: "Stopped"
        case .triage: "Coordinator on it"
        case .ready: "Ready to accept"
        case .finished: "Finished"
        case .review: "In review"
        case .working: "Working"
        case .todo: "Queued"
        case .done: "Done"
        case .dropped: "Dropped"
        case .coordWorking: "Working"
        case .coordIdle: "Idle"
        case .coordBlocked: "Blocked at a prompt"
        case .coordGone: "Gone"
        case .coordUnknown: "Not known"
        }
    }
}

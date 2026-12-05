// Bullpen's colours, light and dark, as `web/src/page/themes.css`'s Bullpen blocks have
// them: amber needs you, red stopped or risky, green ready, blue in review. Dark goes up
// in steps, as the page's does: the chat on `page`, the fleet's column on `side`, rows on
// `raised`. `track`, a working mark's ring, is lifted in dark to be seen on all three.
import SwiftUI
import UIKit

enum Theme {
    static let page = pair(0xfbfcfa, 0x161a18)
    static let side = pair(0xf0f2ee, 0x1d221f)
    static let raised = pair(0xffffff, 0x232925)
    static let ink = pair(0x1b211e, 0xe5eae6)
    static let ink2 = pair(0x56615b, 0xa3ada7)
    static let ink3 = pair(0x8b958f, 0x6f7a74)
    static let line = pair(0xdfe3dd, 0x2d3430)
    static let line2 = pair(0xcfd5cd, 0x3a423d)
    static let track = pair(0xcfd5cd, 0x48524c)
    static let me = pair(0xe3e9e4, 0x2b332e)
    static let coord = pair(0xe4ebf5, 0x232c38)
    static let codeBg = pair(0xf4f5f2, 0x121513)
    static let codeFg = pair(0x26302b, 0xd8ded9)
    static let amber = pair(0xb06f00, 0xeaa83a)
    static let amberFill = pair(0xfff3dc, 0x3a2d14)
    static let amberWash = pair(0xfbeed3, 0x2e2614)
    static let amberEdge = pair(0xe2a83c, 0xc98a22)
    static let amberInk = pair(0x8a5600, 0xeaa83a)
    static let red = pair(0xb4321f, 0xec7a66)
    static let redFill = pair(0xfde8e3, 0x3a201b)
    static let redWash = pair(0xf8e6e1, 0x2d1e1a)
    static let redInk = pair(0xb4321f, 0xf49a88)
    static let green = pair(0x2c7a4b, 0x62c08a)
    static let greenFill = pair(0xe2f2e7, 0x1c3326)
    static let greenInk = pair(0x20693f, 0x62c08a)
    static let blue = pair(0x2f62a8, 0x7aa7e8)
    static let blueFill = pair(0xe3ecf8, 0x1e2a3d)
    static let accent = pair(0x2f62a8, 0x7aa7e8)
    static let primary = pair(0x1b211e, 0xe5eae6)
    static let onPrimary = pair(0xfbfcfa, 0x161a18)
    static let onGo = pair(0xffffff, 0x0f1a13)

    static func pair(_ light: UInt32, _ dark: UInt32) -> Color {
        Color(UIColor { $0.userInterfaceStyle == .dark ? uiColor(dark) : uiColor(light) })
    }

    static func uiColor(_ rgb: UInt32) -> UIColor {
        UIColor(
            red: CGFloat((rgb >> 16) & 0xff) / 255, green: CGFloat((rgb >> 8) & 0xff) / 255,
            blue: CGFloat(rgb & 0xff) / 255, alpha: 1)
    }
}

enum Wash: Sendable, Equatable {
    case none, amber, red, green

    var fill: Color {
        switch self {
        case .none: .clear
        case .amber: Theme.amberWash
        case .red: Theme.redWash
        case .green: Theme.greenFill
        }
    }

    var edge: Color {
        switch self {
        case .none: .clear
        case .amber: Theme.amberEdge
        case .red: Theme.red
        case .green: Theme.green
        }
    }
}

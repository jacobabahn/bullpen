// Press feedback for the app's own buttons (the plain ones): on touch down they sink to
// 97% and dim a little, at once, and come back in 120 ms; with Reduce Motion they only dim.
import SwiftUI

struct PressStyle: ButtonStyle {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.isEnabled) private var enabled

    func makeBody(configuration: Configuration) -> some View {
        let down = configuration.isPressed && enabled
        configuration.label
            .scaleEffect(down && !reduceMotion ? 0.97 : 1)
            .opacity(down ? 0.75 : 1)
            .animation(down ? nil : .easeOut(duration: 0.12), value: down)
    }
}

extension ButtonStyle where Self == PressStyle {
    static var press: PressStyle { PressStyle() }
}

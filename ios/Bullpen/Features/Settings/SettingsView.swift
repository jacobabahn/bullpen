// The server's address, and a check that it answers as bullpen web from this phone: on
// the tailnet, let in, and with a fleet.
import SwiftUI

struct SettingsView: View {
    @Environment(AppModel.self) private var model
    @Environment(\.dismiss) private var dismiss
    @State private var typed = ""
    @State private var check: Check = .none

    enum Check: Equatable {
        case none
        case checking
        case ok(Int)
        case failed(String)
    }

    var body: some View {
        Form {
            Section {
                TextField("https://box.tail1234.ts.net:8445", text: $typed)
                    .keyboardType(.URL)
                    .textContentType(.URL)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .onSubmit(save)
                Button("Check the connection", action: runCheck)
                    .disabled(ServerAddress.parse(typed) == nil || check == .checking)
                checkLine
            } header: {
                Text("bullpen web")
            } footer: {
                Text("The page's address on your tailnet, with its port: what tailscale serve prints when bullpen web starts. Tailscale lets in your own login, so there's no sign-in.")
            }
            Section {
                Button("Save", action: save)
                    .disabled(ServerAddress.parse(typed) == nil || ServerAddress.parse(typed) == model.api.server)
                Button("Use the default") {
                    typed = ServerAddress.fallback.absoluteString
                    save()
                }
            }
            Section("Now") {
                LabeledContent("Server", value: model.api.server.absoluteString)
                LabeledContent("Stream", value: streamWords)
            }
        }
        .navigationTitle("Settings")
        .onAppear { typed = model.api.server.absoluteString }
    }

    @ViewBuilder private var checkLine: some View {
        switch check {
        case .none: EmptyView()
        case .checking:
            HStack {
                ProgressView()
                Text("Checking…")
            }
        case .ok(let n): Label("It answers: \(n) \(n == 1 ? "repository" : "repositories").", systemImage: "checkmark.circle")
            .foregroundStyle(Theme.greenInk)
        case .failed(let why): Label(why, systemImage: "xmark.octagon").foregroundStyle(Theme.redInk)
        }
    }

    private var streamWords: String {
        switch model.connection {
        case .live: "Live"
        case .connecting: "Connecting…"
        case .down(let error): error?.words ?? "Reconnecting…"
        }
    }

    private func runCheck() {
        guard let url = ServerAddress.parse(typed) else { return }
        check = .checking
        Task {
            let probe = APIClient(server: url)
            do {
                check = .ok(try await probe.check())
            } catch {
                check = .failed((error as? APIError)?.words ?? error.localizedDescription)
            }
        }
    }

    private func save() {
        guard let url = ServerAddress.parse(typed) else { return }
        typed = url.absoluteString
        if url != model.api.server { model.setServer(url) }
        runCheck()
    }
}

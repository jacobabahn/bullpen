# bullpen desktop

A read-only native window on `bullpen web`, built with [Rune](https://github.com/anomalyco/rune):
a prototype, to judge Rune. What it does and how it works: [docs/desktop.md](../docs/desktop.md).

## On a Mac

1. Install Rust with [rustup](https://rustup.rs) (`curl https://sh.rustup.rs -sSf | sh`) and
   Xcode's command line tools (`xcode-select --install`: Rune's dependencies compile a little
   C and assembly). `rust-toolchain.toml` here makes rustup fetch Rune's toolchain, 1.99.1, the
   first time.
2. Build and run it, from this folder:

   ```sh
   cargo run --release
   ```

   The first build fetches and builds Rune: about two minutes on a fast machine. The program is
   `target/release/bullpen-desktop`.
3. It reads `https://m7.tail745af4.ts.net:8445`, the tailnet name and port `bullpen web` is
   served at. For another, `cargo run --release -- --server https://box.tail1234.ts.net:8444`,
   or set `BULLPEN_DESKTOP_SERVER`. The Mac must be on the tailnet, logged in as a login that
   `web_users` lets in ([Who can use it](../docs/web.md#who-can-use-it)).

Light or dark follows the system. Nothing in it can change anything: it only reads.

## On Linux

The same, with `../bin/bullpen-cargo` in place of `cargo` on this repository's server. Rune
links `libxkbcommon` (`apt-get install libxkbcommon-dev libwayland-dev`); without the -dev
package `build.rs` links the runtime library.

## Checking it

```sh
../bin/bullpen-cargo test                 # the parts that aren't drawn
../bin/bullpen-cargo build && python3 tests/check.py   # headless, against a stand-in server
```

## What hasn't been tried

It was built and checked on Linux, headless. It has never been run on a Mac, nor in a real
window, nor against the real server: its code type-checks for `aarch64-apple-darwin`
(`cargo check --target aarch64-apple-darwin`, with Rune's Metal backend and the rest of its
macOS code), but it hasn't been linked or run there. Its first run on a Mac is the first run
on a Mac.

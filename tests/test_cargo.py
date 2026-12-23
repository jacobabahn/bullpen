"""Finding the cargo that builds the Rust (bin/bullpen-cargo), wherever it's started:
a mise shim with no version, rustup's proxy with no default toolchain, a job whose HOME
or RUSTUP_HOME points elsewhere, and none at all."""

import os
import shutil
import subprocess
import tempfile
import textwrap
import unittest
from pathlib import Path

from support import setUpModule, tearDownModule, ROOT  # a temp folder for each module

CARGO = textwrap.dedent("""\
    #!/usr/bin/env python3
    import os, sys
    if os.path.exists(os.path.join(os.environ["FAKE_DIR"], "cargo_mise")) and "/.cargo/" not in sys.argv[0]:
        sys.exit("mise ERROR No version is set for shim: cargo")
    print("cargo 1.0.0 (fake)" if sys.argv[1:] == ["--version"] else "built")
""")

# rustup's proxy: the toolchain from RUSTUP_TOOLCHAIN, else the default in RUSTUP_HOME
# (by default $HOME/.rustup), which must be installed; then the fake cargo.
PROXY = textwrap.dedent("""\
    #!/usr/bin/env python3
    import os, sys
    from pathlib import Path
    with open(Path(os.environ["FAKE_DIR"]) / "version.log", "a") as f:
        if sys.argv[1:] == ["--version"]:
            f.write(sys.argv[0] + "\\n")
    home = Path(os.environ.get("RUSTUP_HOME") or Path(os.environ["HOME"]) / ".rustup")
    tc = os.environ.get("RUSTUP_TOOLCHAIN")
    settings = home / "settings.toml"
    for line in settings.read_text().splitlines() if settings.exists() and not tc else []:
        if line.startswith("default_toolchain"):
            tc = line.split("=", 1)[1].strip().strip('"')
    if not tc:
        sys.exit("error: rustup could not choose a version of cargo to run, because one wasn't specified "
                 "explicitly, and no default is configured.")
    if not (home / "toolchains" / tc).is_dir():
        sys.exit(f"error: toolchain '{tc}' is not installed")
    os.execv("{real}", ["{real}", *sys.argv[1:]])
""")


class CargoTest(unittest.TestCase):
    """A checkout with bin/bullpen-cargo, a fake cargo on PATH, and HOME (the account's home
    too) in the test's folder."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp)
        self.home, self.fake = self.tmp / "bullpen", self.tmp / "fake"
        for d in (self.home / "bin", self.fake, self.tmp / "home"):
            d.mkdir(parents=True)
        for f in ("bin/bullpen-cargo", "install.sh"):
            shutil.copy2(ROOT / f, self.home / f)
        self.program(self.fake / "cargo", CARGO)
        self.env = {k: v for k, v in os.environ.items() if k not in ("RUSTUP_HOME", "CARGO_HOME", "RUSTUP_TOOLCHAIN")}
        self.env.update(HOME=str(self.tmp / "home"), PATH=f"{self.fake}:{self.env['PATH']}", FAKE_DIR=str(self.fake),
                        BULLPEN_ACCOUNT_HOME=str(self.tmp / "home"), BULLPEN_MISE=str(self.fake / "no-mise"))

    def program(self, where, text):
        where.parent.mkdir(parents=True, exist_ok=True)
        where.write_text(text)
        where.chmod(0o755)

    def cargo(self, *args, code=0):
        p = subprocess.run([str(self.home / "bin" / "bullpen-cargo"), *(args or ["build"])], cwd=self.home, env=self.env,
                           text=True, capture_output=True)
        self.assertEqual(p.returncode, code, p.stderr)
        return p.stderr if code else p.stdout.strip()

    def path_without_cargo(self):
        """PATH: the fake folder, then every other program but cargo, rustup and mise."""
        tools = self.tmp / "tools"
        if not tools.exists():
            tools.mkdir()
            for d in os.environ["PATH"].split(os.pathsep):
                if not os.path.isdir(d):
                    continue
                for e in os.scandir(d):
                    if e.name not in ("cargo", "rustup", "mise") and not os.path.lexists(tools / e.name):
                        os.symlink(e.path, tools / e.name)
        self.env["PATH"] = f"{self.fake}:{tools}"

    def rustup_proxy(self, where):
        """rustup's proxy at where, which runs the fake cargo (moved out of PATH)."""
        real = self.tmp / "real-cargo"
        (self.fake / "cargo").rename(real)
        self.program(where, PROXY.replace("{real}", str(real)))
        self.path_without_cargo()

    def rustup_home(self, where, default=None, installed=()):
        for tc in installed:
            (where / "toolchains" / tc).mkdir(parents=True)
        if default:
            (where / "settings.toml").write_text(f'default_toolchain = "{default}"\n')
        return where

    def remembered(self):
        return dict(l.split("=", 1) for l in (self.home / "target" / "cargo.env").read_text().splitlines())

    def checks(self):
        log = self.fake / "version.log"
        return len(log.read_text().splitlines()) if log.exists() else 0

    def test_cargo_on_path_is_used_and_remembered(self):
        self.assertEqual(self.cargo(), "built")
        self.assertEqual(self.remembered(), {"cargo": str(self.fake / "cargo")})
        self.assertEqual(self.cargo("--which"), f"{self.fake / 'cargo'} (cargo 1.0.0 (fake))")

    def test_a_mise_shim_with_no_other_cargo_says_what_it_tried(self):
        (self.fake / "cargo_mise").write_text("")
        self.path_without_cargo()
        self.assertIn(f"no cargo works here: tried cargo on PATH ({self.fake / 'cargo'}): a mise shim with no Rust "
                      f"version set for {self.home}", self.cargo(code=127))

    def test_no_cargo_at_all(self):
        (self.fake / "cargo").unlink()
        self.path_without_cargo()
        self.assertIn("no cargo works here: tried cargo on PATH: there's none. Install Rust (https://rustup.rs)",
                      self.cargo(code=127))

    def test_a_mise_shim_falls_back_to_rustups_cargo(self):
        (self.fake / "cargo_mise").write_text("")
        rustups = self.tmp / "home" / ".cargo" / "bin" / "cargo"
        self.program(rustups, CARGO)
        self.assertEqual(self.cargo(), "built")
        self.assertEqual(self.remembered()["cargo"], str(rustups))

    def test_a_job_whose_home_is_elsewhere_uses_the_accounts_rustup(self):
        # the incident: a rebuild started where HOME isn't the account's, so rustup's proxy
        # reads an empty ~/.rustup: "no default is configured"
        account = self.rustup_home(self.tmp / "home" / ".rustup", default="1.99", installed=["1.99"])
        self.rustup_proxy(self.fake / "cargo")
        (self.tmp / "elsewhere").mkdir()
        self.env["HOME"] = str(self.tmp / "elsewhere")
        self.assertEqual(self.cargo(), "built")
        self.assertEqual(self.remembered(), {"cargo": str(self.fake / "cargo"), "RUSTUP_HOME": str(account),
                                             "CARGO_HOME": str(self.tmp / "home" / ".cargo")})
        # the next one tries the one that worked first: one check, not two
        before = self.checks()
        self.assertEqual(self.cargo(), "built")
        self.assertEqual(self.checks() - before, 1)

    def test_rustup_home_pointing_elsewhere_uses_the_accounts_rustup(self):
        account = self.rustup_home(self.tmp / "home" / ".rustup", default="1.99", installed=["1.99"])
        self.rustup_proxy(self.fake / "cargo")
        self.env["RUSTUP_HOME"] = str(self.tmp / "nowhere")
        self.assertEqual(self.cargo(), "built")
        self.assertEqual(self.remembered()["RUSTUP_HOME"], str(account))
        self.assertIn(f"with RUSTUP_HOME={account}", self.cargo("--which"))

    def test_rustup_with_no_default_uses_an_installed_toolchain_and_says_so(self):
        self.rustup_home(self.tmp / "home" / ".rustup", installed=["1.80.0-x", "1.99.1-x"])
        self.rustup_proxy(self.tmp / "home" / ".cargo" / "bin" / "cargo")
        self.assertIn("rustup has no default toolchain: using 1.99.1-x (set one with `rustup default 1.99.1-x`)",
                      self.cargo("--which"))
        self.assertEqual(self.remembered()["RUSTUP_TOOLCHAIN"], "1.99.1-x")

    def test_rustup_with_no_toolchain_says_so(self):
        self.rustup_proxy(self.fake / "cargo")
        self.assertIn(f"tried cargo on PATH ({self.fake / 'cargo'}): rustup has no default toolchain in "
                      f"{self.tmp / 'home' / '.rustup'}, and none installed", self.cargo(code=127))

    def test_the_one_remembered_is_dropped_when_it_stops_working(self):
        self.cargo()
        (self.home / "target" / "cargo.env").write_text(f"cargo={self.tmp / 'gone'}\n")
        self.assertEqual(self.cargo(), "built")
        self.assertEqual(self.remembered(), {"cargo": str(self.fake / "cargo")})

    def test_installing_the_rust_with_no_cargo_that_works_says_so(self):
        (self.fake / "cargo_mise").write_text("")
        self.path_without_cargo()
        p = subprocess.run([str(self.home / "install.sh"), "--rust"], cwd=self.home, text=True, capture_output=True,
                           env={**self.env, "BIN_DIR": str(self.tmp / "bin")})
        self.assertEqual(p.returncode, 1)
        self.assertIn("a mise shim with no Rust version set for", p.stdout)  # cargo's output, shown
        self.assertIn("install.sh: bullpen wasn't built", p.stderr)
        self.assertFalse((self.tmp / "bin").exists())


if __name__ == "__main__":
    unittest.main()

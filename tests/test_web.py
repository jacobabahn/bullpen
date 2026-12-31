"""bullpen web: the server on its Unix socket, who it lets in, the snapshot and its
events. Every test talks to the socket in the test's own state folder, with web_users
and web_host set, and a fake `tailscale` on PATH that prints what the test says it
serves, so none runs the real one or opens a port."""

import datetime as dt
import email.utils
import gzip
import html.parser
import http.client
import json
import os
import re
import signal
import socket
import struct
import subprocess
import sys
import time
from pathlib import Path

from support import setUpModule, tearDownModule, BULLPEN, BullpenTest  # a temp folder for each module

ME = "me@example.com"
HOST = "box.tail1.ts.net"
PAGE = Path(__file__).resolve().parent.parent / "web" / "src" / "page"
# what `tailscale serve` sends the socket for a browser asking for the page
SENT = {"Host": "localhost", "X-Forwarded-Host": HOST, "X-Forwarded-Proto": "https", "X-Forwarded-For": "100.64.0.7",
        "Tailscale-User-Login": ME}
# serving a Unix socket needs root on Linux
SUDO = "sudo " if sys.platform == "linux" else ""
POST = {"Content-Type": "application/json", "X-Bullpen": "1", "Sec-Fetch-Site": "same-origin"}

# `tailscale serve status --json` prints $FAKE_DIR/tailscale-serve.json, or fails without it
FAKE_TAILSCALE = """#!/bin/sh
if [ "$*" = "serve status --json" ] && [ -f "$FAKE_DIR/tailscale-serve.json" ]; then
  cat "$FAKE_DIR/tailscale-serve.json"
else
  echo "fake tailscale: no answer for $*" >&2
  exit 1
fi
"""


class UnixConnection(http.client.HTTPConnection):
    """HTTP over a Unix socket, as `tailscale serve` reaches the server."""

    def __init__(self, path, timeout=10):
        super().__init__("localhost", timeout=timeout)
        self.unix = path
        self.stream = None

    def connect(self):
        s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        s.settimeout(self.timeout)
        s.connect(self.unix)
        self.sock = s

    def getresponse(self):
        """An event stream stays this connection's to time and to close, also under `Connection: close`."""
        sock, r = self.sock, super().getresponse()
        if r.headers.get_content_type() == "text/event-stream":
            self.sock, self.stream = sock, r
        return r

    def close(self):
        super().close()
        if stream := self.stream:
            self.stream = None
            stream.close()


class Tags(html.parser.HTMLParser):
    """Each tag in a page: (tag, attrs, the text up to the next tag)."""

    def __init__(self):
        super().__init__()
        self.tags = []

    def handle_starttag(self, tag, attrs):
        self.tags.append((tag, attrs, ""))

    def handle_data(self, data):
        if self.tags:
            tag, attrs, text = self.tags[-1]
            self.tags[-1] = (tag, attrs, text + data)


class WebCase(BullpenTest):
    """A test's own `bullpen web`, and requests to it (no tests of its own)."""

    def setUp(self):
        super().setUp()
        self.bp("config", "--global", "--web-users", f"someone@example.com, {ME}", "--web-host", HOST)
        self.state = self.tmp / "state"
        self.state.mkdir(exist_ok=True)
        self.state.chmod(0o700)
        self.sock = self.state / "web.sock"
        tailscale = self.fake / "tailscale"
        tailscale.write_text(FAKE_TAILSCALE)
        tailscale.chmod(0o755)
        self.env["PATH"] = f"{self.fake}:{self.env['PATH']}"
        self.tailscale_serves({})

    def tailscale_serves(self, status):
        """What the fake `tailscale serve status --json` prints (None: it fails)."""
        f = self.fake / "tailscale-serve.json"
        if status is None:
            f.unlink(missing_ok=True)
        else:
            f.write_text(json.dumps(status))

    def set_fields(self, tid, **fields):
        f = self.task_file(tid)
        f.write_text(json.dumps({**json.loads(f.read_text()), **fields}))

    def serve(self):
        """Start `bullpen web`; returns it, and what it printed first (up to the page's
        address), once it serves."""
        p = subprocess.Popen([str(BULLPEN), "web"], cwd=self.tmp, env=self.env, text=True,
                             stdout=subprocess.PIPE, stderr=subprocess.PIPE, start_new_session=True)
        self.addCleanup(self.stop, p)
        said = [p.stdout.readline()]
        if not said[0]:
            self.fail(f"bullpen web didn't start: {p.stderr.read()}")
        while said[-1] and "https://" not in said[-1]:
            said.append(p.stdout.readline())
        return p, "".join(said)

    def stop(self, p):
        """Kill the server and what it started (a `bullpen repos --json` asking which
        coordinators are alive), and wait for them all to go: one left would write into
        the test's folder as it's removed."""
        try:
            os.killpg(p.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        p.wait()
        p.stdout.close()
        p.stderr.close()
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            try:
                os.killpg(p.pid, 0)
            except ProcessLookupError:
                return
            time.sleep(0.01)
        self.fail("bullpen web's processes outlived it")

    def request(self, path, method="GET", headers=None, body=b""):
        """(status, headers, body); a header given as None isn't sent, and one given as a
        list is sent once for each. The request goes
        in one write: a refusal can come, and the connection close, before a body sent
        apart is."""
        h = {**SENT, **(headers or {})}
        if method != "GET":
            h["Content-Length"] = str(len(body))
        each = [(k, one) for k, v in h.items() if v is not None for one in (v if isinstance(v, list) else [v])]
        lines = [f"{method} {path} HTTP/1.1", *(f"{k}: {v}" for k, v in each), "", ""]
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as s:
            s.settimeout(10)
            s.connect(str(self.sock))
            s.sendall("\r\n".join(lines).encode() + body)
            r = http.client.HTTPResponse(s)
            r.begin()
            return r.status, r.headers, r.read()

    def log(self):
        return (self.state / "web.log").read_text()

    def task_file(self, tid):
        return next(self.state.rglob(f"tasks/{tid}.json"))

    def set_task(self, tid, status, ago=60):
        f = self.task_file(tid)
        since = (dt.datetime.now().astimezone() - dt.timedelta(seconds=ago)).isoformat()
        f.write_text(json.dumps({**json.loads(f.read_text()), "status": status, "since": since}))


class WebTest(WebCase):
    def test_it_serves_on_a_socket_only_you_can_open_and_prints_how_to_reach_it(self):
        p, said = self.serve()
        self.assertEqual(self.sock.stat().st_mode & 0o777, 0o600)
        self.assertIn(f"\n  {SUDO}tailscale serve --bg unix:{self.sock}\n", said)
        self.assertIn(f"https://{HOST}/", said)
        status, headers, body = self.request("/")
        self.assertEqual(status, 200)
        self.assertIn(b"<title>bullpen</title>", body)
        self.assertEqual(headers["Content-Security-Policy"], "default-src 'self'; frame-ancestors 'none'")
        self.assertEqual(headers["X-Content-Type-Options"], "nosniff")
        self.assertEqual(headers["Referrer-Policy"], "no-referrer")
        self.assertEqual(self.request("/api/fleet")[1]["Cache-Control"], "no-store")
        self.assertIsNotNone(email.utils.parsedate(self.request("/api/fleet")[1]["Date"]))  # the page knows its clock by it
        # a second one is refused while this one answers
        again = self.bp("web", ok=False)
        self.assertEqual(again.returncode, 1)
        self.assertIn("already running", again.stderr)
        # one killed leaves its socket behind: the next one takes its place
        p.send_signal(signal.SIGKILL)
        p.wait()
        self.assertTrue(self.sock.exists())
        self.serve()
        self.assertEqual(self.request("/")[0], 200)

    def test_a_port_another_app_has_and_funnels_gets_another_port_suggested(self):
        other = {"Handlers": {"/": {"Proxy": "http://127.0.0.1:3100"}}}
        served = {"TCP": {"443": {"HTTPS": True}, "8443": {"HTTPS": True}},
                  "Web": {f"{HOST}:443": other, f"{HOST}:8443": other},
                  "AllowFunnel": {f"{HOST}:443": True, f"{HOST}:8443": True}}
        self.tailscale_serves(served)
        p, said = self.serve()
        self.assertIn("Port 443 is taken: Tailscale serves http://127.0.0.1:3100 there, funneled (on the internet).",
                      said)
        self.assertIn("refuses a funneled port", said)
        self.assertIn("\n  bullpen config --global --web-port 8444\n", said)
        self.assertIn(f"\n  {SUDO}tailscale serve --bg --https=8444 unix:{self.sock}\n", said)
        self.assertIn(f"https://{HOST}:8444/", said)
        self.assertNotIn(f"tailscale serve --bg unix:", said)
        self.assertNotIn("tailscale funnel", said)
        self.stop(p)
        # 8444 taken too: the next free one
        served["TCP"]["8444"] = {"HTTPS": True}
        served["Web"][f"{HOST}:8444"] = other
        self.tailscale_serves(served)
        self.bp("config", "--global", "--web-port", "8444")
        _, said = self.serve()
        self.assertIn("Port 8444 is taken", said)
        self.assertIn("\n  bullpen config --global --web-port 8445\n", said)
        self.assertIn(f"\n  {SUDO}tailscale serve --bg --https=8445 unix:{self.sock}\n", said)

    def test_a_port_this_socket_is_served_on_is_nothing_to_run(self):
        self.tailscale_serves({"TCP": {"8444": {"HTTPS": True}},
                               "Web": {f"{HOST}:8444": {"Handlers": {"/": {"Proxy": f"unix:{self.sock}"}}}}})
        self.bp("config", "--global", "--web-port", "8444")
        _, said = self.serve()
        self.assertIn("Tailscale already serves it on port 8444, to your tailnet only: nothing to run.", said)
        self.assertIn(f"Open https://{HOST}:8444/", said)
        self.assertNotIn("tailscale serve --bg", said)

    def test_its_own_port_taken_and_this_socket_on_another_is_that_one(self):
        self.tailscale_serves({"TCP": {"443": {"HTTPS": True}, "8444": {"HTTPS": True}},
                               "Web": {f"{HOST}:443": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:3100"}}},
                                       f"{HOST}:8444": {"Handlers": {"/": {"Proxy": f"unix:{self.sock}"}}}},
                               "AllowFunnel": {f"{HOST}:443": True}})
        _, said = self.serve()
        self.assertIn("Port 443 is taken", said)
        self.assertIn("Tailscale already serves it on port 8444, to your tailnet only", said)
        self.assertIn("\n  bullpen config --global --web-port 8444\n", said)
        self.assertIn(f"https://{HOST}:8444/", said)
        self.assertNotIn("tailscale serve --bg", said)
        self.assertNotIn("8445", said)

    def test_when_tailscale_cant_be_read_it_prints_the_line_for_its_port(self):
        self.tailscale_serves(None)
        _, said = self.serve()
        self.assertIn("Couldn't read what Tailscale serves (`tailscale serve status --json`: fake tailscale", said)
        self.assertIn(f"\n  {SUDO}tailscale serve --bg unix:{self.sock}\n", said)

    def test_the_host_and_origin_have_the_port(self):
        self.bp("config", "--global", "--web-port", "8444")
        p, said = self.serve()
        self.assertIn(f"\n  {SUDO}tailscale serve --bg --https=8444 unix:{self.sock}\n", said)
        here = {"X-Forwarded-Host": f"{HOST}:8444"}
        self.assertEqual(self.request("/", headers=here)[0], 200)
        self.assertEqual(self.request("/")[0], 403)
        self.assertIn(f"isn't {HOST}:8444", self.log())
        self.assertEqual(self.request("/", "POST", {**POST, **here, "Sec-Fetch-Site": None,
                                                    "Origin": f"https://{HOST}:8444"}, b"{}")[0], 405)
        self.assertEqual(self.request("/", "POST", {**POST, **here, "Sec-Fetch-Site": None,
                                                    "Origin": f"https://{HOST}"}, b"{}")[0], 403)
        self.stop(p)
        # back on 443, name:8444 is refused
        self.bp("config", "--global", "--unset", "web_port")
        self.serve()
        self.assertEqual(self.request("/", headers=here)[0], 403)
        self.assertEqual(self.request("/", headers={"X-Forwarded-Host": f"{HOST}:443"})[0], 200)

    def test_a_web_host_with_a_port_keeps_its_port(self):
        self.bp("config", "--global", "--web-host", f"{HOST}:8444")
        _, said = self.serve()
        self.assertIn(f"\n  {SUDO}tailscale serve --bg --https=8444 unix:{self.sock}\n", said)
        self.assertIn(f"https://{HOST}:8444/", said)
        self.assertEqual(self.request("/", headers={"X-Forwarded-Host": f"{HOST}:8444"})[0], 200)
        self.assertEqual(self.request("/")[0], 403)

    def test_the_page_and_its_files_are_served_with_the_csp(self):
        self.serve()
        page = Tags()
        page.feed(self.request("/")[2].decode())
        scripts = [dict(attrs)["src"] for tag, attrs, _ in page.tags if tag == "script"]
        styles = [dict(attrs)["href"] for tag, attrs, _ in page.tags if tag == "link" and dict(attrs)["rel"] == "stylesheet"]
        # every script there is, once; of those deferred, what they all use first and what starts the page last
        self.assertEqual(sorted(scripts), sorted(f"/{f.name}" for f in PAGE.glob("*.js")))
        later = [dict(attrs)["src"] for tag, attrs, _ in page.tags if tag == "script" and "defer" in dict(attrs)]
        self.assertEqual((later[0], later[-1]), ("/base.js", "/app.js"))
        self.assertEqual(styles, ["/app.css", "/rows.css", "/cards.css", "/mission.css", "/panels.css", "/agents.css", "/themes.css", "/screen.css"])
        # the theme is put on before the styles, so it waits for none of them
        self.assertLess([dict(a).get("src") for _, a, _ in page.tags].index("/themes.js"),
                        [dict(a).get("href") for _, a, _ in page.tags].index("/app.css"))
        for path, kind in (("/", "text/html"), *((s, "text/javascript") for s in scripts),
                           *((s, "text/css") for s in styles)):
            status, headers, body = self.request(path)
            self.assertEqual(status, 200, path)
            self.assertEqual(headers["Content-Type"], f"{kind}; charset=utf-8", path)
            self.assertEqual(headers["Content-Security-Policy"], "default-src 'self'; frame-ancestors 'none'", path)
            self.assertEqual(headers["X-Content-Type-Options"], "nosniff", path)
            self.assertTrue(body.strip(), path)

    def test_the_pages_scripts_and_styles_use_gzip_when_offered(self):
        self.serve()
        for path in ("/chat.js", "/app.css"):
            status, plain, body = self.request(path)
            self.assertEqual((status, plain["Vary"], plain["Content-Encoding"]), (200, "Accept-Encoding", None))
            for encoding in ("gzip, deflate, br", "br, GZip"):
                status, h, packed = self.request(path, headers={"Accept-Encoding": encoding})
                self.assertEqual((status, h["Vary"], h["Content-Encoding"]), (200, "Accept-Encoding", "gzip"))
                self.assertEqual((h["Content-Type"], h["Cache-Control"]), (plain["Content-Type"], "no-store"))
                self.assertLess(len(packed), len(body))
                self.assertEqual(gzip.decompress(packed), body)
            for encoding in ("br", "xgzip", "gzip;q=0, br", ["gzip", "gzip;q=0"]):
                _, h, again = self.request(path, headers={"Accept-Encoding": encoding})
                self.assertIsNone(h["Content-Encoding"])
                self.assertEqual(again, body)
        for path in ("/api/fleet", "/favicon.ico"):
            self.assertIsNone(self.request(path, headers={"Accept-Encoding": "gzip"})[1]["Content-Encoding"])

    def test_the_pages_icons_are_linked_and_served_with_their_types(self):
        self.serve()
        page = Tags()
        page.feed(self.request("/")[2].decode())
        icons = {(dict(a)["rel"], dict(a)["href"]): dict(a) for tag, a, _ in page.tags if tag == "link" and "icon" in dict(a)["rel"]}
        self.assertEqual(sorted(icons), [("apple-touch-icon", "/apple-touch-icon.png"), ("icon", "/favicon-32.png"),
                                         ("icon", "/favicon.svg")])
        self.assertEqual(icons["icon", "/favicon.svg"]["type"], "image/svg+xml")
        self.assertEqual((icons["icon", "/favicon-32.png"]["type"], icons["icon", "/favicon-32.png"]["sizes"]), ("image/png", "32x32"))
        for path, kind in (("/favicon.svg", "image/svg+xml"), ("/favicon-32.png", "image/png"),
                           ("/apple-touch-icon.png", "image/png"), ("/favicon.ico", "image/x-icon")):
            status, headers, body = self.request(path)
            self.assertEqual(status, 200, path)
            self.assertEqual(headers["Content-Type"], kind, path)
            self.assertEqual(headers["Cache-Control"], "no-store", path)
            self.assertEqual(headers["X-Content-Type-Options"], "nosniff", path)
            self.assertEqual(body, (PAGE / path[1:]).read_bytes(), path)
        self.assertEqual(self.request("/favicon.svg")[1]["Content-Security-Policy"],
                         "default-src 'none'; style-src 'unsafe-inline'; frame-ancestors 'none'",
                         "its own <style> is all an SVG loads: opened by itself, it still follows the scheme")
        self.assertEqual(self.request("/favicon.ico")[1]["Content-Security-Policy"], "default-src 'self'; frame-ancestors 'none'")

    def test_the_icons_have_their_sizes_and_the_home_screens_is_opaque(self):
        def png(data):
            self.assertEqual(data[:8], b"\x89PNG\r\n\x1a\n")
            width, height, depth, colour = struct.unpack(">IIBB", data[16:26])
            return width, height, colour
        self.assertEqual(png((PAGE / "favicon-32.png").read_bytes())[:2], (32, 32))
        self.assertEqual(png((PAGE / "apple-touch-icon.png").read_bytes()), (180, 180, 2), "RGB, with no alpha")
        ico = (PAGE / "favicon.ico").read_bytes()
        self.assertEqual(struct.unpack("<HHH", ico[:6]), (0, 1, 2))
        for i, size in enumerate((16, 32)):
            w, h, _, _, _, _, length, at = struct.unpack("<BBBBHHII", ico[6 + 16 * i:22 + 16 * i])
            self.assertEqual((w, h), (size, size))
            self.assertEqual(png(ico[at:at + length])[:2], (size, size))
        svg = (PAGE / "favicon.svg").read_text()
        self.assertIn("@media (prefers-color-scheme:dark)", svg)

    def test_the_page_runs_nothing_inline_and_names_no_other_origin(self):
        """What the CSP would block (an inline script, an on…= handler, a style
        attribute) isn't in the page, and nothing it loads comes from elsewhere."""
        self.serve()
        page = Tags()
        page.feed(self.request("/")[2].decode())
        for tag, attrs, text in page.tags:
            names = [k for k, _ in attrs]
            self.assertFalse([k for k in names if k.startswith("on")], (tag, attrs))
            self.assertNotIn("style", names, tag)
            self.assertNotEqual(tag, "style")
            if tag == "script":
                self.assertRegex(dict(attrs).get("src", ""), r"^/[a-z]+\.js$")
                # run in order, once the page is read; the theme, the sidebar's width and the scroll bars before anything is painted
                self.assertEqual("defer" in names, dict(attrs)["src"] not in ("/themes.js", "/width.js", "/bars.js"), attrs)
                self.assertEqual(text.strip(), "", "a script with a body")
        scripts = {f.name: self.request(f"/{f.name}")[2].decode() for f in PAGE.glob("*.js")}
        css = "".join(self.request(f"/{name}.css")[2].decode() for name in ("app", "mission", "panels", "themes", "screen"))
        for name, text in (("index.html", self.request("/")[2].decode()), *scripts.items(), ("css", css)):
            self.assertIsNone(re.search(r"(https?:)?//[a-z0-9.-]+\.[a-z]{2,}", text, re.I), name)
            self.assertNotIn("javascript:", text, name)
        self.assertNotIn("@import", css)
        self.assertNotIn("url(", css)
        # nothing the script makes is a handler or a style attribute, and nothing runs text
        for name, js in scripts.items():
            self.assertIsNone(re.search(r"""(setAttribute\(\s*["'](on|style)|[\s"'(]on[a-z]+=|\beval\(|new Function)""", js), name)

    def test_the_pages_keys_are_documented(self):
        """Each key in the page's list (?) is in docs/web.md's table, and each letter that
        presses a button of the task's is in the list and names a button there is."""
        js = (PAGE / "keys.js").read_text()
        listed = {k for ks in re.findall(r'^    \["([^"]+)", "', js, re.M) for k in ks.split()}
        self.assertLessEqual({"j", "k", "a", "y", "?"}, listed)
        docs = (PAGE.parents[2] / "docs" / "web.md").read_text().split("### Keys")[1].split("\n- ")[0]
        rows = "".join(line.split("|")[1] for line in docs.splitlines() if line.startswith("| `"))
        self.assertLessEqual(listed, set(re.findall(r"`([^`]+)`", rows)))
        pressed = dict(re.findall(r'(\w): "(\w+)"', re.search(r"const ACT_KEYS = \{(.+?)\}", js)[1]))
        self.assertLessEqual(set(pressed), listed)
        for action in pressed.values():
            self.assertIn(action, self.buttons("strip.js") | self.buttons("head.js"))

    def buttons(self, script):
        """The actions a script of the page's makes a button for."""
        return set(re.findall(r'\bactBtn\(r, .*?, "([a-z]+)"[,)]', (PAGE / script).read_text()))

    def test_a_tasks_actions_are_in_the_strip_and_open_in_rex_and_hand_off_in_the_headers_menu(self):
        """Each is in one place, so a letter has one button to press."""
        strip, menu = self.buttons("strip.js"), self.buttons("head.js")
        self.assertEqual(strip, {"accept", "diff", "tour", "drop", "start", "resume"})
        self.assertEqual(menu, {"go", "handoff"})
        for f in PAGE.glob("*.js"):
            self.assertEqual("actBtn(r, " in f.read_text(), f.name in ("strip.js", "head.js"), f.name)

    def test_the_pages_checks_say_so_without_playwright_and_their_areas_are_documented(self):
        checks = PAGE.parents[2] / "tests" / "page"
        p = subprocess.run([sys.executable, str(checks / "run.py")], text=True, capture_output=True,
                           env={**os.environ, "BULLPEN_PLAYWRIGHT": "/nonexistent"})
        self.assertEqual((p.returncode, p.stderr), (0, ""))
        self.assertRegex(p.stdout, "^Skipped, nothing was checked: .*BULLPEN_PLAYWRIGHT")
        docs = (PAGE.parents[2] / "docs" / "tests.md").read_text().split("## The page's checks")[1].split("\n## ")[0]
        areas = {f.stem for f in checks.glob("*.js")} - {"run", "lib", "data"}
        self.assertEqual(areas, set(re.findall(r"^\| `(\w+)` \|", docs, re.M)))

    def test_anyone_else_gets_a_bare_403_logged(self):
        self.serve()
        for headers, why in (({"Tailscale-User-Login": None}, "no Tailscale login"),
                             ({"Tailscale-User-Login": "bob@example.com"}, "bob@example.com isn't one of web_users"),
                             ({"X-Forwarded-Host": "evil.example"},
                              'forwarded host "evil.example" isn\'t box.tail1.ts.net'),
                             ({"X-Forwarded-Host": f"{HOST}:8444"}, f'forwarded host "{HOST}:8444" isn\'t {HOST}'),
                             ({"X-Forwarded-Host": None}, f"no forwarded host isn't {HOST}"),
                             ({"X-Forwarded-Host": [HOST, HOST]},
                              f'forwarded host "{HOST}", "{HOST}" isn\'t {HOST}'),
                             ({"X-Forwarded-Host": [HOST, "evil.example"]},
                              f'forwarded host "{HOST}", "evil.example" isn\'t {HOST}'),
                             ({"X-Forwarded-Host": f"evil.example, {HOST}"},
                              f'forwarded host "evil.example, {HOST}" isn\'t {HOST}'),
                             ({"Host": "evil.example"}, 'host "evil.example", not the "localhost"'),
                             ({"Host": HOST}, f'host "{HOST}", not the "localhost"'),
                             ({"Host": HOST, "X-Forwarded-Host": None}, f'host "{HOST}", not the "localhost"'),
                             ({"Tailscale-Funnel-Request": "?1"}, "funneled"),
                             ({"Tailscale-Funnel-Request": "?1", "Tailscale-User-Login": None}, "funneled")):
            for path in ("/", "/api/fleet", "/events", "/nothing"):
                status, h, body = self.request(path, headers=headers)
                self.assertEqual((status, body), (403, b""), (path, headers))
                self.assertEqual(h["Content-Type"], "text/plain; charset=utf-8", (path, headers))
            self.assertIn(why, self.log())
        self.assertIn("refused GET /api/fleet: bob@example.com isn't one of web_users "
                      f'(login bob@example.com, host "localhost", forwarded host "{HOST}")', self.log())

    def test_what_tailscale_serve_sends_is_let_in(self):
        self.serve()
        for path in ("/", "/api/fleet"):
            self.assertEqual(self.request(path)[0], 200, path)
        self.assertEqual(self.request("/", "POST", POST, b"{}")[0], 405)  # past the checks: nothing to post to
        c = UnixConnection(str(self.sock), timeout=5)
        self.addCleanup(c.close)
        c.request("GET", "/events", headers=SENT)
        self.assertEqual(c.getresponse().status, 200)
        self.assertFalse((self.state / "web.log").exists())

    def test_a_post_must_come_from_the_page_itself(self):
        self.serve()
        # the page's own gets through the checks (there's nothing to post to yet)
        self.assertEqual(self.request("/", "POST", POST, b"{}")[0], 405)
        self.assertEqual(self.request("/", "POST", {**POST, "Sec-Fetch-Site": None,
                                                    "Origin": f"https://{HOST}"}, b"{}")[0], 405)
        for headers in ({"X-Bullpen": None},
                        {"Content-Type": "application/x-www-form-urlencoded"},
                        {"Sec-Fetch-Site": "cross-site", "Origin": "https://evil.example"},
                        {"Sec-Fetch-Site": None}):
            status, _, body = self.request("/", "POST", {**POST, **headers}, b"{}")
            self.assertEqual((status, body), (403, b""), headers)
        self.assertIn("from another site", self.log())
        self.assertIn("no X-Bullpen: 1", self.log())

    def test_the_snapshot_has_each_tasks_group(self):
        self.bp("up")
        for n in range(1, 7):
            self.bp("add", f"Task {n}", "--brief", "Do it.")
        self.set_task("BP-1", "needs")
        self.set_task("BP-2", "ready")
        self.set_task("BP-3", "working")
        self.set_task("BP-4", "done")  # closed a minute ago
        self.set_task("BP-5", "dropped", ago=3 * 24 * 3600)  # three days ago: not in Done
        self.serve()
        status, headers, body = self.request("/api/fleet")
        self.assertEqual(status, 200)
        self.assertEqual(headers["Content-Type"], "application/json")
        repo, = json.loads(body)["repos"]
        groups = {t["task"]["id"]: t["group"] for t in repo["tasks"]}
        self.assertEqual(groups, {"BP-1": "needs", "BP-2": "needs", "BP-3": "active", "BP-6": "active",
                                  "BP-4": "done"})
        self.assertEqual([t["task"]["id"] for t in repo["tasks"]][-1], "BP-4")  # Done after the open ones
        self.assertEqual([(c["id"], c["group"]) for c in repo["coordinators"]], [("c1", "active")])
        self.assertEqual(repo["counts"], {"needs": 1, "ready": 1, "running": 1})

    def test_each_repository_says_how_many_of_max_running_work_and_how_many_wait_for_a_slot(self):
        self.bp("up")
        self.bp("config", "--max-running", "2")
        for n in range(1, 6):
            self.bp("add", f"Task {n}", "--brief", "Do it.")
        self.set_task("BP-1", "working")
        self.set_task("BP-2", "review")
        self.set_fields("BP-4", after=["BP-1"])
        self.set_task("BP-5", "done")
        self.serve()
        repo, = json.loads(self.request("/api/fleet")[2])["repos"]
        self.assertEqual(repo["running"], {"now": 1, "max": 2, "queued": 1})

    def test_a_coordinators_liveness_comes_from_rex(self):
        self.bp("up")
        self.serve()
        deadline = time.monotonic() + 5

        def c1():
            return json.loads(self.request("/api/fleet")[2])["repos"][0]["coordinators"][0]

        while c1()["alive"] is None and time.monotonic() < deadline:
            time.sleep(0.05)
        self.assertEqual((c1()["alive"], c1()["word"]), (True, "idle"))
        (self.fake / "alive" / c1()["block"]).unlink()  # its pane closed
        deadline = time.monotonic() + 8  # asked every 5 seconds
        while c1()["alive"] and time.monotonic() < deadline:
            time.sleep(0.1)
        self.assertEqual((c1()["alive"], c1()["word"]), (False, "gone"))

    def test_a_fleet_event_comes_within_a_second_of_a_task_changing(self):
        self.bp("up")
        self.bp("add", "Task", "--brief", "Do it.")
        self.serve()
        c = UnixConnection(str(self.sock), timeout=5)
        c.request("GET", "/events?watch=proj/BP-1", headers=SENT)
        r = c.getresponse()
        self.addCleanup(c.close)
        self.assertEqual(r.status, 200)
        self.assertEqual(r.headers["Content-Type"], "text/event-stream")

        def event():
            fields = {}
            while (line := r.readline().decode()) not in ("\n", ""):
                k, _, v = line.rstrip("\n").partition(":")
                fields[k] = v.removeprefix(" ")
            return fields

        def status(e):
            return json.loads(e["data"])["repos"][0]["tasks"][0]["task"]["status"]

        self.assertEqual(event()["event"], "page")  # on connecting: the page's version
        first = event()  # and the snapshot as it is
        self.assertEqual(first["event"], "fleet")
        self.assertTrue(first["id"])  # where the stream is (test_web_resume.py)
        self.assertEqual(status(first), "todo")
        time.sleep(0.3)  # a change now isn't caught up in the start's own
        self.set_task("BP-1", "needs")
        changed = time.monotonic()
        while True:
            e = event()  # a coordinator found alive may come first
            self.assertLess(time.monotonic() - changed, 1.0, "no fleet event within a second of the change")
            if e["event"] == "fleet" and status(e) == "needs":
                break
        self.assertNotEqual(e["id"], first["id"])

    def test_it_wont_start_with_a_socket_folder_others_can_open(self):
        self.state.chmod(0o755)
        p = self.bp("web", ok=False)
        self.assertEqual(p.returncode, 1)
        self.assertIn(f"run `chmod 700 {self.state}`", p.stderr)
        self.assertFalse(self.sock.exists())

    def test_it_says_when_it_isnt_built(self):
        self.env["BULLPEN_WEB"] = str(self.tmp / "missing")
        self.assertIn("bullpen web isn't built", self.bp("web", ok=False).stderr)

    def test_its_settings_are_for_every_repository(self):
        p = self.bp("config", "--web-users", ME, ok=False)
        self.assertIn("--web-users is for every repository at once: set it with --global", p.stderr)
        cfg = json.loads(self.bp("config", "--json").stdout)
        self.assertEqual(cfg["web_host"], HOST)
        for port in ("0", "65536"):
            p = self.bp("config", "--global", "--web-port", port, ok=False)
            self.assertIn("--web-port takes a port, 1 to 65535", p.stderr)

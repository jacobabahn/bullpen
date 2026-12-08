"""bullpen web's page version: made from the page's own files alone, the one index.html is
served with, and said first on every event stream; and no file of the page is kept by the
browser, so Reload gets the new ones. Every test talks to the socket in the test's own
state folder."""

import json
import re

from support import setUpModule, tearDownModule  # a temp folder for each module
from test_web import PAGE
from test_web_chat import ChatCase


def page_files():
    """The page's files, its icons too: {where each is served: its bytes}."""
    return {"/" if f.name == "index.html" else f"/{f.name}": f.read_bytes() for f in PAGE.iterdir() if f.is_file()}


def version_of(files):
    """The 64-bit FNV-1a hash of the files' names and bytes, as web/src/page.rs makes it."""
    h = 0xcbf29ce484222325
    for b in b"".join(name.encode() + b"\0" + data + b"\0" for name, data in sorted(files.items())):
        h = (h ^ b) * 0x100000001b3 % 2**64
    return f"{h:016x}"


class UpdateTest(ChatCase):
    def served(self):
        return re.search(r'<meta name="page-version" content="([^"]*)">', self.request("/")[2].decode())[1]

    def test_the_version_is_the_page_files_and_nothing_else(self):
        files = page_files()
        first, _ = self.serve()
        self.assertEqual(self.served(), version_of(files))  # no time, commit or other file in it
        self.stop(first)
        self.serve()
        self.assertEqual(self.served(), version_of(files))  # another run's is the same
        others = {version_of({**files, name: data + b" "}) for name, data in files.items()}
        self.assertEqual(len(others - {version_of(files)}), len(files))  # each file's change is another version

    def test_every_stream_says_the_version_first(self):
        self.worker_transcript()
        self.serve()
        for last in (None, "another-run.7.3", self.events("watch=proj/BP-1")[0]()["id"]):  # a new page, and one opened again
            event, _ = self.events("watch=proj/BP-1", last)
            e = event()
            self.assertEqual((e["event"], json.loads(e["data"])), ("page", {"version": self.served()}), last)

    def test_no_file_of_the_page_is_kept_by_the_browser(self):
        self.serve()
        for path in [*page_files(), "/screen.css"]:
            status, headers, body = self.request(path)
            self.assertEqual((status, headers["Cache-Control"]), (200, "no-store"), path)
            self.assertNotIn(b"{{", body, path)
            self.assertIsNone(headers["ETag"] or headers["Last-Modified"], path)

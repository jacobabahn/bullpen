"""The Rex adapter (cli/src/rex/), against the fake rex as Rex 1.0.1 and as 1.0.2: submitting,
reading the live screen and all of it, resolving a pane, running a command on the session's
host, and what it finds Rex can do (docs/rex.md)."""

import json
import shutil
import unittest

from support import setUpModule, tearDownModule, ROOT, BullpenTest
from test_watcher import run_lua


class RexAdapterTest(BullpenTest):
    def setUp(self):
        super().setUp()
        self.blk = self.new_pane("claude")

    def new_rex(self):
        (self.fake / "rex_1_0_2").write_text("")

    def rex(self, *args, ok=True):
        return self.bp("_rex", *args, ok=ok)

    def sends(self):
        return [a for a in self.rex_calls() if a[0] in ("send", "send-key")]

    def test_what_rex_can_do_is_asked_once_a_run(self):
        self.assertEqual(json.loads(self.rex("features").stdout),
                         {"new_cli": False, "submit": False, "partial_reads": False, "session_exec": False})
        self.new_rex()
        self.assertEqual(json.loads(self.rex("features").stdout),
                         {"new_cli": True, "submit": True, "partial_reads": True, "session_exec": True})
        helps = (self.fake / "help.log").read_text().splitlines()
        self.assertEqual([json.loads(h) for h in helps], [["send", "--help"]] * 2, "once a run")
        self.assertEqual(self.rex_calls(), [], "the server isn't asked")

    def test_on_1_0_1_a_message_is_typed_then_entered(self):
        self.assertEqual(self.rex("submit", self.blk, "fix it\r\n").stdout, "entered\n")
        self.assertEqual(self.sends(), [["send", "-b", self.blk, "--", "fix it"],
                                        ["send-key", "-b", self.blk, "enter"]])

    def test_on_1_0_2_a_message_is_pasted_and_entered_as_one(self):
        self.new_rex()
        self.assertEqual(self.rex("submit", self.blk, "two\nlines\n").stdout, "entered\n")
        self.assertEqual(self.sends(), [["send", "--submit", "-b", self.blk, "--", "two\nlines"]])

    def test_a_server_that_refuses_submit_gets_the_message_typed_then_entered(self):
        self.new_rex()
        (self.fake / "submit_refused").write_text("")
        self.assertEqual(self.rex("submit", self.blk, "--", "-- a list").stdout, "entered\n")
        self.assertEqual(self.sends(), [["send", "--submit", "-b", self.blk, "--", "-- a list"],
                                        ["send", "-b", self.blk, "--", "-- a list"],
                                        ["send-key", "-b", self.blk, "enter"]])

    def test_a_pane_that_takes_nothing_isnt_typed_into_twice(self):
        self.new_rex()
        (self.fake / f"send_fails_{self.blk}").write_text("")
        p = self.rex("submit", self.blk, "hello", ok=False)
        self.assertEqual(p.stdout, "not typed: rex: couldn't send to the block\n")
        self.assertEqual(len(self.sends()), 1)

    def test_the_live_screen_is_read_only_where_rex_can_read_part_of_a_terminal(self):
        screen = "".join(f"line {n}\n" for n in range(1, 31))
        (self.fake / f"screen_{self.blk}").write_text(screen)
        self.assertEqual(self.rex("screen", self.blk, ok=False).returncode, 3)
        self.assertEqual(self.rex("all", self.blk).stdout, screen + "\n")
        self.new_rex()
        live = self.rex("screen", self.blk).stdout
        self.assertEqual(live, "".join(f"line {n}\n" for n in range(7, 31)))
        call = [a for a in self.rex_calls() if a[:2] == ["block", "call"]][-1]
        self.assertEqual(json.loads(call[-1]), {"format": "text", "area": {"from": {"tag": "active", "x": 0, "y": 0}}})
        self.assertEqual(self.rex("all", self.blk).stdout, screen + "\n", "all is still rex capture")

    def test_a_pane_is_resolved_by_its_id_or_its_label(self):
        found = json.loads(self.rex("resolve", self.blk).stdout)
        self.assertEqual((found["session"], found["block"]["block_id"]), ("session:1", self.blk))
        self.assertEqual(found["block"]["label"], "claude")
        self.rex_lost(self.blk)
        self.assertEqual(self.rex("resolve", self.blk, ok=False).returncode, 1)

    def test_a_command_runs_on_the_sessions_host_through_rex_only_where_rex_can(self):
        argv = ["exec", "--cwd", str(self.tmp), "--", "sh", "-c", "pwd; echo oops >&2; exit 4"]
        here = json.loads(self.rex(*argv).stdout)
        self.assertEqual(here, {"ok": False, "code": 4, "output": f"{self.tmp}\noops\n"})
        self.assertEqual([a for a in self.rex_calls() if a[0] == "do"], [])
        self.new_rex()
        self.assertEqual(json.loads(self.rex(*argv).stdout), here)
        ran = [a for a in self.rex_calls() if a[0] == "do"]
        self.assertEqual(len(ran), 1)
        self.assertIn("rex.exec.session", ran[0][ran[0].index("-e") + 1])
        self.assertEqual(json.loads(ran[0][ran[0].index("--args") + 1])["argv"],
                         ["sh", "-c", "pwd; echo oops >&2; exit 4"])


class LiveReadsTest(BullpenTest):
    """What a task's agent's readers read on 1.0.2: the live screen when it holds what they
    look at, else all of it (docs/rex.md, Reading a pane)."""

    PROMPT = ("● I'll run the tests.\n\n" + "─" * 40 + "\n Bash command\n\n   make test\n\n"
              " Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n Esc to cancel\n")

    def at_prompt(self, live, screen):
        self.tid = self.start_task()
        self.blk = self.block(self.tid)
        (self.fake / f"live_{self.blk}").write_text(live)
        (self.fake / f"screen_{self.blk}").write_text(screen)
        self.bp("_event", self.blk, "blocked", "permission", "Bash command")

    def prompt(self, rex_1_0_2):
        flag = self.fake / "rex_1_0_2"
        flag.write_text("") if rex_1_0_2 else flag.unlink(missing_ok=True)
        calls = len(self.rex_calls())
        p = json.loads(self.bp("prompt", self.tid).stdout)
        text_reads = [a for a in self.rex_calls()[calls:] if a[0] == "capture" and "--format=vt" not in a]
        return p, len(text_reads)

    def test_a_prompt_on_the_live_screen_is_read_from_it_alone(self):
        self.at_prompt(self.PROMPT, "earlier\n" * 50 + self.PROMPT)
        live, reads = self.prompt(True)
        self.assertEqual((live["question"], reads), ("Do you want to proceed?", 0))
        whole, reads = self.prompt(False)
        self.assertEqual((whole["id"], reads), (live["id"], 1))

    def test_a_prompt_cut_by_the_screens_top_is_read_from_all_of_it(self):
        self.at_prompt(self.PROMPT.split("Bash command\n", 1)[1], self.PROMPT)
        live, reads = self.prompt(True)
        self.assertEqual(reads, 1)
        self.assertEqual(live["id"], self.prompt(False)[0]["id"])


class AgyLiveReadsTest(BullpenTest):
    """An Antigravity agent's readers on 1.0.2: the live screen when its whole input box, or its
    whole menu, is on it (screen/agy.rs's on_screen), else all of it; on 1.0.1, all of it."""

    RULE = "─" * 40
    BOX = f"  I fixed it.\n\n{RULE}\n> half\n{RULE}\n  ● [00:25:39] make test running\n{RULE}\n" \
          "? for shortcuts      Gemini 4 Neon · high · 1 task(s) · /tasks\n"
    MENU = ("Command\n" + RULE + "\n\nRequesting permission for:\n   make test\n\nRun this command?\n"
            "> 1. Yes, run command\n  2. No, cancel\n\n  ↑/↓ Navigate · tab Amend\nesc to cancel      Gemini 4 Neon\n")

    def setUp(self):
        super().setUp()
        self.set_commands(worker=["agy", "--dangerously-skip-permissions"])
        self.tid = self.start_task()
        self.blk = self.block(self.tid)
        self.bp("_event", self.blk, "blocked", "permission", "Command")

    def reads(self, live, rex_1_0_2=True, *args):
        flag = self.fake / "rex_1_0_2"
        flag.write_text("") if rex_1_0_2 else flag.unlink(missing_ok=True)
        (self.fake / f"live_{self.blk}").write_text(live)
        (self.fake / f"screen_{self.blk}").write_text("earlier\n" * 50 + live)
        calls = len(self.rex_calls())
        p = json.loads(self.bp("prompt", self.tid, "--lines", "5").stdout)
        captures = [a for a in self.rex_calls()[calls:] if a[0] == "capture"]
        return p, len(captures)

    def test_a_box_or_a_menu_on_the_live_screen_is_read_from_it_alone(self):
        p, captures = self.reads(self.BOX)
        self.assertEqual((p["draft"], p["question"], captures), (True, None, 0))
        p, captures = self.reads(self.MENU)
        self.assertEqual((p["question"], p["options"][0][1], captures), ("Run this command?", "Yes, run command", 0))
        same, captures = self.reads(self.MENU, False)
        self.assertEqual((same["id"], same["question"]), (p["id"], p["question"]))
        self.assertGreater(captures, 0)

    def test_a_box_or_a_menu_cut_by_the_screens_top_is_read_from_all_of_it(self):
        box = self.BOX[self.BOX.index(self.RULE):]
        p, captures = self.reads(box)
        self.assertTrue(p["draft"])
        self.assertGreater(captures, 0)
        menu = self.MENU[self.MENU.index("> 1."):]
        p, captures = self.reads(menu)
        self.assertGreater(captures, 0)


LUA_CHECK = """
local got = {}
local function check(name, value, want)
  if value ~= want then got[#got + 1] = name .. ": " .. tostring(value) .. ", not " .. tostring(want) end
end
local function done() return #got == 0 and "ok" or table.concat(got, "; ") end
"""

OLD_REX = LUA_CHECK + """
local calls, resolves = {}, 0
local fake = {
  block = { call = function(creator, method, args)
    calls[#calls + 1] = method .. " " .. (args.data or args.format or "") .. " " .. args.block_id .. " " .. args.session_id
    if method == "format" then return { content = "all of it\\n" } end
    return { bytes_written = #(args.data or "") }
  end },
  call = function(method, args)
    resolves = resolves + 1
    if args.queries[1] == "gone" then return { results = { { status = "not_found", reason = "no block gone" } } } end
    return { results = { { status = "resolved", target = { block_id = "block:1", session_id = "session:1" } } } }
  end,
  after = function(seconds, fn) calls[#calls + 1] = "after " .. seconds fn() end,
  exec = function(argv, opts)
    check("exec here has no block", opts.block, nil)
    check("exec here keeps cwd", opts.cwd, "/w")
    return { ok = false, code = 2, stdout = "out\\n", stderr = "err\\n" }
  end,
}
local panes = dofile(rex.args.adapter).new(fake)
check("no handles", panes.has.handles, false)
check("no exec.session", panes.has.session_exec, false)
panes.submit("bullpen: BP-1", "fix it\\r\\n")
check("typed", calls[1], "write fix it block:1 session:1")
check("waits", calls[2], "after 0.1")
check("then Enter", calls[3], "write \\r block:1 session:1")
panes.submit("bullpen: BP-1", "again")
check("resolved once", resolves, 1)
panes.forget("block:1")
panes.read_all("bullpen: BP-1")
check("resolved again once its pane is forgotten", resolves, 2)
check("no live screen", panes.read_screen("bullpen: BP-1"), nil)
check("all", panes.read_all("bullpen: BP-1"), "all of it\\n")
local none, why = panes.read_all("gone")
check("a pane that's gone", none, nil)
check("and why", why, "no block gone")
local r = panes.exec_on_session({ "git", "status" }, { block = "block:1", cwd = "/w" })
check("exec code", r.code, 2)
check("exec output", r.output, "out\\nerr\\n")
return done()
"""

NEW_REX = LUA_CHECK + """
local calls, made = {}, 0
local function handle(id)
  return { id = id, session_id = "session:1", call = function(self, method, args)
    local area = args.area and (args.area.from.tag .. args.area.from.x .. args.area.from.y) or "-"
    local parts = {}
    for _, p in ipairs(args.parts or {}) do parts[#parts + 1] = p.paste or p.key end
    calls[#calls + 1] = self.id .. " " .. method .. " " .. area .. " " .. table.concat(parts, "+")
    if method == "format" then return { content = args.area and "live\\n" or "all\\n" } end
    return {}
  end }
end
local fake = {
  block = setmetatable({}, { __call = function(_, target)
    made = made + 1
    return handle(target:match("^block:") and target or ("block:" .. target .. made))
  end }),
  exec = setmetatable({ session = function(argv, opts)
    return { ok = true, code = 0, output = table.concat(argv, " ") .. " in " .. opts.block }
  end }, { __call = function() error("not here") end }),
  after = function() error("no wait: input is one write") end,
}
local panes = dofile(rex.args.adapter).new(fake)
check("handles", panes.has.handles, true)
check("exec.session", panes.has.session_exec, true)
panes.submit("a", "two\\nlines\\n")
check("pasted and entered", calls[1], "block:a1 input - two\\nlines+enter")
check("live", panes.read_screen("a"), "live\\n")
check("from the active screen", calls[2], "block:a1 format active00 ")
check("all", panes.read_all("a"), "all\\n")
check("a handle a pane", made, 1)
panes.forget("block:a1")
panes.read_all("a")
check("a label resolved again once its pane is forgotten", made, 2)
check("to the pane that has it now", calls[#calls], "block:a2 format - ")
check("on the session", panes.exec_on_session({ "git", "status" }, { block = "block:a" }).output,
      "git status in block:a")
return done()
"""


@unittest.skipUnless(shutil.which("rex"), "needs Rex, to run Lua")
class LuaAdapterTest(unittest.TestCase):
    def test_on_1_0_1_it_resolves_once_types_then_enters_and_runs_commands_here(self):
        self.assertEqual(run_lua(self, OLD_REX, adapter=ROOT / "lua" / "adapter.lua"), "ok")

    def test_on_1_0_2_it_keeps_a_handle_a_pane_pastes_with_enter_and_reads_the_live_screen(self):
        self.assertEqual(run_lua(self, NEW_REX, adapter=ROOT / "lua" / "adapter.lua"), "ok")


if __name__ == "__main__":
    unittest.main()

"""`tell --now` and `say --now`: the key a working Claude Code's screen names for its queue
is pressed, once, and only when the message is queued there and nothing is in the way. The
screens are a real pane's (cli/src/screen/tests/input)."""

import json

from support import ROOT, BullpenTest, setUpModule, tearDownModule  # a temp folder for each module

SCREENS = ROOT / "cli" / "src" / "screen" / "tests" / "input"
QUINCE = "also say QUINCE"
EMPTY = "● Working.\n\n" + "─" * 20 + "\n❯ \n" + "─" * 20 + "\n"
LONG = " ".join(f"word{i}" for i in range(1, 261)) + " the end"
PERMISSION = "● Bash(git push)\n\n Do you want to proceed?\n ❯ 1. Yes\n   2. No\n\n Esc to cancel\n"


class SteerTest(BullpenTest):
    def setUp(self):
        super().setUp()
        self.tid = self.start_task()
        self.blk = self.block(self.tid)
        self.put(EMPTY)
        self.status()

    def put(self, screen, blk=None, name="screen"):
        """A pane's screen, now, or (name on_<key>) once that key is pressed in it."""
        text = screen if "\n" in screen else (SCREENS / f"{screen}.vt").read_bytes().decode()
        (self.fake / f"{name}_{blk or self.blk}").write_text(text, newline="")

    def status(self, blk=None, **more):
        rec = {"state": "working", "app": "claude-code", "effective_app": "claude-code", **more}
        (self.fake / f"status_{blk or self.blk}.json").write_text(json.dumps(rec))

    def pressed(self, blk=None):
        """The keys pressed in the pane, but for each message's Enter."""
        return [a[a.index("-b") + 2:] for a in self.rex_calls()
                if a[0] == "send-key" and (blk or self.blk) in a and a[-1] != "enter"]

    def told(self, blk=None):
        return [t for b, t in self.typed() if b == (blk or self.blk)]

    def now(self, *args, ok=True):
        p = self.bp("tell", self.tid, "--now", *args, ok=ok)
        return p.stdout.strip() if ok else p.stderr.strip()

    def test_a_working_agent_takes_it_in_now(self):
        self.put("queued", name="on_enter")
        self.put("taken_in", name="on_ctrl+enter")
        self.assertEqual(self.now(QUINCE), f"sent to {self.tid}, and taken in now")
        self.assertEqual(self.told()[-1:], [QUINCE])
        self.assertEqual(self.pressed(), [["ctrl+enter"]])

    def test_so_does_one_under_a_truecolor_theme_or_with_its_cursor_drawn(self):
        for n, screen in enumerate(("queued_dark", "queued_light", "queued_cursor"), 1):
            self.put(screen)
            self.put("taken_in", name="on_ctrl+enter")
            self.assertEqual(self.now("--queued", QUINCE), f"sent to {self.tid} now", screen)
            self.assertEqual(len(self.pressed()), n)

    def test_an_idle_agent_takes_it_as_it_takes_any(self):
        self.status(state="idle")
        self.assertEqual(self.now("Do this"), f"sent to {self.tid}")
        self.assertEqual((self.told()[-1:], self.pressed()), (["Do this"], []))

    def test_a_message_that_isnt_now_presses_nothing(self):
        self.put("queued", name="on_enter")
        self.assertEqual(self.bp("tell", self.tid, QUINCE).stdout, f"sent to {self.tid}\n")
        self.assertEqual(self.pressed(), [])

    def test_the_key_is_the_one_the_screen_names(self):
        queued = (SCREENS / "queued.vt").read_bytes().decode()
        self.put(queued.replace("ctrl+enter to send now", "ctrl+x ctrl+s to send now"))
        self.put("taken_in", name="on_ctrl+s")
        self.assertEqual(self.now("--queued", QUINCE), f"sent to {self.tid} now")
        self.assertEqual(self.pressed(), [["ctrl+x", "ctrl+s"]])
        self.put(queued.replace("ctrl+enter to send now", "click to send now"))
        self.assertIn("names no key for it", self.now("--queued", QUINCE, ok=False))
        self.assertEqual(len(self.pressed()), 1)

    def test_one_queued_already_is_pressed_and_never_typed_again(self):
        typed = self.told()
        self.put("queued")
        self.put("taken_in", name="on_ctrl+enter")
        self.assertEqual(self.now("--queued", QUINCE), f"sent to {self.tid} now")
        self.assertIn("doesn't show that as queued", self.now("--queued", QUINCE, ok=False))  # it's taken in
        self.assertEqual((self.told(), self.pressed()), (typed, [["ctrl+enter"]]))

    def test_one_still_there_after_the_press_is_pressed_once_and_said(self):
        self.put("queued")
        self.assertIn("its key was pressed, and it's still there", self.now("--queued", QUINCE))
        self.assertEqual(self.pressed(), [["ctrl+enter"]])
        self.put(EMPTY)
        self.put("queued", name="on_enter")
        self.put(PERMISSION, name="on_ctrl+enter")
        self.assertIn("its screen doesn't show whether it was taken in", self.now(QUINCE))
        self.assertEqual(len(self.pressed()), 2)

    def test_never_with_something_in_the_way(self):
        typed = self.told()
        for screen, status, why in (
            ("queued_draft", {}, "something is half-typed in its pane"),
            ("draft_below", {}, "something is half-typed in its pane"),
            ("shell_mode", {}, "something is half-typed in its pane"),
            ("shell_draft", {}, "something is half-typed in its pane"),
            ("queued_dark_draft", {}, "something is half-typed in its pane"),
            ("queued_dark_shell", {}, "something is half-typed in its pane"),
            ("queued_dark_bang", {}, "a ! command is queued there"),
            ("transcript", {}, "nothing was pressed: its pane doesn't show its input box"),
            ("compacting", {}, "it's compacting"),
            (PERMISSION, {}, "it's at a prompt"),
            ("question", {}, "it's at a prompt"),
            ("queued", {"state": "blocked"}, "it's at a prompt"),
            ("queued", {"app": "fish", "effective_app": "fish"}, "Rex doesn't say that Claude Code runs"),
            ("queued", {"app": "claude-code", "effective_app": "vim"}, "Rex doesn't say that Claude Code runs"),
            (EMPTY, {}, "doesn't show that as queued"),
            ("taken_in", {}, "doesn't show that as queued"),
        ):
            self.put(screen)
            self.status(**status)
            words = {"queued_draft": "and also say NUTMEG", "compacting": "say OLIVE", "draft_below": "say LYCHEE"}.get(screen, QUINCE)
            self.assertIn(why, self.now("--queued", "--others", "5", words, ok=False))
        (self.fake / f"status_{self.blk}.json").unlink()  # a Rex that doesn't say
        self.put("queued")
        self.assertIn("Rex doesn't say", self.now("--queued", QUINCE, ok=False))
        self.assertEqual((self.told(), self.pressed()), (typed, []))

    def test_one_typed_and_not_sent_now_is_no_failure_it_would_be_sent_again(self):
        self.put("queued_two", name="on_enter")
        out = self.now("and also say NUTMEG")
        self.assertEqual(out, f"queued for {self.tid}, not sent now: another message is queued in its pane, and it "
                              "would go too")
        self.put(EMPTY)
        self.put("queued", name="on_enter")
        (self.fake / f"status_{self.blk}.json").unlink()
        self.assertIn(f"queued for {self.tid}, not sent now: Rex doesn't say", self.now(QUINCE))
        self.assertEqual(self.pressed(), [])

    def test_one_an_agent_took_isnt_said_to_be_queued_where_that_cant_be_told(self):
        (self.fake / f"status_{self.blk}.json").unlink()  # idle, on a Rex that doesn't say
        out = self.now("say LIME")
        self.assertEqual(out, f"sent to {self.tid}, and whether it's queued there isn't known: Rex doesn't say that "
                              "Claude Code runs in its pane")
        self.status()
        self.put(PERMISSION, name="on_enter")  # it took it, and is at a prompt
        self.assertIn(f"sent to {self.tid}, and whether it's queued there isn't known: it's at a prompt", self.now("x"))
        self.put("many")
        self.assertIn("isn't known: its pane doesn't show all that's queued", self.now("say LIME"))
        self.put(EMPTY)
        self.put("transcript", name="on_enter")  # ctrl+o, as it's typed
        self.assertIn("isn't known: its pane doesn't show its input box", self.now("say LIME"))
        self.assertEqual(self.pressed(), [])

    def test_a_message_the_pane_cuts_short_is_found_and_counted(self):
        self.put("clipped", name="on_enter")
        self.put("taken_in", name="on_ctrl+enter")
        self.assertEqual(self.now(LONG), f"sent to {self.tid}, and taken in now")
        self.put("clipped_then")
        self.assertIn("another message is queued", self.now("--queued", "say KIWI", ok=False))
        self.put("taken_in", name="on_ctrl+enter")
        self.assertEqual(self.now("--queued", "--others", "1", LONG), f"sent to {self.tid} now")
        self.assertEqual(len(self.pressed()), 2)

    def test_a_queued_command_is_never_sent_and_words_in_colours_are_counted(self):
        self.put("bang")
        self.assertIn("a ! command is queued there", self.now("--queued", "--others", "9", "say FIG", ok=False))
        self.put("ultrathink")
        self.assertIn("another message is queued", self.now("--queued", "ultrathink", ok=False))
        self.assertEqual(self.pressed(), [])

    def test_a_dialog_over_the_input_after_the_press_says_nothing_of_it(self):
        self.put("queued")
        self.put("Settings\n\n  Esc to close\n", name="on_ctrl+enter")
        self.assertIn("doesn't show whether it was taken in", self.now("--queued", QUINCE))

    def test_others_queued_there_go_only_when_asked(self):
        self.put("queued_two")
        self.assertIn("another message is queued", self.now("--queued", "and also say NUTMEG", ok=False))
        self.assertEqual(self.pressed(), [])
        self.put("taken_in", name="on_ctrl+enter")
        self.assertEqual(self.now("--queued", "--others", "1", "and also say NUTMEG"), f"sent to {self.tid} now")
        self.assertEqual(self.pressed(), [["ctrl+enter"]])

    def test_a_queue_that_reaches_the_top_of_the_pane_may_have_more_and_isnt_sent(self):
        queued = (SCREENS / "queued.vt").read_bytes().decode()
        self.put(queued[queued.index("\x1b[0m\x1b[38;5;7m\x1b[48;5;8m❯ also"):])
        self.assertIn("doesn't show all that's queued", self.now("--queued", "--others", "9", QUINCE, ok=False))
        self.assertEqual(self.pressed(), [])

    def test_tell_still_refuses_a_prompt_and_a_draft_before_typing(self):
        typed = self.told()
        self.put(PERMISSION)
        self.assertIn("is at a prompt: answer it first", self.now(QUINCE, ok=False))
        self.put("● Working.\n\n❯ half a message\n")
        self.assertIn("something is half-typed", self.now(QUINCE, ok=False))
        self.assertEqual((self.told(), self.pressed()), (typed, []))

    def test_a_press_rex_refuses_leaves_it_queued(self):
        self.put("queued")
        (self.fake / f"send_fails_{self.blk}").write_text("")
        self.assertIn("still queued", self.now("--queued", QUINCE, ok=False))

    def test_a_coordinators_message_is_found_with_its_prefix(self):
        queued = (SCREENS / "queued.vt").read_bytes().decode()
        self.put(queued.replace(QUINCE, f"Coordinator: {QUINCE}"), name="on_enter")
        self.put("taken_in", name="on_ctrl+enter")
        p = self.bp_in("blk1", "tell", self.tid, "--now", QUINCE)
        self.assertEqual(p.stdout, f"sent to {self.tid}, and taken in now\n")
        self.assertEqual(self.pressed(), [["ctrl+enter"]])

    def test_say_does_it_in_a_coordinators_pane(self):
        self.status("blk1")
        self.put(EMPTY, "blk1")
        self.put("queued", "blk1", "on_enter")
        self.put("taken_in", "blk1", "on_ctrl+enter")
        self.assertEqual(self.bp("say", "--now", QUINCE).stdout, "typed to c1 in proj, and taken in now\n")
        self.put("queued", "blk1")
        self.put("taken_in", "blk1", "on_ctrl+enter")
        self.assertEqual(self.bp("say", "--now", "--queued", QUINCE).stdout, "sent to c1 in proj now\n")
        self.assertEqual((self.told("blk1")[-1:], self.pressed("blk1")), ([QUINCE], [["ctrl+enter"]] * 2))
        self.put("● Working.\n\n❯ half a message\n", "blk1")
        self.assertIn("this is typed once it's empty", self.bp("say", "--now", "later").stdout)
        self.assertEqual(len(self.pressed("blk1")), 2)

    def test_its_flags_go_with_now(self):
        for flags in (["--queued"], ["--others", "1"]):
            p = self.bp("tell", self.tid, *flags, "x", ok=False)
            self.assertIn("--queued and --others go with --now", p.stderr)
        self.assertIn("--others is a number", self.now("--others", "all", "x", ok=False))


AGY_QUEUED = (SCREENS / "agy_queued.vt").read_bytes().decode().replace("Also say the word BANANA in your reply.", QUINCE)
AGY_LINE = "\x1b[90m▸ " + QUINCE


class AgySteerTest(BullpenTest):
    """Antigravity's queue, as 1.5.27 draws it: alt+m, which its line names, sends it into the
    turn that runs, once its current step ends ("Sending to agent...")."""

    def setUp(self):
        super().setUp()
        self.set_commands(worker=["agy", "--dangerously-skip-permissions"])
        self.tid = self.start_task()
        self.blk = self.block(self.tid)
        self.put("agy_working.txt")
        self.status()

    def put(self, screen, name="screen"):
        """A pane's screen, by its words or its file's name, now or once a key is pressed."""
        text = screen if "\n" in screen else (SCREENS / screen).read_bytes().decode()
        (self.fake / f"{name}_{self.blk}").write_text(text, newline="")

    pressed = SteerTest.pressed
    told = SteerTest.told
    now = SteerTest.now

    def status(self, **more):
        rec = {"state": "working", "app": "agy", "effective_app": "agy", **more}
        (self.fake / f"status_{self.blk}.json").write_text(json.dumps(rec))

    def screen(self, name):
        return (SCREENS / name).read_bytes().decode()

    def test_a_working_agent_takes_it_in_now_by_the_key_its_line_names(self):
        self.put(AGY_QUEUED, name="on_enter")
        self.put("agy_sending.vt", name="on_alt+m")
        self.assertEqual(self.now(QUINCE), f"sent to {self.tid}, and taken in now")
        self.assertEqual((self.told()[-1:], self.pressed()), ([QUINCE], [["alt+m"]]))
        self.put(AGY_QUEUED)
        self.put("agy_taken.vt", name="on_alt+m")
        self.assertEqual(self.now("--queued", QUINCE), f"sent to {self.tid} now")
        self.assertEqual(self.pressed(), [["alt+m"]] * 2)

    def test_one_of_several_lines_is_known_by_its_first(self):
        self.put("agy_queued_lines.vt")
        self.put("agy_taken.vt", name="on_alt+m")
        words = "Line one of a pasted message.\nLine two of it.\nLine three."
        self.assertEqual(self.now("--queued", words), f"sent to {self.tid} now")

    def test_never_with_something_in_the_way_or_others_unasked(self):
        two = AGY_QUEUED.replace(AGY_LINE, "\x1b[90m▸ say FIG\x1b[39m\n" + AGY_LINE)
        for screen, why in (
            ("agy_queued_draft.vt", "something is half-typed in its pane"),
            (two, "another message is queued in its pane"),
            ("agy_ask_several.vt", "it's at a prompt"),
            ("agy_working.txt", "doesn't show that as queued"),
            ("agy_taken.vt", "doesn't show that as queued"),
        ):
            self.put(screen)
            words = "First queued: say KIWI." if screen == "agy_queued_draft.vt" else QUINCE
            self.assertIn(why, self.now("--queued", words, ok=False))
        self.put(AGY_QUEUED.replace("alt+m to send", "enter to send"))
        self.assertIn("names no key for it", self.now("--queued", QUINCE, ok=False))
        self.assertEqual(self.pressed(), [])
        self.put(two)
        self.put("agy_taken.vt", name="on_alt+m")
        self.assertEqual(self.now("--queued", "--others", "1", QUINCE), f"sent to {self.tid} now")

    def test_one_still_queued_after_the_press_is_said(self):
        self.put(AGY_QUEUED)
        self.assertIn("its key was pressed, and it's still there", self.now("--queued", QUINCE))
        self.assertEqual(self.pressed(), [["alt+m"]])

    def test_an_idle_agent_takes_it_as_it_takes_any(self):
        self.status(state="idle")
        self.put(self.screen("agy_taken.vt").replace("esc to cancel", "? for shortcuts"))
        self.assertEqual(self.now("Do this"), f"sent to {self.tid}")
        self.assertEqual(self.pressed(), [])

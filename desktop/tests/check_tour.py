"""bullpen desktop's tour, checked headless against the stand-in (standin.py), as check.py checks
the rest: OR-15's tour (in review), stepped, commented on and sent; MP-3's (ready, stale), to its
end and accepted; OR-20's (with `--calm`), written once and failing, then written again. Called
from check.py, which builds nothing: build first.
"""

import json

from headless import by_key, check, label_of, own_standin, posted, run, text_of, texts, under

def at_marks(trees, marks):
    at = dict(zip(marks + ["last"], trees))
    return at, {m: by_key(t) for m, t in at.items()}


def words(tree, key):
    return [e.get("text") for e in under(tree, key) if e.get("text")]


def touring(tmp):
    port, log, standin = own_standin(tmp, "touring")
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/OR-15", "wait_s": 5},
        {"t": 1.4, "type": "mark", "name": "review"},
        {"t": 1.5, "type": "key", "name": "Escape"},
        {"t": 1.55, "type": "key", "name": "Escape"},
        {"t": 1.6, "type": "key", "name": "g"},
        {"t": 2.8, "type": "mark", "name": "opened"},
        {"t": 2.9, "type": "key", "name": "a"},
        {"t": 3.0, "type": "key", "name": "j"},
        {"t": 3.4, "type": "mark", "name": "three"},
        {"t": 3.5, "type": "key", "name": "k"},
        {"t": 3.6, "type": "key", "name": "ArrowLeft"},
        {"t": 4.1, "type": "mark", "name": "one"},
        {"t": 4.2, "type": "key", "name": "c"},
        {"t": 4.4, "type": "type", "text": "Line 12 should log it"},
        {"t": 5.8, "type": "key", "name": "Enter", "shift": True},
        {"t": 6.0, "type": "type", "text": "and say why"},
        {"t": 6.9, "type": "mark", "name": "typing"},
        {"t": 7.0, "type": "key", "name": "Enter"},
        {"t": 7.8, "type": "mark", "name": "added"},
        {"t": 7.9, "type": "key", "name": "c"},
        {"t": 8.0, "type": "type", "text": "never mind"},
        {"t": 8.6, "type": "key", "name": "Escape"},
        {"t": 8.9, "type": "mark", "name": "cancelled"},
        {"t": 9.0, "type": "tap", "key": "tour/uncomment/2"},
        {"t": 9.7, "type": "mark", "name": "removed"},
        {"t": 9.8, "type": "tap", "key": "tour/mark/3"},
        {"t": 10.1, "type": "tap", "key": "tour/next"},
        {"t": 10.6, "type": "mark", "name": "end"},
        {"t": 10.7, "type": "tap", "key": "tour/tick/1"},
        {"t": 11.0, "type": "mark", "name": "ticked"},
        {"t": 11.1, "type": "tap", "key": "tour/ask/3"},
        {"t": 11.8, "type": "mark", "name": "asked"},
        {"t": 11.9, "type": "tap", "key": "tour/to/1"},
        {"t": 12.3, "type": "mark", "name": "back"},
        {"t": 12.4, "type": "key", "name": "Escape"},
        {"t": 12.8, "type": "mark", "name": "closed"},
        {"t": 12.9, "type": "tap", "key": "strip/tour"},
        {"t": 13.9, "type": "mark", "name": "again"},
        {"t": 14.0, "type": "tap", "key": "tour/close"},
    ]
    marks = ["review", "opened", "three", "one", "typing", "added", "cancelled", "removed", "end", "ticked", "asked", "back",
             "closed", "again"]
    try:
        at, keys = at_marks(run(port, tmp, "touring", events, "light", marks, settings="touring"), marks)
        sent = run(port, tmp, "sending_tour", [
            {"t": 0.5, "type": "tap", "key": "row/orchard/OR-15", "wait_s": 5},
            {"t": 1.4, "type": "tap", "key": "strip/tour"},
            {"t": 2.3, "type": "tap", "key": "tour/next"},
            {"t": 2.6, "type": "tap", "key": "tour/next"},
            {"t": 2.9, "type": "tap", "key": "tour/next"},
            {"t": 3.4, "type": "mark", "name": "end"},
            {"t": 3.5, "type": "tap", "key": "tour/send"},
            {"t": 3.8, "type": "mark", "name": "sending"},
            {"t": 5.6, "type": "mark", "name": "sent"},
        ], "light", ["end", "sending"], settings="touring")
        ready(port, tmp)
    finally:
        standin.kill()
        standin.wait()
        log.close()
    r = keys["review"]
    check("a task in review has Tour after Diff, and no Accept", label_of(at["review"], "strip/tour") == "Tour"
          and r["strip/diff"]["rect"][0] < r["strip/tour"]["rect"][0] and "strip/accept" not in r)
    o = keys["opened"]
    check("g opens its tour in the chat's place, at the step it was left on",
          "tour" in o and "head/under" not in o and "say" not in o and o["tour"]["rect"][2] == o["main"]["rect"][2]
          and text_of(at["opened"], "tour/title") == "Name the orchard's rows" and text_of(at["opened"], "tour/where") == "Tour, step 2 of 3"
          and "OR-15" in words(at["opened"], "tour/head"))
    check("a mark for each step: seen, here and not yet, here the accent",
          ["(seen)" in o[f"tour/mark/{n}"]["label"] for n in (1, 2, 3)] == [True, False, False]
          and [under(at["opened"], f"tour/mark/{n}")[1]["fill"] for n in (1, 2, 3)] == ["#56615bff", "#2f62a8ff", "#cfd5cdff"])
    check("a step has its title, its note as Markdown, its drafts with Remove, and its code beside them",
          text_of(at["opened"], "tour/step/title") == "The gate opens wider"
          and any("OPEN" in w and w.endswith("is 2 now.") for w in words(at["opened"], "tour/step/note"))
          and words(at["opened"], "tour/draft/1") == ["Why two and not three?", "Remove"] and "tour/check" not in o
          and o["tour/codebox"]["rect"][0] > o["tour/note"]["rect"][0] + o["tour/note"]["rect"][2] - 1
          and "pub const OPEN: u8 = 2;" in words(at["opened"], "tour/code") and o["tour/code"]["focused"])
    check("its foot has Back, Comment and Next naming the next step",
          {"tour/back", "tour/comment"} <= set(o) and label_of(at["opened"], "tour/next") == "Next: Notes for the night")
    check("a does nothing in the tour", "confirm" not in keys["three"])
    t = keys["three"]
    check("j goes to the next step, whose code was read ahead, its check in an amber box",
          text_of(at["three"], "tour/where") == "Tour, step 3 of 3" and t["tour/check"]["fill"] == "#fff3dcff"
          and "Read the notes before accepting." in words(at["three"], "tour/check") and "Not tracked yet." in words(at["three"], "tour/code")
          and label_of(at["three"], "tour/next") == "Next: the end" and t["tour/code"]["focused"])
    one = keys["one"]
    check("k and ← go back; the first step can't go further back, and the keyboard stays on the code",
          text_of(at["one"], "tour/where") == "Tour, step 1 of 3" and not one["tour/back"].get("focusable")
          and ["(seen)" in one[f"tour/mark/{n}"]["label"] for n in (1, 2, 3)] == [False, True, True] and one["tour/code"]["focused"])
    check("its code is the diff drawer's: numbered, on green and red, a long line on one line",
          one["code/0/0/2"]["fill"] == "#e2f2e7ff" and one["code/0/0/1"]["fill"] == "#fde8e3ff"
          and words(at["one"], "code/0/0/2") == ["11", "+", "    self.at += self.step;"]
          and [e for e in under(at["one"], "code/0/0/3") if e.get("key") == "text"][0]["rect"][3] == 20)
    check("c opens a box under the note, with the keyboard; ⇧⏎ is a new line",
          keys["typing"]["tour/say"]["focused"] and text_of(at["typing"], "tour/say") == "Line 12 should log it\nand say why"
          and keys["typing"]["tour/saybox"]["rect"][1] > keys["typing"]["tour/check"]["rect"][1])
    added = keys["added"]
    check("⏎ adds it as a draft on the step, and the box goes",
          "tour/saybox" not in added and words(at["added"], "tour/draft/2")[0] == "Line 12 should log it\nand say why")
    check("Esc drops a comment being written, and the tour stays",
          "tour/saybox" not in keys["cancelled"] and "tour" in keys["cancelled"] and keys["cancelled"]["tour/code"]["focused"])
    check("Remove removes a draft", "tour/draft/2" not in keys["removed"])
    e = keys["end"]
    check("the end: each check as a tick list with its step and Ask the worker, then the comments and Send comments",
          text_of(at["end"], "tour/where") == "Tour, the end" and text_of(at["end"], "tour/end/title") == "That's the whole change"
          and [k for k in e if k.startswith("tour/tick/")] == ["tour/tick/1", "tour/tick/3"]
          and label_of(at["end"], "tour/to/3") == "Step 3: Notes for the night" and label_of(at["end"], "tour/ask/1") == "Ask the worker"
          and words(at["end"], "tour/all")[:3] == ["Your comments", "Step 2: The gate opens wider", "Why two and not three?"]
          and label_of(at["end"], "tour/send") == "Send comments" and "tour/accept" not in e
          and "tour/next" not in e and "tour/comment" not in e and "tour/back" in e)
    tk = keys["ticked"]
    check("a tick ticks it", "✓" in words(at["ticked"], "tour/tick/1") and tk["tour/check/1"]["fill"].startswith("#f0f2ee")
          and "✓" not in words(at["end"], "tour/tick/1") and tk["tour/tick/1"]["role"] == "checkbox")
    check("Ask the worker adds a draft on its step asking for it, and says Asked",
          label_of(at["asked"], "tour/ask/3") == "Asked" and not keys["asked"]["tour/ask/3"].get("focusable")
          and "Before this is accepted, please check: Read the notes before accepting." in words(at["asked"], "tour/all"))
    check("a check's step, pressed, goes there", text_of(at["back"], "tour/where") == "Tour, step 1 of 3")
    check("Esc goes back to the chat, the keyboard nowhere as when it opened, not in the message box",
          "tour" not in keys["closed"] and "head/under" in keys["closed"] and not any(e.get("focused") for e in keys["closed"].values()))
    check("opened again, it's where it was left", text_of(at["again"], "tour/where") == "Tour, step 1 of 3")
    check("the back arrow goes back to the chat, the keyboard on Tour", "tour" not in keys["last"] and keys["last"]["strip/tour"]["focused"])
    kept = json.loads((tmp / "settings" / "touring" / "bullpen-desktop" / "settings.json").read_text())
    s_end, sending, s_sent = [by_key(x) for x in sent]
    check("ticks are kept per tour, and read back at the next start",
          kept.get("tour_ticks") == [["orchard/OR-15 abc123", [1]]] and "✓" in words(sent[0], "tour/tick/1"))
    check("Send comments says so while it runs, and nothing can be pressed",
          label_of(sent[1], "tour/send") == "Send comments" and not sending["tour/send"].get("focusable"))
    check("sent, it goes back to the chat, which says so, the task working again",
          "tour" not in s_sent and s_sent["toast"]["label"] == "Sent 2 comments to OR-15's worker." and "strip" not in s_sent)
    posts = [(p["path"].rsplit("/", 1)[1], p["body"]) for p in posted((tmp / "touring.log").read_text().splitlines())]
    places = [b["step"] for a, b in posts if a == "place"]
    check("each move posts its place, opening too", places[:7] == [2, 3, 2, 1, 3, 4, 1])
    check("the comments and Ask are posted as the page posts them, Remove and Send too",
          [p for p in posts if p[0] != "place"][:4] == [
              ("comment", {"step": 1, "text": "Line 12 should log it\nand say why"}), ("uncomment", {"n": 2}),
              ("comment", {"step": 3, "text": "Before this is accepted, please check: Read the notes before accepting."}),
              ("send", {})] and len([p for p in posts if p[0] == "comment"]) == 2)
    heard = (tmp / "touring.log").read_text()
    reads = [heard.count(f"GET /api/tour/orchard/OR-15?step={n}\n") for n in (1, 2, 3)]
    check("each opening reads the tour, then each step's code once, the next one's ahead",
          heard.count("GET /api/tour/orchard/OR-15\n") >= 3 and reads == [3, 3, 2])


def ready(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/millpond/MP-3", "wait_s": 5},
        {"t": 1.4, "type": "mark", "name": "ready"},
        {"t": 1.5, "type": "tap", "key": "strip/tour"},
        {"t": 2.4, "type": "mark", "name": "stale"},
        {"t": 2.5, "type": "key", "name": "ArrowRight"},
        {"t": 2.9, "type": "mark", "name": "gone"},
        {"t": 3.0, "type": "key", "name": "ArrowRight"},
        {"t": 3.4, "type": "mark", "name": "end"},
        {"t": 3.5, "type": "tap", "key": "tour/accept"},
        {"t": 3.9, "type": "mark", "name": "asked"},
        {"t": 4.0, "type": "tap", "key": "confirm/no"},
        {"t": 4.3, "type": "mark", "name": "cancelled"},
        {"t": 4.4, "type": "tap", "key": "tour/accept"},
        {"t": 4.8, "type": "tap", "key": "confirm/yes"},
        {"t": 5.2, "type": "mark", "name": "accepting"},
    ]
    marks = ["ready", "stale", "gone", "end", "asked", "cancelled", "accepting"]
    at, keys = at_marks(run(port, tmp, "tour_ready", events, "light", marks), marks)
    r = keys["ready"]
    check("a ready task has Diff, Tour and Accept, in that order",
          r["strip/diff"]["rect"][0] < r["strip/tour"]["rect"][0] < r["strip/accept"]["rect"][0])
    check("a stale tour says so over its steps, which still step",
          text_of(at["stale"], "tour/stale") == "This tour is of older code: the code changed since: 2 new commits."
          and text_of(at["stale"], "tour/where") == "Tour, step 1 of 2")
    check("→ steps; a step whose code isn't there says so", text_of(at["gone"], "tour/code/note") == "No code: its worktree is gone.")
    check("with no comments, the end has Accept, saying it asks first",
          label_of(at["end"], "tour/accept") == "Accept" and "tour/send" not in keys["end"]
          and text_of(at["end"], "tour/end/said") == "Accept merges MP-3, asking first." and "tour/none" in keys["end"])
    check("Accept asks first, as the strip's does, under the tour's top",
          text_of(at["asked"], "confirm/ask") == "MP-3: Checks failing. Accept and merge anyway?"
          and keys["asked"]["confirm"]["rect"][1] >= keys["asked"]["tour/head"]["rect"][1] + keys["asked"]["tour/head"]["rect"][3])
    check("Cancel puts it away, the keyboard back on Accept", "confirm" not in keys["cancelled"]
          and keys["cancelled"]["tour/accept"]["focused"] and "tour" in keys["cancelled"])
    a = keys["accepting"]
    check("yes accepts it and goes back to the chat", "tour" not in a and (
          a.get("strip/accept", {}).get("label") == "Accepting…" or a.get("toast", {}).get("label") == "Accepted MP-3."))


def tour_dark(tmp):
    port, log, standin = own_standin(tmp, "tour_dark")
    events = [
        {"t": 0.5, "type": "tap", "key": "row/millpond/MP-3", "wait_s": 5},
        {"t": 1.4, "type": "tap", "key": "strip/tour"},
        {"t": 2.4, "type": "mark", "name": "open"},
    ]
    try:
        o, _ = [by_key(t) for t in run(port, tmp, "tour_dark", events, "dark", ["open"], size="800x700")]
    finally:
        standin.kill()
        standin.wait()
        log.close()
    note, code = o["tour/note"]["rect"], o["tour/codebox"]["rect"]
    check("in a narrow window its code is under the note", code[1] >= note[1] + note[3] - 0.5 and code[0] == note[0] == o["main"]["rect"][0])
    check("dark, its check's box is themes.css's amber", o["tour/check"]["fill"] == "#3a2d14ff" and o["tour"]["fill"] == "#161a18ff")


def writing(tmp):
    port, log, standin = own_standin(tmp, "writing", "--calm")
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/OR-21", "wait_s": 5},
        {"t": 1.3, "type": "mark", "name": "finished"},
        {"t": 1.4, "type": "tap", "key": "row/orchard/OR-20", "wait_s": 5},
        {"t": 2.2, "type": "tap", "key": "strip/tour"},
        {"t": 2.6, "type": "mark", "name": "writing"},
        {"t": 5.0, "type": "mark", "name": "failed"},
        {"t": 5.1, "type": "key", "name": "Escape"},
        {"t": 5.3, "type": "tap", "key": "strip/tour"},
        {"t": 5.7, "type": "mark", "name": "again"},
        {"t": 8.4, "type": "mark", "name": "last"},
    ]
    marks = ["finished", "writing", "failed", "again"]
    try:
        at, keys = at_marks(run(port, tmp, "writing", events, "light", marks), marks)
    finally:
        standin.kill()
        standin.wait()
        log.close()
    check("a finished task has no Tour", "strip/tour" not in keys["finished"] and "strip/accept" in keys["finished"])
    check("with no tour, Tour starts writing one and says so",
          words(at["writing"], "tour/writing") == ["A tour is being written. It opens here once it's written."]
          and text_of(at["writing"], "tour/where") == "Tour")
    check("one that fails says why", text_of(at["failed"], "tour/failed") == "Its tour failed: the agent's answer wasn't a tour.")
    check("Tour again writes another", "tour/writing" in keys["again"])
    check("once the snapshot says it's written, it opens", text_of(at["last"], "tour/where") == "Tour, step 1 of 2"
          and text_of(at["last"], "tour/step/title") == "Baskets are counted")
    posts = [p["path"] for p in posted((tmp / "writing.log").read_text().splitlines())]
    check("writing it is a tour, each time", posts[:2] == ["/api/act/orchard/OR-20/tour"] * 2)

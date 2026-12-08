"""A working task's sub-agents in the sidebar, checked headless against the stand-in's
`--agents` (check.py runs these): the badge in OR-12's age slot, the lines it opens and closes
(by a press, and at once by Enter and Space), the card after the pointer rests 400 ms on it, at once when
the pointer comes back within 300 ms, its time counting on, Esc, and what a sub-agent starting
or ending does: the count changes, nothing opens by itself, and with none the badge goes.
"""

import re

from headless import by_key, check, own_standin, run, under

ROW = "row/orchard/OR-12"
BADGE = "agents/orchard/OR-12"
PILL = "agents/pill/orchard/OR-12"
LINES = "agents/lines/orchard/OR-12"
THEMES = {"light": {"hover": "#e6eae4ff", "raised": "#ffffffff"}, "dark": {"hover": "#272e2aff", "raised": "#232925ff"}}


def at(t, kind, **more):
    return {"t": t, "type": kind, **more}


def trees(tmp, name, theme, events):
    marks = [e["name"] for e in events if e["type"] == "mark"]
    port, log, standin = own_standin(tmp, name, "--agents")
    try:
        found = run(port, tmp, name, events + [at(events[-1]["t"] + 0.1, "mark", name="last")], theme, marks)
    finally:
        standin.kill()
        standin.wait()
        log.close()
    return dict(zip(marks, found))


def lines(tree):
    rows = [e for e in under(tree, LINES) if (e.get("key") or "").startswith("agents/line/")] if LINES in by_key(tree) else []
    return [[e["text"] for e in under(tree, f"agents/line/{r['key'].rsplit('/', 1)[1]}") if e.get("text")] for r in rows]


def badge_of(tree):
    b = by_key(tree).get(BADGE)
    return b and (by_key(tree)["agents/count"]["text"], b["label"])


def card_of(tree):
    keys = by_key(tree)
    if "agents/card" not in keys:
        return None
    return [keys["agents/card/head"]["text"]] + [[e["text"] for e in under(tree, f"agents/card/{a}") if e.get("text")] for a in ("t1", "t2")
                                                 if f"agents/card/{a}" in keys]


def agents(tmp):
    t = trees(tmp, "agents", "light", [
        at(1.5, "mark", name="badge"),
        at(1.6, "tap", key=BADGE),
        at(2.0, "mark", name="open"),
        at(2.1, "tap", key=BADGE),
        at(2.5, "mark", name="shut"),
        at(2.6, "move", key="row/orchard/OR-15"),
        at(3.0, "move", key=PILL),
        at(3.2, "mark", name="wait"),
        at(3.6, "mark", name="card"),
        at(3.7, "move", key="row/orchard/OR-15"),
        at(3.85, "move", key=PILL),
        at(3.9, "mark", name="near"),
        at(4.0, "move", key="row/orchard/OR-15"),
        at(4.3, "mark", name="gone"),
        at(4.4, "move", key=PILL),
        at(4.92, "mark", name="counting"),
        at(6.02, "mark", name="counted"),
        at(6.05, "key", name="Escape"),
        at(6.1, "mark", name="esc"),
        at(6.25, "tap", key=BADGE),
        at(6.6, "mark", name="pressed"),
        at(6.7, "key", name="Enter"),
        at(6.75, "mark", name="enter"),
        at(6.9, "key", name=" "),
        at(7.2, "mark", name="open2"),
        at(8.8, "mark", name="one"),
        at(11.8, "mark", name="none"),
        at(13.8, "mark", name="again"),
    ])
    first = t["badge"]
    keys = by_key(first)
    row, pill = keys[ROW]["rect"], keys[PILL]["rect"]
    title = [e for e in under(first, ROW) if e.get("key") == "row:title"][0]["rect"]
    check("a working task with sub-agents has a badge with their count in its age's place",
          badge_of(first) == ("2 agents", "2 agents running: show them")
          and not [e for e in under(first, ROW) if e.get("key") == "row:age"])
    check("no other task has one",
          [e["key"] for e in first["elements"] if e.get("role") == "button" and (e.get("key") or "").startswith("agents/")] == [BADGE])
    check("its pill is in its row, on the title's first line, clear of the title, which keeps the age slot's width",
          row[1] <= pill[1] and pill[1] + pill[3] <= row[1] + row[3] and pill[0] + pill[2] <= row[0] + row[2] - 9.5
          and abs(pill[1] + pill[3] / 2 - (title[1] + 9.25)) <= 1.5 and title[0] + title[2] <= row[0] + row[2] - 10 - 74 - 8 + 0.5
          and keys[PILL].get("fill") == THEMES["light"]["hover"])
    check("pressed, it opens a line a sub-agent under the task: its role, what it does now and how long it has run",
          lines(t["open"]) == [["Provider", "editing model.rs", "2m"], ["Tools", "running clippy", "1m"]]
          and by_key(t["open"])[BADGE]["label"] == "2 agents running: hide them" and by_key(t["open"])[BADGE].get("expanded") is True
          and by_key(t["open"])[LINES]["rect"][1] >= row[1] + row[3] - 0.5)
    within = by_key(t["open"])[LINES]["rect"]
    check("its lines are indented under the task, inside the sidebar's row",
          within[0] >= row[0] + 16 and within[0] + within[2] <= row[0] + row[2] - 9.5)
    check("pressing it opens no chat", "head/under" not in by_key(t["open"]))
    check("pressed again, they close", lines(t["shut"]) == [] and badge_of(t["shut"])[1] == "2 agents running: show them")
    check("the pointer resting on it shows no card before 400 ms", card_of(t["wait"]) is None)
    card = card_of(t["card"])
    ran = re.compile(r"^\d+ min( \d+ s)?$")
    check("after 400 ms its card shows: the count, the task and how long it has worked, then a line a sub-agent",
          card is not None and card[0] == "2 agents on OR-12 · working 18m"
          and [c[:2] for c in card[1:]] == [["Provider", "editing model.rs"], ["Tools", "running clippy"]]
          and all(ran.match(c[2]) for c in card[1:]))
    box, pill2 = by_key(t["card"])["agents/card"], by_key(t["card"])[PILL]["rect"]
    check("it sits 6 pt under the pill, centred on it, on the raised colour",
          abs(box["rect"][1] - (pill2[1] + pill2[3] + 6)) <= 1 and abs(box["rect"][0] + box["rect"][2] / 2 - (pill2[0] + pill2[2] / 2)) <= 1
          and box.get("fill") == THEMES["light"]["raised"] and box["rect"][2] == 300)
    check("back on the badge within 300 ms of it going, it shows at once", card_of(t["near"]) is not None)
    check("the pointer leaving puts it away", card_of(t["gone"]) is None)
    a, b = card_of(t["counting"]), card_of(t["counted"])
    check("while it shows each sub-agent's time counts on", a is not None and b is not None and a[1][2] != b[1][2])
    check("Esc puts it away", card_of(t["esc"]) is None)
    check("pressed, the badge has the keyboard, and Enter closes its lines at once",
          lines(t["pressed"]) != [] and by_key(t["pressed"])[BADGE].get("focused") is True and lines(t["enter"]) == []
          and not [e for e in t["enter"]["elements"] if e.get("exiting") and (e.get("key") or "").startswith("agents/")])
    check("Space opens them again", lines(t["open2"]) != [] and badge_of(t["open2"])[1].endswith("hide them"))
    check("one ending takes its line and the count goes down, the rest staying open",
          badge_of(t["one"]) == ("1 agent", "1 agent running: hide them") and lines(t["one"]) == [["Tools", "running clippy", "1m"]])
    none = by_key(t["none"])
    check("with the last gone its lines and the badge go, and its age is back",
          BADGE not in none and LINES not in none
          and [e.get("text") for e in under(t["none"], ROW) if e.get("key") == "row:age"] == ["18m"])
    check("the next one to start has the badge again, closed: nothing opens by itself",
          badge_of(t["again"]) == ("1 agent", "1 agent running: show them") and lines(t["again"]) == [])
    dark(tmp)


def dark(tmp):
    t = trees(tmp, "agents_dark", "dark", [
        at(1.0, "move", key=PILL),
        at(1.6, "mark", name="card"),
        at(1.7, "tap", key="row/orchard/OR-15", wait_s=5),
        at(2.5, "tap", key="strip/diff"),
        at(3.0, "move", key=PILL),
        at(3.6, "mark", name="drawer"),
        at(3.7, "key", name="Escape"),
        at(3.9, "mark", name="closed"),
    ])
    keys = by_key(t["card"])
    check("with the diff open the card still shows, and Esc puts it away as it closes the diff",
          "drawer" in by_key(t["drawer"]) and card_of(t["drawer"]) is not None
          and "drawer" not in by_key(t["closed"]) and card_of(t["closed"]) is None)
    check("dark: the pill on the hover fill, the card on the raised colour",
          keys[PILL].get("fill") == THEMES["dark"]["hover"] and keys.get("agents/card", {}).get("fill") == THEMES["dark"]["raised"])

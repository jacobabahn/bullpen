"""bullpen desktop's keys, checked headless against the stand-in (check.py runs these): ⌘K and
its search, groups, first row, choosing and Esc; the sidebar's j k h l, arrows, Home, End and
⏎; n, i, ? and the list of keys; and the rules: letters in a text field or with a modifier, a
held key, what's on top, y under a changed question, Drop anyway, and where the keyboard goes
back to, and where it goes when its row goes.
"""

from headless import by_key, check, label_of, own_standin, posted, run, text_of, texts, under

HOVER = "#e6eae4ff"


def key(t, name, **more):
    return {"t": t, "type": "key", "name": name, **more}


def mark(t, name):
    return {"t": t, "type": "mark", "name": name}


def trees_of(tmp, name, events, more=()):
    port, log, standin = own_standin(tmp, name, *more)
    marks = [e["name"] for e in events if e["type"] == "mark"]
    try:
        trees = run(port, tmp, name, events + [mark(events[-1]["t"] + 0.1, "last")], "light", marks)
    finally:
        standin.kill()
        standin.wait()
        log.close()
    posts = [(p["path"], p["body"]) for p in posted((tmp / f"{name}.log").read_text().splitlines())]
    return dict(zip(marks, trees)), posts


def focus(tree):
    return [e["key"] for e in tree["elements"] if e.get("focused") and e.get("key")]


def lit(e):
    """Whether a row is highlighted: the hover colour, all but faded in."""
    fill = e.get("fill") or "#00000000"
    return fill[:7] == HOVER[:7] and int(fill[7:9], 16) > 0xe0


def picks(tree):
    return [e for e in tree["elements"] if (e.get("key") or "").startswith("jump/pick/") and not e.get("exiting")]


def jumping(tmp):
    events = [
        key(0.8, "k", ctrl=True),
        mark(1.2, "open"),
        {"t": 1.3, "type": "type", "text": "lamp"},
        mark(1.8, "search"),
        key(1.85, "ArrowDown"),
        mark(2.15, "down"),
        key(2.2, "Enter"),
        mark(3.2, "chose"),
        {"t": 3.3, "type": "tap", "key": "say"},
        {"t": 3.4, "type": "type", "text": "hi"},
        key(3.8, "k", ctrl=True),
        mark(4.0, "overbox"),
        key(4.1, "Escape"),
        mark(4.3, "frombox"),
        {"t": 4.4, "type": "tap", "key": "side/jump"},
        mark(4.6, "byjumpbox"),
        key(4.7, "k", ctrl=True),
        mark(4.9, "toggled"),
        key(5.0, "k", ctrl=True),
        {"t": 5.1, "type": "type", "text": "zzzd"},
        mark(5.6, "none"),
        key(5.7, "Escape"),
        key(5.75, "k", ctrl=True),
        {"t": 5.8, "type": "type", "text": "count"},
        mark(6.4, "count"),
        key(6.5, "Enter"),
        mark(7.4, "done"),
        key(7.5, "j"),
        key(7.6, "k", ctrl=True),
        key(7.8, "Escape"),
        mark(8.0, "back"),
        key(8.1, "k", ctrl=True),
        {"t": 8.3, "type": "tap", "x": 590, "y": 740},
        mark(8.5, "veil"),
    ]
    at, posts = trees_of(tmp, "jumping", events)
    k = {m: by_key(t) for m, t in at.items()}
    heads = [e["text"] for e in under(at["open"], "jump/list") if e.get("text") in ("Go", "Needs you", "Active", "Done")]
    first = picks(at["open"])[0]
    check("⌘K opens Jump to, the keyboard in its search", "jump" in k["open"] and focus(at["open"]) == ["jump/in"])
    check("its rows are in the server's groups, the next that needs you first, highlighted",
          heads == ["Go", "Needs you", "Active", "Done"] and first["label"].startswith("n The next that needs you: LR-4")
          and lit(first))
    check("it finds rows by ID, title or repository, in their groups",
          [p["label"] for p in picks(at["search"])] == ["LR-4 Dim the lamps by the minute", "LR-5 Light the lamps at dusk"]
          and "Go" not in texts(at["search"]) and {"Needs you", "Active"} <= set(texts(at["search"])))
    down = picks(at["down"])
    check("↓ highlights the next row", lit(down[1]) and not lit(down[0]))
    check("⏎ opens the row highlighted and closes it, the keyboard nowhere",
          "jump" not in k["chose"] and text_of(at["chose"], "head/under").startswith("LR-5 ·") and focus(at["chose"]) == [])
    check("⌘K opens from the message box too", "jump" in k["overbox"])
    check("Esc closes it, and the keyboard doesn't go back to a text field",
          "jump" not in k["frombox"] and focus(at["frombox"]) == [] and text_of(at["frombox"], "say") == "hi")
    check("the sidebar's Jump to… box opens it, and ⌘K again closes it", "jump" in k["byjumpbox"] and "jump" not in k["toggled"])
    check("while it's open, letters are typed in its search and nothing else takes them",
          text_of(at["none"], "jump/in") == "zzzd" and text_of(at["none"], "jump/none") == "Nothing open or closed lately matches “zzzd”."
          and "confirm" not in k["none"])
    check("a closed task is found under Done", "Done" in texts(at["count"])
          and [p["label"] for p in picks(at["count"])] == ["OR-9 Count the crates"])
    check("going to a closed row opens it and the Done it's in",
          text_of(at["done"], "head/under").startswith("OR-9 ·") and "row/orchard/OR-9" in k["done"])
    check("closed with Esc, ⌘K gives the keyboard back to the row that had it",
          "jump" not in k["back"] and len(focus(at["back"])) == 1 and focus(at["back"])[0].startswith("row/"))
    check("a press outside it closes it, the keyboard back where it was",
          "jump" not in k["veil"] and focus(at["veil"]) == focus(at["back"]))
    check("⌘K posts nothing", posts == [])


def sidebar_keys(tmp):
    events = [
        key(0.8, "j"),
        mark(0.9, "j1"),
        key(1.0, "j"),
        key(1.05, "j", repeat=True),
        mark(1.2, "held"),
        key(1.3, "k"),
        mark(1.4, "k"),
        key(1.5, "h"),
        mark(1.6, "h"),
        key(1.7, "h"),
        mark(1.8, "closed"),
        key(1.9, "l"),
        mark(2.0, "opened"),
        key(2.1, "l"),
        mark(2.2, "l"),
        key(2.3, "ArrowDown"),
        mark(2.4, "down"),
        key(2.5, "End"),
        mark(2.6, "end"),
        key(2.7, "ArrowRight"),
        mark(2.8, "quiet"),
        key(2.9, "Home"),
        mark(3.0, "home"),
        key(3.1, "ArrowDown"),
        key(3.2, "Enter"),
        mark(4.0, "enter"),
        key(4.1, "n"),
        key(4.15, "n", repeat=True),
        mark(4.9, "n"),
        key(5.0, "i"),
        {"t": 5.1, "type": "type", "text": "jk?"},
        mark(5.4, "typing"),
        key(5.5, "Escape"),
        mark(5.6, "left"),
        key(5.7, "?"),
        mark(5.8, "list"),
        key(5.9, "j"),
        mark(6.0, "listj"),
        key(6.1, "?"),
        key(6.15, "?", repeat=True),
        mark(6.3, "listclosed"),
        {"t": 6.4, "type": "tap", "key": "side/help"},
        mark(6.5, "help"),
        key(6.6, "Escape"),
        mark(6.7, "helpback"),
        key(6.8, "n"),
        mark(7.8, "mp3"),
        key(7.9, "a", alt=True),
        key(8.0, "a", ctrl=True),
        key(8.1, "a", repeat=True),
        mark(8.3, "mods"),
        key(8.4, "a"),
        mark(8.6, "asked"),
        key(8.7, "v"),
        key(8.75, "j"),
        mark(8.9, "underq"),
        key(9.0, "k", ctrl=True),
        key(9.2, "Escape"),
        key(9.25, "y"),
        mark(9.5, "soon"),
        key(10.4, "y"),
        mark(10.5, "yes"),
    ]
    at, posts = trees_of(tmp, "sidebar", events)
    k = {m: by_key(t) for m, t in at.items()}
    check("j with nothing open highlights the sidebar's first row, opening nothing",
          focus(at["j1"]) == ["row/orchard/c1"] and "head/under" not in k["j1"])
    check("j goes on while held", focus(at["held"]) == ["row/orchard/OR-16"])
    check("k goes back", focus(at["k"]) == ["row/orchard/OR-14"])
    check("h from a task goes to its section's header", focus(at["h"]) == ["row/orchard/c1"] and "side/nest0" in k["h"])
    check("h on the header closes its section, l opens it and then goes to its first task",
          "side/nest0" not in k["closed"] and focus(at["closed"]) == ["row/orchard/c1"]
          and "side/nest0" in k["opened"] and focus(at["l"]) == ["row/orchard/OR-14"])
    check("↓ once in the sidebar goes down it, End to its last, → opens Quiet, Home to its first",
          focus(at["down"]) == ["row/orchard/OR-16"] and focus(at["end"]) == ["side/quiet"]
          and "row/oldmill/c6" in k["quiet"] and focus(at["home"]) == ["row/orchard/c1"])
    check("⏎ opens the row highlighted, the keyboard staying on it",
          text_of(at["enter"], "head/under").startswith("OR-14 ·") and focus(at["enter"]) == ["row/orchard/OR-14"])
    check("n opens the next that needs you, once while held", text_of(at["n"], "head/under").startswith("OR-16 ·"))
    check("i puts the keyboard in the message box, where letters are typed",
          focus(at["typing"]) == ["say"] and text_of(at["typing"], "say") == "jk?" and "keys" not in k["typing"])
    check("Esc leaves the box", focus(at["left"]) == [])
    check("? lists the keys, saying there's no t, the keyboard on its ✕", "keys" in k["list"] and focus(at["list"]) == ["keys/close"]
          and "no t" in (text_of(at["list"], "keys/theme") or "") and label_of(at["list"], "keys/j k").startswith("j k:"))
    check("under the list a letter does nothing", "keys" in k["listj"] and focus(at["listj"]) == ["keys/close"])
    check("? again puts it away, and held it doesn't open it again", "keys" not in k["listclosed"])
    check("the sidebar's ? button lists them, and Esc gives the keyboard back to it",
          "keys" in k["help"] and "keys" not in k["helpback"] and focus(at["helpback"]) == ["side/help"])
    check("a does nothing with alt or ctrl held, or as a held key's repeat",
          text_of(at["mp3"], "head/under").startswith("MP-3 ·") and "confirm" not in k["mods"])
    check("a asks to accept the task that's open", focus(at["asked"]) == ["confirm/yes"]
          and text_of(at["asked"], "confirm/ask").startswith("MP-3: Checks failing"))
    check("under a question v and j do nothing", "drawer" not in k["underq"] and focus(at["underq"]) == ["confirm/yes"])
    check("a question ⌘K was over takes no y for a second, the keyboard back on its yes",
          "confirm" in k["soon"] and focus(at["soon"]) == ["confirm/yes"])
    check("then y accepts, and the keyboard goes back to what had it, not the message box",
          "confirm" not in k["yes"] and label_of(at["yes"], "strip/accept") == "Accepting…" and focus(at["yes"]) == ["side/help"])
    check("the keys posted one accept", posts == [("/api/act/millpond/MP-3/accept", {})])


def question_keys(tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/lanternroom/LR-5", "wait_s": 5},
        key(0.9, "Escape"),
        key(1.0, "d"),
        mark(1.2, "asked"),
        mark(2.6, "changed"),
        key(4.0, "y"),
        mark(5.6, "anyway"),
        key(6.8, "y"),
        mark(7.0, "nokey"),
        key(7.1, "Escape"),
        {"t": 7.3, "type": "tap", "key": "row/millpond/MP-3", "wait_s": 5},
        key(8.2, "Escape"),
        key(8.3, "v"),
        key(8.5, "a"),
        key(8.55, "j"),
        mark(8.7, "drawer"),
        key(8.8, "Escape"),
        mark(8.9, "nodrawer"),
        {"t": 9.0, "type": "tap", "key": "head/more"},
        key(9.2, "a"),
        key(9.3, "d"),
        mark(9.5, "menud"),
        key(9.6, "Escape"),
        mark(9.7, "menuback"),
        key(9.75, "a"),
        {"t": 9.95, "type": "tap", "key": "head/more"},
        key(10.15, "d"),
        key(10.25, "y"),
        mark(10.45, "swapped"),
        key(10.55, "Escape"),
        {"t": 10.8, "type": "tap", "key": "row/lanternroom/LR-5", "wait_s": 5},
        key(11.7, "Escape"),
        key(11.8, "s"),
        key(11.85, "s", repeat=True),
        {"t": 12.0, "type": "tap", "key": "row/lanternroom/LR-4", "wait_s": 5},
        key(12.9, "Escape"),
        key(13.0, "r"),
        mark(13.3, "resumed"),
    ]
    at, posts = trees_of(tmp, "asking", events)
    k = {m: by_key(t) for m, t in at.items()}
    check("d asks to drop the task that's open", text_of(at["asked"], "confirm/ask").startswith("LR-5: Drop it?"))
    check("a question the server rewords while it shows says its new words",
          text_of(at["changed"], "confirm/ask") == "LR-5: Drop it? LR-4 waits on it.")
    check("Drop anyway has no key: y doesn't answer it, and Cancel has the keyboard",
          label_of(at["anyway"], "confirm/yes") == "Drop anyway" and focus(at["anyway"]) == ["confirm/no"]
          and label_of(at["nokey"], "confirm/yes") == "Drop anyway")
    check("with the diff open, a and j do nothing", "drawer" in k["drawer"] and "confirm" not in k["drawer"]
          and focus(at["drawer"]) == ["drawer/body"])
    check("Esc closes the diff", "drawer" not in k["nodrawer"])
    check("in the ⋯ menu a does nothing and d asks to drop", "menu" not in k["menud"]
          and text_of(at["menud"], "confirm/ask") == "MP-3: Drop it and close PR #29?")
    check("Esc cancels it, the keyboard back on ⋯", "confirm" not in k["menuback"] and focus(at["menuback"]) == ["head/more"])
    check("a question that changes while it shows (Drop from ⋯ in Accept's place) takes no y for a second",
          text_of(at["swapped"], "confirm/ask") == "MP-3: Drop it and close PR #29?" and focus(at["swapped"]) == ["confirm/yes"])
    check("s starts a queued task and r resumes a stopped one, each once",
          posts == [("/api/act/lanternroom/LR-5/drop", {}), ("/api/act/lanternroom/LR-5/start", {}),
                    ("/api/act/lanternroom/LR-4/resume", {})])


def gone_row(tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/OR-20", "wait_s": 5},
        key(1.4, "Escape"),
        key(1.5, "j"),
        key(1.6, "k"),
        key(1.7, "a"),
        key(2.9, "y"),
        mark(2.95, "accepting"),
        mark(5.0, "accepted"),
    ]
    at, posts = trees_of(tmp, "gone_row", events, ["--calm"])
    k = {m: by_key(t) for m, t in at.items()}
    check("after a yes the keyboard is back on the row that asked, and when that row goes into a closed Done, on its header",
          focus(at["accepting"]) == ["row/orchard/OR-20"] and "row/orchard/OR-20" not in k["accepted"]
          and focus(at["accepted"]) == ["row/orchard/c1"] and posts == [("/api/act/orchard/OR-20/accept", {})])


def tour_side(tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/OR-15", "wait_s": 5},
        key(1.4, "Escape"),
        key(1.45, "Escape"),
        key(1.5, "g"),
        {"t": 2.6, "type": "tap", "key": "row/orchard/OR-15"},
        mark(2.8, "onrow"),
        key(2.9, "ArrowRight"),
        mark(3.2, "right"),
        key(3.3, "ArrowDown"),
        mark(3.5, "down"),
    ]
    at, _ = trees_of(tmp, "tour_side", events)
    k = {m: by_key(t) for m, t in at.items()}
    where = text_of(at["onrow"], "tour/where") or ""
    check("with the tour open and the keyboard on a sidebar row, → steps the tour, and ↓ still moves in the sidebar",
          "tour" in k["onrow"] and focus(at["onrow"]) == ["row/orchard/OR-15"] and where.startswith("Tour, step")
          and text_of(at["right"], "tour/where") not in (None, where) and focus(at["right"]) == ["row/orchard/OR-15"]
          and focus(at["down"]) not in ([], ["row/orchard/OR-15"]) and "tour" in k["down"])

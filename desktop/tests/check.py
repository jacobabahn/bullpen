#!/usr/bin/env python3
"""bullpen desktop, checked headless (docs/desktop.md): it starts the stand-in server
(standin.py), runs the app's debug build with Rune's headless tooling (`--realtime`, so
its network threads run on the wall clock; `--script` presses rows and lines and types;
`--tree` dumps the element tree; `--chrome` says what's under a Mac's window buttons), and
checks what the trees say and what the stand-in was sent. Each run keeps its settings in a
folder of its own under the scratch one. No screenshots, never the real server. Build first: `cd desktop && ../bin/bullpen-cargo build`.

    python3 desktop/tests/check.py
"""

import json
import re
import tempfile
from pathlib import Path

from check_agents import agents
from check_bars import bars
from check_keys import gone_row, jumping, question_keys, sidebar_keys, tour_side
from check_news import news
from check_tour import tour_dark, touring, writing
from headless import (APP, FAILED, RUNS, by_key, check, free_port, keyed, label_of, mark_of, own_standin, posted, run,
                      start_standin, state_of, text_of, texts, under)


def main():
    if not APP.exists():
        raise SystemExit(f"{APP} isn't built: cd desktop && ../bin/bullpen-cargo build")
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        port = free_port()
        log = open(tmp / "standin.log", "w")
        standin = start_standin(port, log)
        try:
            light(port, tmp)
            dark(port, tmp)
            sidebar(port, tmp)
            width(port, tmp)
            order(port, tmp)
            edge(port, tmp)
            bars(port, tmp)
            reading = len((tmp / "standin.log").read_text().splitlines())
            sending(port, tmp)
            queueing(port, tmp)
            asking(port, tmp)
            suggesting(port, tmp)
            diffing(port, tmp)
            diff_dark(port, tmp)
        finally:
            standin.kill()
            standin.wait()
            log.close()
        heard = (tmp / "standin.log").read_text().splitlines()[1:]
        check("reading and scrolling, it only GETs", all(line.startswith("GET ") for line in heard[:reading - 1]))
        check("it watches the open task as its worker, from the chat's cursor",
              any("watch=orchard/OR-12/worker&cursor=1000&transcript=t1" in line for line in heard))
        posts = posted(heard)
        check("each POST is as the page sends it: JSON, X-Bullpen: 1, the server's address as its Origin",
              bool(posts) and all(p["type"] == "application/json" and p["x-bullpen"] == "1"
                                  and p["origin"] == f"http://127.0.0.1:{port}" for p in posts))
        tells = [p for p in posts if p["path"] == "/api/act/orchard/c1/tell"]
        check("a message is a tell, with its words and an ID",
              [t["body"]["text"] for t in tells]
              == ["Add a weight column", "Stop and weigh them", "please refuse this", QUEUED]
              and len({t["body"]["send"] for t in tells}) == 4)
        check("⌘⏎ sends it now", tells[1]["body"].get("now") is True and tells[1]["body"].get("others") == 0
              and "now" not in tells[0]["body"])
        check("a press on a prompt's option answers it with its key and the prompt's ID",
              {"path": "/api/act/orchard/OR-14/answer", "key": "1", "prompt": "a1b2c3"} in
              [{"path": p["path"], **p["body"]} for p in posts])
        check("an answer to the coordinator's question is a reply",
              any(p["path"] == "/api/act/orchard/OR-16/reply" and p["body"]["text"] == "Kilograms" for p in posts))
        check("Edit sends nothing", len(posts) == 6)
        check("Diff reads the task's diff", any(line.startswith("GET /api/diff/orchard/OR-15") for line in heard))
        calm(tmp)
        acting(tmp)
        touring(tmp)
        tour_dark(tmp)
        writing(tmp)
        jumping(tmp)
        sidebar_keys(tmp)
        question_keys(tmp)
        gone_row(tmp)
        tour_side(tmp)
        news(tmp)
        agents(tmp)
    if FAILED:
        raise SystemExit(f"{len(FAILED)} failed")


def light(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/OR-12", "wait_s": 5},
        {"t": 0.9, "type": "mark", "name": "opened"},
        {"t": 1.0, "type": "move", "key": "side/help"},
        {"t": 1.4, "type": "mark", "name": "helphover"},
        {"t": 2.6, "type": "tap", "key": "line", "wait_s": 3},
        {"t": 2.9, "type": "mark", "name": "tools"},
        {"t": 3.1, "type": "drag", "key": "item/said29", "to": "item/said99", "dur": 0.4},
        {"t": 4.0, "type": "mark", "name": "end"},
    ]
    opened, helphover, tools, end = run(port, tmp, "light", events, "light", ["opened", "helphover", "tools"], ["--chrome"], size="1180x860")
    mac_top("light", opened, helphover)
    keys = by_key(opened)
    check("the sidebar has each coordinator and its tasks",
          all(f"row/{r}" in keys for r in ["orchard/c1", "orchard/OR-14", "orchard/OR-12", "orchard/OR-15", "lanternroom/c1", "lanternroom/LR-4", "lanternroom/LR-5"]))
    check("what needs you comes first", keys["row/orchard/OR-14"]["rect"][1] < keys["row/orchard/OR-12"]["rect"][1])
    check("a row says its state", state_of(opened, "row/lanternroom/LR-4") == "Stopped")
    check("what needs you is on the amber wash", keys["row/orchard/OR-14"].get("fill") == "#fbeed3ff")
    check("the light side is themes.css's", keys["side"].get("fill") == "#f0f2eeff")
    side = keys["side"]["rect"]
    nest = keys["side/nest0"]["rect"]
    check("a coordinator's tasks are nested under it, inside the sidebar, right of the line they hang from",
          nest[0] - keys["row/orchard/c1"]["rect"][0] == 16
          and all(keys[f"row/orchard/{t}"]["rect"][0] == nest[0] + 1.5
                  and sum(keys[f"row/orchard/{t}"]["rect"][::2]) <= side[0] + side[2] for t in ["OR-14", "OR-12", "OR-15"]))
    check("Done is in the nest, with its tasks", keys["side/done0"]["rect"][0] == keys["row/orchard/OR-12"]["rect"][0]
          and keys["side/done0"]["label"] == "Done: 1")
    check("the header says what's open", by_key(opened)["head/under"]["text"] == "OR-12 · Working · orchard")
    check("a working task has no strip and no ⋯", "strip" not in keys and "head/more" not in keys)
    check("the chat's last page is read", "item/said14" in keys and "item/said13" not in keys)
    check("what the agent said is Markdown: a list, a table, a fence",
          {"variety", "Column", 'fn main() {\n    println!("harvest");\n}'} <= set(texts(opened)))
    check("a tool line is one line, closed, with how long it took",
          "Ran 2 commands" in texts(opened) and "cat rows/1.csv" not in texts(opened) and text_of(opened, "line/took") == "2 s")
    check("pressed, it opens to its calls: each one's name, what it did, its state and its error",
          {"Bash", "cat rows/1.csv", "failed", "✓", "No such file"} <= set(texts(tools)))
    final = by_key(end)
    check("a fleet event changes a row in place", state_of(end, "row/orchard/OR-12") == "Ready")
    check("a chat event adds its item at the end", "item/said99" in final
          and final["item/said99"]["rect"][1] > final["item/worked1"]["rect"][1])
    check("the working line says what it does", any(t.startswith("Working · ") and t.endswith("Bash: ls rows/") for t in texts(end)))
    check("at the end, it hasn't loaded the items before", "item/brief" not in final and "chat/earlier" in final)
    check("one that became ready has Accept above the box", label_of(end, "strip/accept") == "Accept"
          and final["strip"]["rect"][1] < final["composer"]["rect"][1])
    check("the stream is live: a green dot, and no word", final["side/live"]["label"] == "Live"
          and final["side/live"]["fill"] == "#2c7a4bff" and "side/link" not in final)
    long = under(end, "item/youlong")
    chat = final["chat/items"]["rect"]
    check("a long message of yours wraps inside the chat",
          all(e["rect"][0] + e["rect"][2] <= chat[0] + chat[2] for e in long) and long[-1]["rect"][3] > 40)
    chosen = {e.get("text") for e in end["elements"] if e.get("selected")}
    check("a drag selects across items, a table and a fence",
          {"The columns:", "Column", "A new item, heard live."} <= chosen and any(t and t.startswith("fn main") for t in chosen))


def dark(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/c1", "wait_s": 5},
        {"t": 1.5, "type": "wheel", "key": "chat/items", "dy": 4000},
        {"t": 1.6, "type": "wheel", "key": "chat/items", "dy": -4000},
        {"t": 2.3, "type": "mark", "name": "rest"},
        {"t": 2.4, "type": "move", "key": "side/help"},
        {"t": 3.0, "type": "mark", "name": "end"},
    ]
    rest, end = run(port, tmp, "dark", events, "dark", ["rest"], ["--chrome"])
    keys = by_key(end)
    check("the dark side is themes.css's", keys["side"].get("fill") == "#1d221fff")
    check("a coordinator's chat opens from its row", keys["head/under"]["text"].startswith("c1 · Working"))
    check("its header names it once", keys["head/title"]["text"] == "orchard's coordinator")
    check("a coordinator has no strip and no ⋯", "strip" not in keys and "head/more" not in keys)
    mac_top("dark", rest, end)
    check("nothing is under the box when there's nothing to warn about, taking no space",
          "hint" not in keys and keys["dock"]["rect"][3] == keys["composer"]["rect"][3] + 22)
    check("no line above the box, which keeps its own", "borderColor" not in keys["dock"] and "borderColor" in keys["composer"])
    check("scrolled to the top, it loads the items before", "item/brief" in keys and "item/said0" in keys and "chat/earlier" not in keys)
    check("the brief it started from is a pill on the sidebar's colour, with its file's name",
          text_of(end, "brief/words") == "Started from its brief" and text_of(end, "brief/file") == "OR-12.full.md"
          and keys["brief"]["fill"] == "#1d221fff" and keys["brief"]["radius"] == 99)


LIGHTS = re.compile(r"traffic lights at \[([\d.]+), ([\d.]+), ([\d.]+), ([\d.]+)\], (\d+) overlapping")


def mac_top(name, tree, hovered):
    found = LIGHTS.search(RUNS[name])
    check(f"{name}: nothing is under a Mac's window buttons", bool(found) and found[5] == "0")
    if not found:
        return
    x, y, size = float(found[1]), float(found[2]), float(found[3])
    keys = by_key(tree)
    rect = {k: keys[k]["rect"] for k in ["side/titlebar", "side/name", "side/live", "side/help", "side/jump", "side/counts", "side/top"]}
    middle = y + size / 2
    cx = lambda r: r[0] + r[2] / 2
    cy = lambda r: r[1] + r[3] / 2
    bottom = lambda r: r[1] + r[3]
    right = lambda r: r[0] + r[2]
    glyphs = [e for e in under(tree, "side/help") if e.get("text") == "?"]
    check(f"{name}: on a Mac, the window buttons, bullpen, its dot and ? share one middle, the buttons' row's",
          len(glyphs) == 1
          and all(abs(cy(r) - middle) < 0.5 for k, r in rect.items() if k in ("side/titlebar", "side/name", "side/live", "side/help"))
          and abs(cy(glyphs[0]["rect"]) - middle) < 0.5)
    jump_gap = rect["side/jump"][1] - (y + size)
    rest_gaps = [y, rect["side/counts"][1] - bottom(rect["side/jump"]),
                 bottom(rect["side/top"]) - 1 - bottom(rect["side/counts"])]
    check(f"{name}: on a Mac, Jump to… sits 16 pt under the buttons and the rest of the top keeps one rhythm ({jump_gap}, {rest_gaps})",
          abs(jump_gap - 16) < 0.5 and max(rest_gaps) - min(rest_gaps) < 0.5)
    marks = [e["rect"][0] for e in tree["elements"] if e.get("key") == "row:mark"]
    check(f"{name}: on a Mac, the buttons start where the rows' marks do, the box's edge is the rows', and ? lines up with the box's right edge",
          bool(marks) and x == min(marks) and rect["side/jump"][0] == keys["row/orchard/c1"]["rect"][0]
          and abs(right(rect["side/help"]) - right(rect["side/jump"])) < 0.5)
    btn = keys["side/help"]
    hov = by_key(hovered)["side/help"]
    check(f"{name}: ? sits centred in a 28x28 rounded button that takes a hover fill",
          len(glyphs) == 1 and btn["rect"][2] == 28 and btn["rect"][3] == 28 and btn.get("radius") == 8
          and abs(cx(glyphs[0]["rect"]) - cx(btn["rect"])) < 0.5
          and abs(cy(glyphs[0]["rect"]) - cy(btn["rect"])) < 0.5
          and btn.get("fill") == "#00000000" and btn.get("hover", 0) == 0 and hov.get("hover", 0) > 0.99)


def sending(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/c1", "wait_s": 5},
        {"t": 1.6, "type": "type", "text": "Add a weight column"},
        {"t": 2.4, "type": "mark", "name": "typed"},
        {"t": 2.5, "type": "key", "name": "Enter"},
        {"t": 3.0, "type": "type", "text": "Stop and weigh them"},
        {"t": 3.8, "type": "key", "name": "Enter", "cmd": True},
        {"t": 4.3, "type": "mark", "name": "taken"},
        {"t": 4.4, "type": "type", "text": "please refuse this"},
        {"t": 5.2, "type": "key", "name": "Enter"},
        {"t": 5.8, "type": "mark", "name": "refused"},
        {"t": 6.0, "type": "tap", "key": "send/3/edit"},
        {"t": 6.5, "type": "mark", "name": "end"},
    ]
    typed, taken, refused, end = run(port, tmp, "sending", events, "light", ["typed", "taken", "refused"])
    check("while it works, nothing is under the box", text_of(typed, "hint") is None)
    check("a row pressed, what's typed goes in its box", text_of(typed, "say") == "Add a weight column")
    keys = by_key(taken)
    check("once its chat has it, a message is its item, and the box is empty",
          "item/sent1" in keys and "item/sent2" in keys and "send/1" not in keys and not text_of(taken, "say"))
    keys = by_key(refused)
    check("one refused stays, saying why, with Retry and Edit",
          text_of(refused, "send/3/words") == "C1 is busy: nothing was sent."
          and {"send/3/retry", "send/3/edit"} <= set(keys) and "item/sent3" not in keys)
    check("Edit puts its words back in the box", text_of(end, "say") == "please refuse this" and "send/3" not in by_key(end))


QUEUED = "and queue the rest"


def queueing(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/c1", "wait_s": 5},
        {"t": 1.6, "type": "type", "text": QUEUED},
        {"t": 2.2, "type": "key", "name": "Enter"},
        {"t": 2.8, "type": "mark", "name": "a"},
        {"t": 3.4, "type": "mark", "name": "b"},
        {"t": 4.0, "type": "mark", "name": "c"},
        {"t": 8.0, "type": "mark", "name": "end"},
    ]
    *trees, end = run(port, tmp, "queueing", events, "light", ["a", "b", "c"])

    def shown(tree):
        return [e for e in tree["elements"] if e.get("text") == QUEUED and not e.get("exiting")]

    check("one sent while it works, its queued item streamed before the answer, shows once",
          all(len(shown(t)) == 1 for t in trees) and any(k.startswith("item/queued") for t in trees for k in by_key(t)))
    check("taken in, it's its item alone: the queued one goes and no bubble stays",
          len(shown(end)) == 1 and not [k for k in by_key(end) if k.startswith(("item/queued", "send/"))])


def asking(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/OR-14", "wait_s": 5},
        {"t": 1.5, "type": "mark", "name": "prompt"},
        {"t": 1.6, "type": "tap", "key": "opt/1"},
        {"t": 2.2, "type": "mark", "name": "pressed"},
        {"t": 2.4, "type": "tap", "key": "row/orchard/OR-16", "wait_s": 5},
        {"t": 3.4, "type": "tap", "key": "reply"},
        {"t": 3.5, "type": "type", "text": "Kilograms"},
        {"t": 4.0, "type": "key", "name": "Enter"},
        {"t": 4.6, "type": "mark", "name": "end"},
    ]
    prompt, pressed, end = run(port, tmp, "asking", events, "dark", ["prompt", "pressed"])
    keys = by_key(prompt)
    check("the prompt a task is at is a card with its options",
          text_of(prompt, "card/question") == "Do you want to proceed?" and {"opt/1", "opt/2", "opt/3"} <= set(keys))
    check("while it asks, the box says to answer the card", text_of(prompt, "hint").startswith("Answer the card above first"))
    check("a pressed option says so", text_of(pressed, "card/foot") == "Pressed 1 in its pane: the chat goes on when it does.")
    keys = by_key(end)
    check("the coordinator's question about a task is a card with an answer line", "card/ask" in keys and "reply" in keys)
    check("an answer sent shows under its question", any(t == "Sent" for t in texts(end)) and not text_of(end, "reply"))


def sidebar(port, tmp):
    events = [
        {"t": 0.9, "type": "mark", "name": "start"},
        {"t": 1.0, "type": "wheel", "key": "side/list", "dy": -60},
        {"t": 1.5, "type": "mark", "name": "scrolled"},
        {"t": 1.6, "type": "wheel", "key": "side/list", "dy": 2000},
        {"t": 2.0, "type": "tap", "key": "side/fold0"},
        {"t": 2.6, "type": "mark", "name": "closed"},
        {"t": 2.7, "type": "tap", "key": "side/fold0"},
        {"t": 3.3, "type": "tap", "key": "side/done0"},
        {"t": 3.9, "type": "mark", "name": "done"},
        {"t": 4.0, "type": "wheel", "key": "side/list", "dy": -2000},
        {"t": 4.5, "type": "tap", "key": "side/quiet"},
        {"t": 5.1, "type": "mark", "name": "quiet"},
        {"t": 5.2, "type": "wheel", "key": "side/list", "dy": -2000},
        {"t": 5.7, "type": "tap", "key": "side/fold4"},
        {"t": 6.3, "type": "mark", "name": "oldmill"},
        {"t": 6.4, "type": "tap", "key": "side/count/red", "wait_s": 5},
        {"t": 7.4, "type": "mark", "name": "end"},
    ]
    marks = ["start", "scrolled", "closed", "done", "quiet", "oldmill"]
    start, scrolled, closed, done, quiet, oldmill, counted = run(port, tmp, "sidebar", events, "dark", marks)
    keys = by_key(start)
    tasks = ["orchard/OR-14", "orchard/OR-16", "orchard/OR-15", "orchard/OR-12", "lanternroom/LR-4", "lanternroom/LR-5",
             "millpond/MP-3", "millpond/MP-4"]
    check("the top says bullpen, with a green dot for a live stream",
          keys["side/name"]["text"] == "bullpen" and keys["side/live"]["label"] == "Live" and keys["side/live"]["fill"] == "#62c08aff")
    help_btn = keys["side/help"]
    help_glyphs = [e for e in under(start, "side/help") if e.get("text") == "?"]
    check("off a Mac too, ? sits centred in its 28x28 rounded button",
          len(help_glyphs) == 1 and help_btn["rect"][2] == 28 and help_btn["rect"][3] == 28 and help_btn.get("radius") == 8
          and abs((help_glyphs[0]["rect"][0] + help_glyphs[0]["rect"][2] / 2) - (help_btn["rect"][0] + help_btn["rect"][2] / 2)) < 0.5
          and abs((help_glyphs[0]["rect"][1] + help_glyphs[0]["rect"][3] / 2) - (help_btn["rect"][1] + help_btn["rect"][3] / 2)) < 0.5)
    check("the top counts what waits on you, and doesn't say nothing does when something does",
          [keys[f"side/count/{k}"]["label"] for k in ["amber", "red", "green"]]
          == ["3 need you: go to the next", "1 stopped: go to the next", "1 ready: go to the next"] and "side/calm" not in keys)
    check("a task's ID starts its title, and never gives way: they're one text",
          all(keyed(start, f"row/{t}", "title").startswith(t.split("/")[1] + " ") for t in tasks))
    title = [e for e in under(start, "row/orchard/OR-12") if e.get("key") == "row:title"][0]
    check("a long title wraps to two lines, and stops there", 36 <= title["rect"][3] <= 38)
    check("a row's state is its mark, on its left, and there's no state word on the right",
          [mark_of(start, f"row/{r}") for r in ["orchard/OR-12", "orchard/OR-15", "lanternroom/LR-4", "lanternroom/LR-5", "millpond/MP-3",
                                                 "orchard/c1", "lanternroom/c1", "millpond/c2", "ferry/c1"]]
          == ["working", "review", "stopped", "todo", "ready", "c-working", "c-blocked", "c-gone", "c-idle"]
          and not any(e.get("key") == "state" or e.get("text") in ("Working", "Ready", "Queued") for e in start["elements"])
          and keys["row/orchard/OR-14"]["rect"][0] < [e for e in under(start, "row/orchard/OR-14") if e.get("key") == "row:mark"][0]["rect"][0] < keys["row/orchard/OR-14"]["rect"][0] + 16)
    check("a working one's mark turns", any(e.get("loopPhase") is not None for e in under(start, "row/orchard/OR-12")))
    ages = {t: keyed(start, f"row/{t}", "age") for t in ["orchard/OR-12", "orchard/OR-14", "orchard/OR-15", "lanternroom/LR-4"]}
    over = [e for e in under(start, "row/orchard/OR-14") if e.get("key") == "row:age"][0]
    check("the time is on the right, as the board says an age; one waiting on you over 5 minutes on amber",
          ages == {"orchard/OR-12": "now", "orchard/OR-14": "7m", "orchard/OR-15": "2h", "lanternroom/LR-4": "10m"}
          and over["fill"] == "#eaa83aff")
    check("a working task says nothing under its title; one waiting on you or on another task says it",
          keyed(start, "row/orchard/OR-12", "words") is None and keyed(start, "row/orchard/OR-15", "words") is None
          and keyed(start, "row/orchard/OR-14", "words") == "Permission: Bash command: ls"
          and keyed(start, "row/lanternroom/LR-4", "words") == "Its agent exited"
          and keyed(start, "row/millpond/MP-4", "words") == "Waits on MP-3")
    check("a ready one says its risk first",
          [e.get("text") for e in under(start, "row/millpond/MP-3") if e.get("text", "").startswith("Medium")]
          == ["Medium risk: the gate's timing · PR #29, approved by follow-up review"])
    check("a coordinator's row says its state and its count, or whose pane it shares, with an arrow to fold it",
          [keyed(start, f"row/{c}", "line") for c in ["orchard/c1", "lanternroom/c1", "millpond/c2", "ferry/c1"]]
          == ["Working · 2 running", "Blocked at a prompt · 1 queued", "Gone · 1 queued", "Same pane as orchard's c1"]
          and keyed(start, "row/lanternroom/c1", "asks") == "Bash command: git push"
          and keys["side/fold2"]["label"] == "millpond c2's tasks, 1 ready" and "side/fold3" not in keys)
    check("Done is a line that folds, with its count, closed", keys["side/done0"]["label"] == "Done: 1"
          and keyed(start, "side/done0", "n") == "1" and "row/orchard/OR-9" not in keys)
    nest = keys["side/nest0"]
    check("the tasks hang from one line, which no row draws over",
          nest["borderColor"] == "#3a423dff" and all(keys[f"row/{t}"]["fill"] == "#00000000" for t in ["orchard/OR-15", "orchard/OR-12"]))
    tops = [keys[k]["rect"][1] for k in ["side/section0", "side/section1", "side/section2", "side/section3", "side/quietgroup"]]
    check("there's a line between coordinators, in the server's order, quiet ones last",
          tops == sorted(tops) and "borderColor" not in keys["side/section0"]
          and all(keys[k].get("borderColor") == "#2d3430ff" for k in ["side/section1", "side/section2", "side/section3", "side/quietgroup"]))
    check("a gone coordinator with nothing waiting on you is behind Quiet, closed",
          keys["side/quiet"]["label"] == "Quiet: 1" and "row/oldmill/c6" not in keys)
    keys = by_key(closed)
    fold = under(closed, "side/fold0")
    check("its arrow folds a coordinator's tasks, which its row then counts, with its edge",
          "side/nest0" not in keys and "row/orchard/OR-14" not in keys and keyed(closed, "row/orchard/c1", "line") == "2 running"
          and any(e.get("fill") == "#3a2d14ff" for e in fold)
          and any(e.get("fill") == "#c98a22ff" for e in under(closed, "side/head0")))
    check("Done opens to the tasks closed lately", "row/orchard/OR-9" in by_key(done) and "row/orchard/OR-14" in by_key(done))
    keys = by_key(quiet)
    check("Quiet opens to its sections, each closed", "row/oldmill/c6" in keys and "row/oldmill/OM-2" not in keys
          and keys["row/oldmill/c6"]["rect"][0] > keys["row/ferry/c1"]["rect"][0])
    check("one opened shows its Done open, when that's all it has", "row/oldmill/OM-2" in by_key(oldmill))
    keys = by_key(counted)
    check("a count goes to the next row it counts", keys["head/under"]["text"].startswith("LR-4 · Stopped")
          and keys["row/lanternroom/LR-4"]["fill"] == "#3a201bff")
    before, after = by_key(start), by_key(scrolled)
    check("scrolled, a section's header stays at the top while its tasks go under it",
          after["side/head0"]["rect"][1] == before["side/head0"]["rect"][1]
          and after["row/orchard/OR-14"]["rect"][1] < before["row/orchard/OR-14"]["rect"][1])


def width(port, tmp):
    events = [
        {"t": 0.3, "type": "resize", "dw": 0, "dh": -420, "dur": 0.2},
        {"t": 0.8, "type": "wheel", "key": "side/list", "dy": -150},
        {"t": 1.1, "type": "move", "key": "side/grip"},
        {"t": 1.3, "type": "mark", "name": "start"},
        {"t": 1.4, "type": "drag", "key": "side/grip", "dx": -96, "dur": 0.4},
        {"t": 1.9, "type": "mark", "name": "narrow"},
        {"t": 2.0, "type": "drag", "key": "side/grip", "dx": 900, "dur": 0.4},
        {"t": 2.6, "type": "mark", "name": "most"},
        {"t": 2.7, "type": "drag", "key": "side/grip", "dx": -300, "dur": 1.0},
        {"t": 3.2, "type": "mark", "name": "mid"},
        {"t": 3.3, "type": "key", "name": "Escape"},
        {"t": 3.9, "type": "mark", "name": "esc"},
        {"t": 4.0, "type": "resize", "dw": -500, "dh": 0, "dur": 0.2},
        {"t": 4.5, "type": "mark", "name": "small"},
        {"t": 4.6, "type": "resize", "dw": 500, "dh": 0, "dur": 0.2},
        {"t": 5.1, "type": "mark", "name": "big"},
        {"t": 5.2, "type": "double-click", "key": "side/grip"},
        {"t": 5.8, "type": "mark", "name": "double"},
        {"t": 6.0, "type": "key", "name": "ArrowLeft"},
        {"t": 6.2, "type": "mark", "name": "left"},
        {"t": 6.3, "type": "key", "name": "End"},
        {"t": 6.5, "type": "mark", "name": "end"},
        {"t": 6.6, "type": "key", "name": "Home"},
        {"t": 6.8, "type": "mark", "name": "home"},
        {"t": 6.9, "type": "key", "name": "Enter"},
        {"t": 7.1, "type": "mark", "name": "enter"},
        {"t": 7.2, "type": "drag", "key": "side/grip", "dx": 44, "dur": 0.4},
        {"t": 7.9, "type": "mark", "name": "last"},
    ]
    marks = ["start", "narrow", "most", "mid", "esc", "small", "big", "double", "left", "end", "home", "enter"]
    trees = run(port, tmp, "width", events, "light", marks)
    shown = {m: by_key(t)["side"]["rect"][2] for m, t in zip(marks + ["last"], trees)}
    start, narrow, mid = trees[0], trees[1], trees[3]
    grip = by_key(start)["side/grip"]
    check("the sidebar's right edge is a handle, with a resize cursor and a line on hover, and the usual width",
          shown["start"] == 356 and grip["role"] == "separator" and grip.get("cursor") == "col-resize"
          and grip["rect"][0] == 355 and by_key(start)["side/grip/bar"].get("opacity") == 1)
    check("dragged, it goes from 260 to what leaves the main part 420", (shown["narrow"], shown["most"]) == (260, 760))
    check("while it's dragged its line is the accent", 260 < shown["mid"] < 760
          and by_key(mid)["side/grip/bar"]["fill"] == "#2f62a8ff")
    check("Esc during a drag puts it back", shown["esc"] == 760)
    check("a window too small for it shows what fits, and a bigger one has it back", (shown["small"], shown["big"]) == (260, 760))
    check("a double-click sets the usual width", shown["double"] == 356)
    check("on the handle, the arrows move it 16, End and Home go to its limits, Enter sets the usual",
          [shown[m] for m in ["left", "end", "home", "enter"]] == [340, 760, 260, 356] and by_key(trees[8])["side/grip"]["focused"])
    view = by_key(start)["side/scroll"]["rect"][1]
    top = [k for k, e in by_key(start).items() if k.startswith("row/") and e["rect"][1] < view < e["rect"][1] + e["rect"][3]
           and k.split("/")[2][:1] != "c"]
    check("the list keeps its place while it's dragged", len(top) == 1 and by_key(start)[top[0]]["rect"][1] == by_key(narrow)[top[0]]["rect"][1]
          and by_key(narrow)["row/orchard/OR-15"]["rect"][1] != by_key(start)["row/orchard/OR-15"]["rect"][1])
    (again,) = run(port, tmp, "again", [{"t": 1.0, "type": "mark", "name": "end"}], "light", [], settings="width")
    kept = json.loads((tmp / "settings" / "width" / "bullpen-desktop" / "settings.json").read_text())
    check("the width is kept, and read back at the next start", shown["last"] == 400 and kept == {"width": 400}
          and by_key(again)["side"]["rect"][2] == 400)


def shown(tree):
    """The sections' repositories, top to bottom, as drawn: not Quiet's."""
    keys = by_key(tree)
    sects = sorted((e["rect"][1], k) for k, e in keys.items() if k.startswith("side/section") and "row/oldmill/c6" not in
                   {x.get("key") for x in under(tree, k)})
    return " ".join(keyed(tree, k, "name") or "" for _, k in sects)


def order(port, tmp):
    events = [
        {"t": 0.8, "type": "mark", "name": "start"},
        {"t": 1.0, "type": "drag", "key": "side/header2", "to": "side/header0", "dur": 1.0},
        {"t": 1.7, "type": "mark", "name": "mid"},
        {"t": 2.5, "type": "mark", "name": "dropped"},
        {"t": 2.6, "type": "drag", "key": "row/ferry/c1", "dy": 3, "dur": 0.2},
        {"t": 3.3, "type": "mark", "name": "pressed"},
        {"t": 3.4, "type": "drag", "key": "side/header1", "dy": 200, "dur": 1.0},
        {"t": 4.0, "type": "mark", "name": "carrying"},
        {"t": 4.1, "type": "key", "name": "Escape"},
        {"t": 4.7, "type": "mark", "name": "esc"},
        {"t": 4.8, "type": "drag", "key": "side/header1", "dx": 600, "dy": 40, "dur": 0.5},
        {"t": 5.6, "type": "mark", "name": "outside"},
        {"t": 5.7, "type": "drag", "key": "side/fold0", "dy": 90, "dur": 0.5},
        {"t": 6.0, "type": "mark", "name": "fold"},
        {"t": 6.5, "type": "tap", "key": "side/fold1"},
        {"t": 6.8, "type": "tap", "key": "side/fold1"},
        {"t": 7.1, "type": "key", "name": "ArrowUp", "alt": True},
        {"t": 7.5, "type": "mark", "name": "key"},
        {"t": 7.55, "type": "wheel", "key": "side/scroll", "dy": -2000},
        {"t": 8.1, "type": "tap", "key": "side/order"},
        {"t": 8.5, "type": "mark", "name": "default"},
        {"t": 8.6, "type": "wheel", "key": "side/scroll", "dy": 2000},
        {"t": 9.1, "type": "drag", "key": "side/header3", "to": "side/header0", "dur": 0.6},
        {"t": 10.0, "type": "mark", "name": "end"},
    ]
    marks = ["start", "mid", "dropped", "pressed", "carrying", "esc", "outside", "fold", "key", "default"]
    trees = run(port, tmp, "order", events, "light", marks, settings="order")
    at = dict(zip(marks + ["end"], trees))
    keys = by_key(at["start"])
    check("in the server's order to begin with, with no Default order", shown(at["start"]) == "orchard lanternroom millpond ferry"
          and "side/order" not in keys)
    mid = by_key(at["mid"])
    check("dragged, the header is in the hand, its tasks hidden, and a line shows where it lands",
          "side/carry" in mid and "side/carry/line" in mid and "side/nest2" not in mid and abs(mid["side/head2"]["opacity"] - 0.3) < 0.01
          and mid["side/carry/line"]["fill"] == "#2f62a8ff"
          and abs(mid["side/carry/line"]["rect"][1] - mid["side/section0"]["rect"][1]) < 3
          and shown(at["mid"]) == shown(at["start"]))
    dropped = by_key(at["dropped"])
    check("let go, it goes where the line was, and nothing of the drag is left",
          shown(at["dropped"]) == "millpond orchard lanternroom ferry" and "side/carry" not in dropped and "side/nest2" in dropped
          and dropped["side/order"]["rect"][1] > dropped["side/section3"]["rect"][1])
    check("a press that moves less than 5 is still a press", shown(at["pressed"]) == shown(at["dropped"])
          and text_of(at["pressed"], "head/title") == "ferry's coordinator")
    check("Esc during a drag puts it back", "side/carry" in by_key(at["carrying"]) and "side/carry" not in by_key(at["esc"])
          and shown(at["esc"]) == shown(at["dropped"]))
    check("let go outside the list, it goes back", shown(at["outside"]) == shown(at["dropped"]))
    check("from its arrow there's no drag", "side/carry" not in by_key(at["fold"]) and shown(at["fold"]) == shown(at["dropped"]))
    check("alt and an arrow on a header moves it one place", shown(at["key"]) == "millpond lanternroom orchard ferry")
    check("Default order goes back to the server's, and goes", shown(at["default"]) == "orchard lanternroom millpond ferry"
          and "side/order" not in by_key(at["default"]))
    check("the order is kept", shown(at["end"]) == "ferry orchard lanternroom millpond")
    port2 = free_port()
    with open(tmp / "moved.log", "w") as log:
        standin = start_standin(port2, log, "--moved")
        try:
            events = [{"t": 0.8, "type": "mark", "name": "start"},
                      {"t": 1.0, "type": "drag", "key": "side/header3", "to": "side/header1", "dur": 0.6},
                      {"t": 2.0, "type": "mark", "name": "end"}]
            start, moved = run(port2, tmp, "moved", events, "light", ["start"], settings="order")
        finally:
            standin.kill()
            standin.wait()
    check("read back at the next start: a new coordinator goes last, and a repository's only one keeps its place with a new number",
          shown(start) == "ferry orchard millpond quarry" and "row/ferry/c4" in by_key(start))
    (back,) = run(port, tmp, "back", [{"t": 1.0, "type": "mark", "name": "end"}], "light", [], settings="order")
    check("one that comes back has its place", shown(moved) == "ferry orchard quarry millpond"
          and shown(back) == "ferry orchard lanternroom millpond")


def edge(port, tmp):
    events = [
        {"t": 0.3, "type": "resize", "dw": 0, "dh": -420, "dur": 0.2},
        {"t": 0.8, "type": "mark", "name": "start"},
        {"t": 1.0, "type": "down", "key": "side/header0"},
        {"t": 1.1, "type": "move", "x": 120, "y": 250},
        {"t": 1.2, "type": "move", "x": 120, "y": 330},
        {"t": 1.8, "type": "mark", "name": "held"},
        {"t": 2.5, "type": "up", "x": 120, "y": 330},
        {"t": 3.0, "type": "mark", "name": "end"},
    ]
    start, held, end = run(port, tmp, "edge", events, "light", ["start", "held"])
    keys, box = by_key(held), by_key(held)["side/scroll"]["rect"]
    check("held near the list's end, the list scrolls, and the header in the hand stays inside it",
          keys["side/list"]["rect"][1] < by_key(start)["side/list"]["rect"][1] - 100
          and abs(keys["side/carry"]["rect"][1] + keys["side/carry"]["rect"][3] - box[1] - box[3]) < 0.5)
    check("let go there, it goes last", shown(end) == "lanternroom millpond ferry orchard")


def calm(tmp):
    port, log, standin = own_standin(tmp, "calm", "--calm")
    events = [
        {"t": 1.0, "type": "mark", "name": "start"},
        {"t": 1.1, "type": "tap", "key": "row/orchard/OR-21", "wait_s": 5},
        {"t": 2.0, "type": "tap", "key": "strip/accept"},
        {"t": 2.4, "type": "mark", "name": "asked"},
        {"t": 2.5, "type": "tap", "key": "confirm/yes"},
        {"t": 2.7, "type": "mark", "name": "closing"},
        {"t": 4.0, "type": "mark", "name": "end"},
    ]
    try:
        end, asked, closing, _ = run(port, tmp, "calm", events, "light", ["start", "asked", "closing"])
    finally:
        standin.kill()
        standin.wait()
        log.close()
    keys = by_key(asked)
    check("a finished task's strip has Close, which asks first, not red",
          keys["strip/accept"]["label"] == "Close" and text_of(asked, "confirm/ask") == "OR-21: Close it and remove its worktree?"
          and keys["confirm/ask"]["color"] != "#b4321fff" and keys["confirm/yes"]["label"] == "Close")
    check("Close is an accept", [p["path"] for p in posted((tmp / "calm.log").read_text().splitlines())] == ["/api/act/orchard/OR-21/accept"]
          and by_key(closing)["strip/accept"]["label"] == "Accepting…")
    keys = by_key(end)
    check("with nothing needing you, the top says so beside what's ready",
          keys["side/calm"]["text"] == "Nothing needs you" and keys["side/count/green"]["label"] == "2 ready: go to the next"
          and "side/count/amber" not in keys and keys["side/count/green"]["rect"][0] > keys["side/calm"]["rect"][0])
    check("a finished one's mark is the board's", mark_of(end, "row/orchard/OR-21") == "finished")


def acting(tmp):
    port, log, standin = own_standin(tmp, "acting")
    events = [
        {"t": 0.5, "type": "tap", "key": "row/millpond/MP-4", "wait_s": 5},
        {"t": 1.2, "type": "tap", "key": "head/more"},
        {"t": 1.4, "type": "key", "name": "Escape"},
        {"t": 1.6, "type": "mark", "name": "esc"},
        {"t": 1.7, "type": "tap", "key": "head/more"},
        {"t": 1.9, "type": "tap", "key": "chat/items"},
        {"t": 2.1, "type": "mark", "name": "outside"},
        {"t": 2.2, "type": "tap", "key": "head/more"},
        {"t": 2.4, "type": "mark", "name": "menu"},
        {"t": 2.5, "type": "tap", "key": "menu/drop"},
        {"t": 2.9, "type": "mark", "name": "drop"},
        {"t": 3.0, "type": "tap", "key": "confirm/yes"},
        {"t": 3.3, "type": "mark", "name": "dropping"},
        {"t": 4.8, "type": "mark", "name": "refused"},
        {"t": 4.9, "type": "tap", "key": "confirm/yes"},
        {"t": 6.4, "type": "mark", "name": "dropped"},
        {"t": 6.5, "type": "tap", "key": "row/millpond/MP-3", "wait_s": 5},
        {"t": 7.4, "type": "mark", "name": "ready"},
        {"t": 7.5, "type": "tap", "key": "strip/accept"},
        {"t": 7.9, "type": "mark", "name": "asked"},
        {"t": 8.0, "type": "key", "name": "a"},
        {"t": 8.1, "type": "tap", "key": "confirm/no"},
        {"t": 8.4, "type": "mark", "name": "cancelled"},
        {"t": 8.5, "type": "key", "name": "a"},
        {"t": 8.8, "type": "mark", "name": "again"},
        {"t": 8.9, "type": "key", "name": "Escape"},
        {"t": 9.2, "type": "mark", "name": "escaped"},
        {"t": 9.3, "type": "tap", "key": "say"},
        {"t": 9.4, "type": "key", "name": "a"},
        {"t": 9.6, "type": "mark", "name": "typed"},
        {"t": 9.7, "type": "key", "name": "Escape"},
        {"t": 9.8, "type": "key", "name": "a"},
        {"t": 10.2, "type": "mark", "name": "key"},
        {"t": 10.3, "type": "tap", "key": "confirm/yes"},
        {"t": 10.6, "type": "mark", "name": "running"},
        {"t": 12.2, "type": "mark", "name": "accepted"},
        {"t": 12.3, "type": "tap", "key": "row/lanternroom/LR-5", "wait_s": 5},
        {"t": 13.2, "type": "mark", "name": "queued"},
        {"t": 13.3, "type": "tap", "key": "strip/start"},
        {"t": 13.6, "type": "mark", "name": "starting"},
        {"t": 13.7, "type": "tap", "key": "row/lanternroom/LR-4", "wait_s": 5},
        {"t": 14.6, "type": "mark", "name": "stopped"},
        {"t": 14.7, "type": "tap", "key": "strip/resume"},
        {"t": 16.3, "type": "mark", "name": "end"},
    ]
    marks = ["esc", "outside", "menu", "drop", "dropping", "refused", "dropped", "ready", "asked", "cancelled", "again", "escaped", "typed", "key", "running", "accepted",
             "queued", "starting", "stopped"]
    try:
        trees = run(port, tmp, "acting", events, "light", marks)
    finally:
        standin.kill()
        standin.wait()
        log.close()
    at = dict(zip(marks + ["end"], trees))
    keys = {m: by_key(tree) for m, tree in at.items()}
    red = "#b4321fff"
    check("Esc, or a press outside it, closes the ⋯ menu, Esc giving the keyboard back to ⋯",
          "menu" not in keys["esc"] and keys["esc"]["head/more"]["focused"] and "menu" not in keys["outside"])
    check("a queued task's strip has Start, and its ⋯ has Drop",
          label_of(at["menu"], "strip/start") == "Start" and keys["menu"]["menu/drop"]["focused"])
    check("Drop asks first, in the board's words, red",
          text_of(at["drop"], "confirm/ask") == "MP-4: Drop it?" and keys["drop"]["confirm/ask"]["color"] == red
          and keys["drop"]["confirm/yes"]["label"] == "Drop" and keys["drop"]["confirm/yes"]["focused"])
    check("while a drop runs, ⋯ and the strip say so, its mark spins, and nothing can be pressed",
          keys["dropping"]["head/more"]["label"] == "More (Dropping…)" and "Dropping…" in texts(at["dropping"])
          and mark_of(at["dropping"], "row/millpond/MP-4") == "working" and not keys["dropping"]["strip/start"]["focusable"]
          and keys["dropping"]["head/more"]["focused"]
          and "confirm" not in keys["dropping"])
    check("a drop the worktree refused asks again, to drop anyway, with why, Cancel first",
          text_of(at["refused"], "confirm/ask") == "MP-4: Discard uncommitted changes?"
          and text_of(at["refused"], "confirm/error") == "MP-4's worktree has uncommitted changes: drop --force discards them"
          and keys["refused"]["confirm/yes"]["label"] == "Drop anyway" and keys["refused"]["confirm/no"]["focused"]
          and keys["refused"]["toast"]["fill"] == red)
    check("what an action said shows", text_of(at["dropped"], "head/under").startswith("MP-4 · Dropped")
          and keys["dropped"]["toast"]["label"] == "Dropped MP-4." and "strip" not in keys["dropped"])
    check("a ready task's strip has its risk, its size, its pull request and Accept",
          label_of(at["ready"], "strip/accept") == "Accept" and "head/more" in keys["ready"]
          and {"Medium risk", "+40 -3", "Pull request #29"} <= set(texts(at["ready"])))
    check("Accept asks first, red when it's risky", text_of(at["asked"], "confirm/ask") == "MP-3: Checks failing. Accept and merge anyway?"
          and keys["asked"]["confirm/ask"]["color"] == red)
    check("a does nothing while the question shows; Cancel sends nothing, puts it away and gives the keyboard back to what asked",
          "confirm" not in keys["cancelled"] and keys["cancelled"]["strip/accept"]["focused"] and not text_of(at["cancelled"], "say"))
    check("so a there asks again, and Esc puts it away the same way",
          keys["again"]["confirm/yes"]["focused"] and "confirm" not in keys["escaped"] and keys["escaped"]["strip/accept"]["focused"])
    check("a typed in the message box is typed, and asks nothing", text_of(at["typed"], "say") == "a" and "confirm" not in keys["typed"])
    check("a, outside the message box, asks to accept", keys["key"]["confirm/yes"]["focused"]
          and text_of(at["key"], "confirm/ask").startswith("MP-3: Checks failing"))
    check("while an accept runs its button says so and can't be pressed, and its row's mark spins",
          keys["running"]["strip/accept"]["label"] == "Accepting…" and not keys["running"]["strip/accept"]["focusable"]
          and mark_of(at["running"], "row/millpond/MP-3") == "working" and state_of(at["running"], "row/millpond/MP-3") == "Ready")
    check("its done ends it", keys["accepted"]["toast"]["label"] == "Accepted MP-3." and "strip" not in keys["accepted"])
    check("Start goes without asking", label_of(at["queued"], "strip/start") == "Start"
          and keys["starting"]["strip/start"]["label"] == "Starting…" and "confirm" not in keys["starting"])
    check("a stopped task's strip has Resume", label_of(at["stopped"], "strip/resume") == "Resume"
          and keys["end"]["toast"]["label"] == "Resumed LR-4.")
    posts = [(p["path"], p["body"]) for p in posted((tmp / "acting.log").read_text().splitlines())]
    check("each action is posted once, as the page posts it, a drop anyway with force",
          posts == [("/api/act/millpond/MP-4/drop", {}), ("/api/act/millpond/MP-4/drop", {"force": True}),
                    ("/api/act/millpond/MP-3/accept", {}), ("/api/act/lanternroom/LR-5/start", {}),
                    ("/api/act/lanternroom/LR-4/resume", {})])


def suggesting(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/OR-15", "wait_s": 5},
        {"t": 1.5, "type": "mark", "name": "shown"},
        {"t": 1.6, "type": "key", "name": "Tab"},
        {"t": 1.9, "type": "mark", "name": "tab"},
        {"t": 2.0, "type": "key", "name": "a", "cmd": True},
        {"t": 2.1, "type": "key", "name": "Backspace"},
        {"t": 2.4, "type": "mark", "name": "cleared"},
        {"t": 2.5, "type": "key", "name": "ArrowRight"},
        {"t": 2.8, "type": "mark", "name": "right"},
        {"t": 2.9, "type": "key", "name": "a", "cmd": True},
        {"t": 3.0, "type": "key", "name": "Backspace"},
        {"t": 3.1, "type": "type", "text": "x"},
        {"t": 3.4, "type": "mark", "name": "typing"},
        {"t": 3.5, "type": "key", "name": "Backspace"},
        {"t": 3.8, "type": "mark", "name": "back"},
        {"t": 3.9, "type": "key", "name": "Escape"},
        {"t": 4.2, "type": "mark", "name": "esc"},
        {"t": 4.3, "type": "key", "name": "Tab"},
        {"t": 4.6, "type": "mark", "name": "end"},
    ]
    marks = ["shown", "tab", "cleared", "right", "typing", "back", "esc"]
    at = dict(zip(marks + ["end"], run(port, tmp, "suggesting", events, "light", marks)))
    said = "Run the tests again"
    shown = lambda m: said in (by_key(at[m])["say"].get("description") or "") and "take" in by_key(at[m])
    check("the message suggested is in the empty box, with Tab", shown("shown") and not text_of(at["shown"], "say"))
    check("a task in review has Diff in its strip and no ⋯", "strip/diff" in by_key(at["shown"]) and "head/more" not in by_key(at["shown"]))
    check("Tab puts it in the box, to edit or send", text_of(at["tab"], "say") == said and not shown("tab")
          and by_key(at["tab"])["say"]["focused"])
    check("the box emptied, it's back", shown("cleared"))
    check("→ puts it in the box too", text_of(at["right"], "say") == said)
    check("typing hides it, and it's back when the box is empty", text_of(at["typing"], "say") == "x" and not shown("typing")
          and shown("back"))
    check("Esc puts it away, in the box", not shown("esc") and by_key(at["esc"])["say"]["focused"])
    check("put away, Tab moves on and takes nothing", not text_of(at["end"], "say") and not by_key(at["end"])["say"]["focused"])


def diffing(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/lanternroom/LR-5", "wait_s": 5},
        {"t": 1.1, "type": "key", "name": "Escape"},
        {"t": 1.2, "type": "key", "name": "v"},
        {"t": 1.5, "type": "mark", "name": "queued"},
        {"t": 1.6, "type": "tap", "key": "row/orchard/OR-15", "wait_s": 5},
        {"t": 2.4, "type": "mark", "name": "review"},
        {"t": 2.5, "type": "tap", "key": "strip/diff"},
        {"t": 3.3, "type": "mark", "name": "open"},
        {"t": 3.4, "type": "key", "name": "ArrowRight"},
        {"t": 3.5, "type": "key", "name": "ArrowRight"},
        {"t": 3.8, "type": "mark", "name": "sideways"},
        {"t": 3.9, "type": "key", "name": "a"},
        {"t": 4.0, "type": "tap", "key": "drawer/file/3"},
        {"t": 4.5, "type": "mark", "name": "jumped"},
        {"t": 4.6, "type": "key", "name": "Escape"},
        {"t": 4.9, "type": "mark", "name": "closed"},
        {"t": 5.0, "type": "key", "name": "v"},
        {"t": 5.6, "type": "mark", "name": "again"},
        {"t": 5.7, "type": "tap", "key": "drawer/close"},
        {"t": 6.0, "type": "mark", "name": "shut"},
        {"t": 6.1, "type": "tap", "key": "say"},
        {"t": 6.2, "type": "key", "name": "v"},
        {"t": 6.5, "type": "mark", "name": "typed"},
        {"t": 6.6, "type": "key", "name": "Escape"},
        {"t": 6.7, "type": "key", "name": "v"},
        {"t": 7.2, "type": "mark", "name": "reopened"},
        {"t": 7.3, "type": "tap", "key": "row/lanternroom/LR-4", "wait_s": 5},
        {"t": 8.1, "type": "mark", "name": "left"},
        {"t": 8.2, "type": "tap", "key": "strip/diff"},
        {"t": 8.9, "type": "mark", "name": "none"},
        {"t": 9.0, "type": "tap", "key": "row/millpond/MP-3", "wait_s": 5},
        {"t": 9.8, "type": "tap", "key": "strip/diff"},
        {"t": 10.6, "type": "mark", "name": "end"},
    ]
    marks = ["queued", "review", "open", "sideways", "jumped", "closed", "again", "shut", "typed", "reopened", "left", "none"]
    at = dict(zip(marks + ["end"], run(port, tmp, "diffing", events, "light", marks)))
    keys = {m: by_key(tree) for m, tree in at.items()}
    check("a queued task has no Diff, and v there opens nothing", "strip/diff" not in keys["queued"] and "drawer" not in keys["queued"]
          and not text_of(at["queued"], "say"))
    check("a task in review has a strip with Diff and Tour, and nothing that moves it on", label_of(at["review"], "strip/diff") == "Diff"
          and not any(k.startswith("strip/") and k not in ("strip/diff", "strip/tour", "strip/words") for k in keys["review"]))
    o = keys["open"]
    check("Diff opens the drawer over the chat's right side, 560 wide, its body with the keyboard",
          o["drawer"]["rect"][2] == 560 and o["drawer"]["rect"][0] + 560 == o["main"]["rect"][0] + o["main"]["rect"][2]
          and o["drawer"]["fill"] == "#ffffffff" and o["drawer/body"]["focused"] and text_of(at["open"], "drawer/title") == "OR-15's change")
    line = lambda m, key: [e.get("text") for e in under(at[m], key) if e.get("text")]
    check("its files are listed with their counts and marks, each a button",
          [label_of(at["open"], f"drawer/file/{i}") for i in range(4)] == ["src/wheel.rs", "src/gate.rs", "notes/night.md", "img/wheel.png"]
          and line("open", "drawer/files") == ["src/wheel.rs", "+123", "−1", "src/gate.rs", "+1", "−1", "not committed", "notes/night.md", "untracked",
                       "img/wheel.png", "binary"])
    check("then each file's hunks, numbered in the new file, a removed line without one",
          line("open", "code/0/0")[0] == "@@ -10,4 +10,5 @@ impl Wheel" and line("open", "code/0/0/0") == ["10", "fn turn(&mut self) {"]
          and line("open", "code/0/0/1") == ["−", "    self.at += 1;"] and line("open", "code/0/0/2") == ["11", "+", "    self.at += self.step;"])
    check("added lines on green, removed on red, as themes.css has them",
          o["code/0/0/2"]["fill"] == "#e2f2e7ff" and o["code/0/0/1"]["fill"] == "#fde8e3ff" and o["code/0/0/0"]["fill"] == "#ffffffff")
    wide = [e for e in under(at["open"], "code/0/0/3") if e.get("key") == "text"][0]["rect"]
    check("a long line doesn't wrap: it runs past the drawer on one line", wide[3] == 20 and wide[0] + wide[2] > 1180)
    side = [e for e in under(at["sideways"], "code/0/0/3") if e.get("key") in ("text", "gutter")]
    check("→ scrolls it sideways under the numbers, which stay",
          side[1]["rect"][0] == wide[0] - 80 and side[0]["rect"][0] == o["drawer"]["rect"][0] and side[0].get("stuck") == 80)
    check("a long change builds only what's near the view", "code/0/1/119" not in o and "code/3" not in o)
    check("the cut is said, and where it's from", text_of(at["open"], "drawer/cut") is None
          and "It's long: the rest is cut. bullpen diff shows it whole." in texts(at["open"])
          and "From bullpen diff OR-15: its branch against the base, then what isn't committed yet." in texts(at["open"]))
    j = keys["jumped"]
    check("a press on a file goes to it; one without hunks says why",
          "code/3" in j and j["code/3"]["rect"][1] < j["drawer"]["rect"][1] + j["drawer"]["rect"][3]
          and line("jumped", "code/3/none") == ["A binary file."] and line("jumped", "code/2/none") == ["Not tracked yet."])
    check("a does nothing while it's open", "confirm" not in keys["jumped"])
    check("Esc closes it, the keyboard back on Diff", "drawer" not in keys["closed"] and keys["closed"]["strip/diff"]["focused"])
    check("v opens it again, and ✕ closes it the same way", "drawer/files" in keys["again"]
          and "drawer" not in keys["shut"] and keys["shut"]["strip/diff"]["focused"])
    check("v in the message box is typed", text_of(at["typed"], "say") == "v" and "drawer" not in keys["typed"])
    check("Esc there leaves the box, and v opens it", "drawer" in keys["reopened"] and keys["reopened"]["drawer/body"]["focused"])
    check("another chat closes it; a stopped task has Diff and Resume, Diff first", "drawer" not in keys["left"]
          and keys["left"]["strip/diff"]["rect"][0] < keys["left"]["strip/resume"]["rect"][0])
    check("a diff with no changes says so", text_of(at["none"], "drawer/note") is None
          and "LR-4 has no changes against main." in texts(at["none"]) and "drawer/files" not in keys["none"])
    e = keys["end"]
    check("one the server refuses says why, in red",
          "MP-3's worktree is gone: there's nothing to diff" in texts(at["end"])
          and [x["color"] for x in under(at["end"], "drawer/error") if x.get("text")] == ["#b4321fff"]
          and e["strip/diff"]["rect"][0] < e["strip/accept"]["rect"][0])


def diff_dark(port, tmp):
    events = [
        {"t": 0.5, "type": "tap", "key": "row/orchard/OR-15", "wait_s": 5},
        {"t": 1.1, "type": "key", "name": "Escape"},
        {"t": 1.2, "type": "key", "name": "Escape"},
        {"t": 1.3, "type": "key", "name": "v"},
        {"t": 2.1, "type": "mark", "name": "open"},
        {"t": 2.2, "type": "key", "name": "ArrowDown"},
        {"t": 2.5, "type": "mark", "name": "down"},
        {"t": 2.6, "type": "key", "name": "PageDown"},
        {"t": 2.9, "type": "mark", "name": "page"},
        {"t": 3.0, "type": "key", "name": "End"},
        {"t": 3.4, "type": "mark", "name": "end"},
    ]
    o, down, page, end = [by_key(t) for t in run(port, tmp, "diff_dark", events, "dark", ["open", "down", "page"], size="800x700")]
    check("in a narrow window the drawer is the main part's width", o["drawer"]["rect"][2] == o["main"]["rect"][2] < 560)
    check("dark, its lines are themes.css's too", o["drawer"]["fill"] == "#232925ff" and o["code/0/0/2"]["fill"] == "#1c3326ff"
          and o["code/0/0/1"]["fill"] == "#3a201bff")
    check("↓ scrolls it, Page Down pages it and End goes to its end", down["code/0/0/0"]["rect"][1] == o["code/0/0/0"]["rect"][1] - 40
          and page["code/0/1/10"]["rect"][1] < down["code/0/1/10"]["rect"][1] - 300
          and end["drawer/foot"]["rect"][1] + end["drawer/foot"]["rect"][3] <= end["drawer"]["rect"][3] + 0.5)


if __name__ == "__main__":
    main()

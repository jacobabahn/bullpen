"""A chat's items as the page draws them, checked headless against the stand-in (check.py runs
these): bullpen's news a line to a row (its rule, each row's mark for its kind, "bullpen" or its
repository's tag, its task IDs linking to their chats, its details with a path's file name and
code, a digest's heading, a quote to the chief cut to 4 lines with more and less), in light and
dark; and the other kinds lanternroom/c1's chat has (a pasted text's chip, the line under a chat
found by its title, an error, a question answered, a tool line still running).
"""

from headless import by_key, check, own_standin, run, under

THEMES = {
    "light": {"side": "#f0f2eeff", "line": "#dfe3ddff", "line2": "#cfd5cdff", "coord": "#e4ebf5ff", "ink": "#1b211eff", "ink2": "#56615bff", "ink3": "#8b958fff",
              "red_fill": "#fde8e3ff"},
    "dark": {"side": "#1d221fff", "line": "#2d3430ff", "line2": "#3a423dff", "coord": "#232c38ff", "ink": "#e5eae6ff", "ink2": "#a3ada7ff", "ink3": "#6f7a74ff",
             "red_fill": "#3a201bff"},
}


def part(tree, item, key):
    found = [e for e in under(tree, item) if e.get("key") == key]
    return found[0] if found else None


def trees(tmp, name, theme, events):
    marks = [e["name"] for e in events if e["type"] == "mark"]
    port, log, standin = own_standin(tmp, name)
    try:
        found = run(port, tmp, name, events + [{"t": events[-1]["t"] + 0.1, "type": "mark", "name": "last"}], theme, marks)
    finally:
        standin.kill()
        standin.wait()
        log.close()
    return dict(zip(marks, found))


OPEN = [
    {"t": 0.5, "type": "tap", "key": "row/lanternroom/c1", "wait_s": 5},
    {"t": 2.8, "type": "wheel", "key": "chat/items", "dy": 4000},
]


def marks(tree, item):
    return [e["label"] for e in under(tree, item) if (e.get("key") or "").startswith("news/mark/")]


def links(tree, item):
    return [e["key"] for e in under(tree, item) if e.get("role") == "link"]


def news_card(tmp, theme):
    chat = trees(tmp, f"news_{theme}", theme, OPEN + [{"t": 3.4, "type": "mark", "name": "chat"}])["chat"]
    c = THEMES[theme]
    keys = by_key(chat)
    card = keys["item/news1"]
    check(f"{theme}: news is no box, with a quiet rule down its left",
          card.get("fill") == "#00000000" and card.get("borderColor") == c["line2"] and card.get("radius") == 0)
    mark = part(chat, "item/news1", "news/mark/0")
    words = part(chat, "item/news1", "news/words/0")
    check(f"{theme}: a line is a row: its kind's mark, 12 pt, then bullpen and its words, in ink",
          marks(chat, "item/news1") == ["done"] and mark["rect"][2:] == [12, 12]
          and words["text"] == "bullpen\u2002LR-4 stopped: its agent exited." and words.get("color") == c["ink"]
          and words["rect"][0] == mark["rect"][0] + 20)
    link = [e for e in under(chat, "item/news1") if e.get("role") == "link"]
    check(f"{theme}: only the task's ID is the link to its chat",
          [(e["key"], e["text"]) for e in link] == [("lanternroom/LR-4", "LR-4")])
    more = part(chat, "item/news2", "news/more/0")
    check(f"{theme}: news with a diff under it has it in the monospace face, quieter",
          more is not None and more["text"] == "@@ -4 +4 @@\n-Ask first.\n+Ask before you merge."
          and more["textStyle"]["family"] != words["textStyle"]["family"] and more.get("color") == c["ink2"])
    check(f"{theme}: a line of a shape it doesn't know is whole, plain, and links nowhere",
          marks(chat, "item/news3") == ["done"] and not links(chat, "item/news3")
          and part(chat, "item/news3", "news/words/0")["text"] == "bullpen\u2002Nothing waits on you.")
    digest(chat, theme)
    pointing(tmp, theme, words["rect"], link[0]["rect"])
    quoting(tmp, theme)
    return chat


def digest(chat, theme):
    c = THEMES[theme]
    head = part(chat, "item/news4", "news/head")
    check(f"{theme}: a digest has its heading, quiet, over a row a line",
          head["text"] == "bullpen\u2002news from 2 repositories since 6:54 PM" and head.get("color") == c["ink3"]
          and marks(chat, "item/news4") == ["ready", "needs", "working", "finished", "c-idle", "done"])
    words = [part(chat, "item/news4", f"news/words/{i}") for i in (0, 1, 2, 3, 5)]
    check(f"{theme}: from several repositories each row starts with its repository",
          [w["text"] for w in words] == ["lanternroom\u2002LR-5 is ready: Lamp timers",
                                         "lanternroom\u2002LR-4 is at a permission prompt: Allow rm?",
                                         "orchard\u2002OR-12 started", "orchard\u2002OR-9 accepted",
                                         "lanternroom\u2002a line of a shape nobody knows"])
    details = [part(chat, "item/news4", f"news/details/{i}") for i in (0, 2, 3)]
    check(f"{theme}: the details from a line's end are under it, quieter: a path's file name, code as code",
          [d["text"] for d in details] == ["findings in LR-5.review-1.findings.md · risk: low · 40 lines in 2 files",
                                           "it ran make seed", "merged PR #144, rebase"]
          and all(d.get("color") == c["ink3"] and d["rect"][1] > words[0]["rect"][1] for d in details))
    check(f"{theme}: each ID the sidebar lists links to its own repository's task",
          links(chat, "item/news4") == ["lanternroom/LR-5", "lanternroom/LR-4", "orchard/OR-12", "orchard/OR-9"])
    one = part(chat, "item/news5", "news/head")
    check(f"{theme}: a digest of one repository names it in its heading, and its rows have no tag",
          one["text"] == "bullpen\u2002news from lanternroom since 7:00 PM"
          and part(chat, "item/news5", "news/words/0")["text"] == "LR-5 started"
          and marks(chat, "item/news5") == ["working", "needs"])
    who = part(chat, "item/news4", "news/who/4")
    box = part(chat, "item/news4", "news/quote/4")
    said = part(chat, "item/news4", "news/said/4")
    clip = [e for e in under(chat, "item/news4") if e.get("clips")]
    check(f"{theme}: a coordinator's message to the chief is a quote, cut to 4 lines, with more",
          who["text"] == "orchard\u2002c1 to the chief" and box.get("fill") == c["coord"] and box.get("radius") == 10
          and said["text"].startswith("Line 1 of") and said["text"].endswith("and a line after it")
          and len(clip) == 1 and clip[0]["rect"][3] == 80 and said["rect"][3] > 80
          and part(chat, "item/news4", "news/toggle/4")["label"] == "more")
    check(f"{theme}: its note is under it, as a detail",
          part(chat, "item/news4", "news/details/4")["text"] == "3 more lines; the whole reply: bullpen chief replies R3")


def quoting(tmp, theme):
    """more opens the quote, kept open over the redraws of the next seconds (the stream's pings), and
    less cuts it again."""
    at = trees(tmp, f"news_{theme}_quote", theme, OPEN + [
        {"t": 3.4, "type": "tap", "key": "news/toggle/4"},
        {"t": 3.8, "type": "mark", "name": "open"},
        {"t": 9.0, "type": "wheel", "key": "chat/items", "dy": -300},
        {"t": 9.3, "type": "mark", "name": "later"},
        {"t": 9.4, "type": "tap", "key": "news/toggle/4"},
        {"t": 9.8, "type": "mark", "name": "shut"},
    ])
    opened = lambda tree: (part(tree, "item/news4", "news/toggle/4") or {}).get("label")
    clips = lambda tree: [e for e in under(tree, "item/news4") if e.get("clips")]
    check(f"{theme}: more shows the whole message and says less",
          opened(at["open"]) == "less" and not clips(at["open"]))
    check(f"{theme}: it stays open over the redraws after", opened(at["later"]) == "less" and not clips(at["later"]))
    check(f"{theme}: less cuts it to 4 lines again", opened(at["shut"]) == "more" and len(clips(at["shut"])) == 1)


def pointing(tmp, theme, rect, link):
    """Only the task's ID is the link: not "bullpen" before it, nor the words after it."""
    x, y, w, h = rect
    mid = y + h / 2
    after = link[0] + link[2] + 30
    at = trees(tmp, f"news_{theme}_pointing", theme, OPEN + [
        {"t": 3.5, "type": "move", "x": x + 8, "y": mid},
        {"t": 3.8, "type": "mark", "name": "lead"},
        {"t": 3.9, "type": "tap", "x": x + 8, "y": mid},
        {"t": 4.0, "type": "move", "x": after, "y": mid},
        {"t": 4.2, "type": "mark", "name": "blank"},
        {"t": 4.3, "type": "tap", "x": after, "y": mid},
        {"t": 4.7, "type": "move", "x": link[0] + 10, "y": mid},
        {"t": 5.0, "type": "mark", "name": "over"},
        {"t": 5.1, "type": "tap", "x": link[0] + 10, "y": mid},
        {"t": 6.1, "type": "mark", "name": "end"},
    ])
    cursor = lambda tree: tree["pointer"]["cursor"]
    check(f"{theme}: over bullpen, or the words after the ID, the pointer is no hand and a press opens nothing",
          cursor(at["lead"]) != "pointer" and cursor(at["blank"]) != "pointer"
          and by_key(at["over"])["head/under"]["text"].startswith("c1 ·"))
    check(f"{theme}: over the ID it's a hand, and a press opens the task's chat, as its row does",
          cursor(at["over"]) == "pointer" and by_key(at["end"])["head/under"]["text"].startswith("LR-4 · Stopped"))


def other_kinds(chat, theme):
    c = THEMES[theme]
    keys = by_key(chat)
    chip = part(chat, "item/paste1", "paste")
    check(f"{theme}: a pasted text is a chip saying its lines, with its first line",
          chip is not None and part(chat, "item/paste1", "paste/what")["text"] == "Pasted text, 2 lines"
          and "row,variety" in [e.get("text") for e in under(chat, "item/paste1")])
    check(f"{theme}: a chat found by its title says so under its first item",
          keys["chat/source"]["text"].startswith("Found by its title")
          and keys["chat/source"]["rect"][1] > keys["item/news1"]["rect"][1]
          and keys["chat/source"]["rect"][1] < keys["item/news2"]["rect"][1])
    err = [e for e in under(chat, "item/err1") if e.get("fill") == c["red_fill"]]
    check(f"{theme}: an error is on the red fill", bool(err))
    check(f"{theme}: a question answered is a card saying who asked, its answer chosen",
          part(chat, "item/ask1", "question/head")["text"] == "c1 asked"
          and [e["label"] for e in under(chat, "item/ask1") if (e.get("key") or "").startswith("question/option")]
          == ["The porch: chosen", "The hall"])
    took = part(chat, "item/tools2", "line/took")
    check(f"{theme}: a tool line still running says what it does and how long it took",
          by_key(chat)["item/tools2"] and took is not None and took["text"] == "3 s"
          and "Running make" in [e.get("text") for e in under(chat, "item/tools2")])


def news(tmp):
    for theme in THEMES:
        other_kinds(news_card(tmp, theme), theme)

"""A chat's items as the page draws them, checked headless against the stand-in (check.py runs
these): bullpen's news as a card (its box, its task's mark, "bullpen", the first line linking
to the task's chat, the lines after it in the monospace face), in light and dark; and the other
kinds lanternroom/c1's chat has (a pasted text's chip, the line under a chat found by its
title, an error, a question answered, a tool line still running).
"""

from headless import by_key, check, own_standin, run, under

THEMES = {
    "light": {"side": "#f0f2eeff", "line": "#dfe3ddff", "ink": "#1b211eff", "ink2": "#56615bff", "ink3": "#8b958fff",
              "red_fill": "#fde8e3ff"},
    "dark": {"side": "#1d221fff", "line": "#2d3430ff", "ink": "#e5eae6ff", "ink2": "#a3ada7ff", "ink3": "#6f7a74ff",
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


def news_card(tmp, theme):
    chat = trees(tmp, f"news_{theme}", theme, OPEN + [{"t": 3.4, "type": "mark", "name": "chat"}])["chat"]
    c = THEMES[theme]
    keys = by_key(chat)
    card = keys["item/news1"]
    check(f"{theme}: news is a rounded card on the sidebar's colour with a line around it, padded 8x12",
          card.get("fill") == c["side"] and card.get("borderColor") == c["line"] and card.get("radius") == 12)
    mark = part(chat, "item/news1", "news/mark")
    first = part(chat, "item/news1", "news/first")
    check(f"{theme}: its mark is the named task's own, 13 pt, at its top left",
          mark is not None and mark["label"] == "stopped" and mark["rect"][2:] == [13, 13]
          and mark["rect"][0] == card["rect"][0] + 13 and mark["rect"][1] > card["rect"][1] + 9
          and mark["rect"][1] < first["rect"][1] + 6)
    check(f"{theme}: it says bullpen, then its first line, in ink",
          first["text"] == "bullpen\u2002LR-4 stopped: its agent exited." and first.get("color") == c["ink"]
          and first["rect"][0] > mark["rect"][0] + 13)
    more = part(chat, "item/news2", "news/more")
    check(f"{theme}: news with several lines has the rest under its first, in the monospace face",
          more is not None and more["text"] == "-Ask first.\n+Ask before you merge."
          and more["rect"][1] > part(chat, "item/news2", "news/first")["rect"][1] and more.get("color") == c["ink2"])
    lone = part(chat, "item/news3", "news/first")
    check(f"{theme}: news naming no task is marked done and links nowhere, in the quieter ink",
          part(chat, "item/news3", "news/mark")["label"] == "done" and not lone.get("links")
          and lone.get("color") == c["ink2"] and part(chat, "item/news3", "news/more") is None)
    link = by_key(chat).get("lanternroom/LR-4", {})
    check(f"{theme}: only the first line's words are the link to its task",
          link.get("role") == "link" and link.get("text") == "LR-4 stopped: its agent exited."
          and link["rect"][0] > first["rect"][0] + 40)
    pointing(tmp, theme, first["rect"], link["rect"])
    return chat


def pointing(tmp, theme, rect, link):
    """Only the first line's words are the link: not "bullpen" before them, nor the card's
    empty space after them."""
    x, y, w, h = rect
    mid = y + h / 2
    at = trees(tmp, f"news_{theme}_pointing", theme, OPEN + [
        {"t": 3.5, "type": "move", "x": x + 8, "y": mid},
        {"t": 3.8, "type": "mark", "name": "lead"},
        {"t": 3.9, "type": "tap", "x": x + 8, "y": mid},
        {"t": 4.0, "type": "move", "x": x + w - 10, "y": mid},
        {"t": 4.2, "type": "mark", "name": "blank"},
        {"t": 4.3, "type": "tap", "x": x + w - 10, "y": mid},
        {"t": 4.7, "type": "move", "x": link[0] + 20, "y": mid},
        {"t": 5.0, "type": "mark", "name": "over"},
        {"t": 5.1, "type": "tap", "x": link[0] + 20, "y": mid},
        {"t": 6.1, "type": "mark", "name": "end"},
    ])
    cursor = lambda tree: tree["pointer"]["cursor"]
    check(f"{theme}: over bullpen, or the space after the first line, the pointer is no hand and a press opens nothing",
          cursor(at["lead"]) != "pointer" and cursor(at["blank"]) != "pointer"
          and by_key(at["over"])["head/under"]["text"].startswith("c1 ·"))
    check(f"{theme}: over the first line's words it's a hand, and a press opens the task's chat, as its row does",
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
